//! Sources for the finish's holes: a condition of a chosen cost, a theorem with a variable of each of
//! two typecodes, and a finish that backs up over an unknown a step bound.

/// `leaves` variables of `vars` in turn, from the one at `from`, in a right nested chain of
/// implications, and the same in the proof's reverse Polish form.
fn nest(vars: &[String], from: usize, leaves: usize) -> String {
    let v = &vars[from % vars.len()];
    match leaves {
        1 => v.clone(),
        n => format!("( {v} -> {} )", nest(vars, from + 1, n - 1)),
    }
}

fn rpn(vars: &[String], from: usize, leaves: usize) -> String {
    let v = &vars[from % vars.len()];
    match leaves {
        1 => format!("w{v}"),
        n => format!("w{v} {} wi", rpn(vars, from + 1, n - 1)),
    }
}

/// `items` joined into one right nested chain of implications.
fn chain(items: &[String]) -> String {
    match items {
        [last] => last.clone(),
        [first, rest @ ..] => format!("( {first} -> {} )", chain(rest)),
        [] => unreachable!(),
    }
}

/// The steps that take `tw` to the end of its proof: `axk` closed with the hypothesis, and with
/// `open` the second hypothesis of `axk` closed by `axv`, which leaves two unknowns for the finish.
pub const CHAIN_STEPS: [(u32, &str); 2] = [(0, "axk"), (1, "!tw.1")];
pub const CHAIN_OPEN_STEPS: [(u32, &str); 3] = [(0, "axk"), (1, "!tw.1"), (2, "axv")];

/// `axk` has one hypothesis, a chain of `conds` implications `( a_i -> b_i )` with the distinct pair
/// `a_i b_i` each, and `tw` closes it with the chain of `( P -> Q )`, P being `leaves` variables of
/// the `pools.0` variables x in turn and Q the same of the `pools.1` variables y, every pair x y
/// declared. Closing makes `conds` conditions between terms of `2 * leaves - 1` nodes whose
/// variables make `pools.0 * pools.1` pairs, which cost `8 * leaves - 4 + pools.0 * pools.1` visits. With `open`, `axk` has a second hypothesis `( ps -> ch )` with the pair `ps ch`, which
/// `axv` closes and leaves for the finish.
pub fn chain_src(conds: usize, leaves: usize, pools: (usize, usize), open: bool) -> String {
    let var = |p: &str, n: usize| (0..n).map(|i| format!("{p}{i}")).collect::<Vec<_>>();
    let (a, b, x, y) = (
        var("a", conds),
        var("b", conds),
        var("x", pools.0),
        var("y", pools.1),
    );
    let names: Vec<&String> = [&a, &b, &x, &y].into_iter().flatten().collect();
    let floats: String = names
        .iter()
        .map(|n| format!("w{n} $f wff {n} $.\n"))
        .collect();
    let decl: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let own: String = a
        .iter()
        .zip(&b)
        .map(|(l, r)| format!("  $d {l} {r} $.\n"))
        .collect();
    let declared: String = x
        .iter()
        .flat_map(|l| y.iter().map(move |r| format!("  $d {l} {r} $.\n")))
        .collect();
    let hyp: Vec<String> = a
        .iter()
        .zip(&b)
        .map(|(a, b)| format!("( {a} -> {b} )"))
        .collect();
    let given: Vec<String> = (0..conds)
        .map(|_| format!("( {} -> {} )", nest(&x, 0, leaves), nest(&y, 0, leaves)))
        .collect();
    let terms: Vec<String> = (0..conds)
        .map(|_| rpn(&x, 0, leaves))
        .chain((0..conds).map(|_| rpn(&y, 0, leaves)))
        .collect();
    let (extra_hyp, extra_pair) = if open {
        ("  axk.2 $e |- ( ps -> ch ) $.\n", "  $d ps ch $.\n")
    } else {
        ("", "")
    };
    let (head, tail) = if open {
        ("wph wps wch", "wps wch axv")
    } else {
        ("wph", "")
    };
    let proof = format!("{head} {} tw.1 {tail} axk", terms.join(" "));
    format!(
        "
$c ( ) -> wff |- $.
$v ph ps ch {} $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
{floats}wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${{
{own}{extra_pair}  axk.1 $e |- {} $.
{extra_hyp}  axk $a |- ( ph -> ph ) $.
$}}
${{
{declared}{extra_pair}  tw.1 $e |- {} $.
  tw $p |- ( ph -> ph ) $= {proof} $.
$}}
",
        decl.join(" "),
        chain(&hyp),
        chain(&given),
    )
}

/// Two typecodes. `axq` has the hypotheses `( A = B )` with the pair `A B` and `( ps -> ps )`; `axe`
/// and `axid` close them and leave a class unknown for each of A and B and a wff unknown for ph.
/// `tc` owns ph, A and B and declares only the pair A C, so the second unknown of class takes C, a
/// variable it does not own, and no wff variable is ever a candidate for a class unknown.
pub const TYPES: &str = "
$c ( ) -> = wff class |- $.
$v ph ps A B C $.
wph $f wff ph $.
wps $f wff ps $.
cA $f class A $.
cB $f class B $.
cC $f class C $.
wi $a wff ( ph -> ps ) $.
weq $a wff A = B $.
axid $a |- ( ph -> ph ) $.
axe $a |- A = B $.
${
  $d A B $.
  axq.1 $e |- A = B $.
  axq.2 $e |- ( ps -> ps ) $.
  axq $a |- ( ph -> ph ) $.
$}
${
  $d A C $.
  tc.1 $e |- A = B $.
  tc $p |- ( ph -> ph ) $= wph cC cC weq cA cB tc.1 cC cC weq axid axq $.
$}
";
pub const TYPES_STEPS: [(u32, &str); 3] = [(0, "axq"), (1, "axe"), (2, "axid")];

/// A finish that backs up over an unknown a step bound. `axt` leaves the unknowns for ps, ch and th
/// with the pairs between each two; `axid` closes the first and the third, `axd` the second, and
/// `tb.1` closes the hypothesis `axd` leaves, which binds its second unknown to ph. The finish has
/// three unknowns, with the bound one between the second and the third: the third has no
/// variable left when the second is ps, so the finish backs up over the bound one to the second.
pub const BACK: &str = "
$c ( ) -> wff |- $.
$v ph ps ch th et $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
wet $f wff et $.
wi $a wff ( ph -> ps ) $.
axid $a |- ( ph -> ph ) $.
${
  $d ph ps $.
  axd.1 $e |- ( ps -> ps ) $.
  axd $a |- ( ph -> ph ) $.
$}
${
  $d ps ch th $.
  axt.1 $e |- ( ps -> ps ) $.
  axt.2 $e |- ( ch -> ch ) $.
  axt.3 $e |- ( th -> th ) $.
  axt $a |- ( ph -> ph ) $.
$}
${
  $d ph ps $.
  $d ph ch $.
  $d ph th $.
  $d ch th $.
  tb.1 $e |- ( ph -> ph ) $.
  tb $p |- ( ph -> ph ) $= wph wps wch wth wps axid wch wph tb.1 axd wth axid axt $.
$}
";
pub const BACK_STEPS: [(u32, &str); 5] = [
    (0, "axt"),
    (1, "axid"),
    (2, "axd"),
    (4, "!tb.1"),
    (3, "axid"),
];

/// A finish that ends with both unknowns unbound after marking conditions on the way. `mk` leaves
/// the unknowns u and w with the conditions (ph, u), (u, w) and (ph, w), and `ts` declares only
/// ph ps and ph th, both with a dummy variable that its proof names: u takes ps or th, which marks (ph, u), and w fits no variable under either.
pub const STUCK: &str = "
$c ( ) -> wff |- $.
$v ph ps ch th $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${
  $d ph ps $.
  $d ps ch $.
  $d ph ch $.
  mk.1 $e |- ( ps -> ch ) $.
  mk $a |- ( ph -> ph ) $.
$}
${
  axy.1 $e |- ( ps -> th ) $.
  axy $a |- ( ph -> ph ) $.
$}
${
  $d ph ps $.
  $d ph th $.
  ts $p |- ( ph -> ph ) $= wph wps wth wps wth axv axy $.
$}
";
pub const STUCK_STEPS: [(u32, &str); 2] = [(0, "mk"), (1, "axv")];
