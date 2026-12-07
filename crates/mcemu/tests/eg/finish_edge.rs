use crate::finish::FINISH_STACK;
use crate::finish_fx::*;
use crate::finish_sweep::{library, walked};
use crate::mirror::Mirror;
use crate::rig::*;
use mcedit::Catalog;
use mcpack::mm::Grammar;

/// The dummy variables of the pairs fixture: a prefix and how many, each group joined by one
/// `$d`, which makes 45, 6, 1 and 1 pairs.
const GROUPS: [(&str, usize); 4] = [("g", 2), ("f", 2), ("e", 4), ("d", 10)];

/// `bg` has one hypothesis naming all 18 dummies, so a proof of `( ph -> ph )` by it has them as
/// dummies of its own, and one condition between the last two, d8 and d9. `t52` has the pairs of d, e and f in
/// scope (45 + 6 + 1 = 52, all with a dummy), `t53` and `t53n` those of g too (53). The session
/// of `t53n` closes by `axid` and binds nothing.
fn pairs_src() -> String {
    let names: Vec<String> = GROUPS
        .iter()
        .flat_map(|&(p, n)| (0..n).map(move |i| format!("{p}{i}")))
        .collect();
    let floats: String = names
        .iter()
        .map(|n| format!("w{n} $f wff {n} $.\n"))
        .collect();
    fn nest(names: &[String]) -> String {
        match names {
            [last] => last.clone(),
            [first, rest @ ..] => format!("( {first} -> {} )", nest(rest)),
            [] => unreachable!(),
        }
    }
    fn rpn(names: &[String]) -> String {
        match names {
            [last] => format!("w{last}"),
            [first, rest @ ..] => format!("w{first} {} wi", rpn(rest)),
            [] => unreachable!(),
        }
    }
    let pushes: Vec<String> = names.iter().map(|n| format!("w{n}")).collect();
    let proof = format!(
        "wph {} w{} {} axv bg",
        pushes.join(" "),
        names[0],
        rpn(&names[1..])
    );
    let group = |(p, n): (&str, usize)| {
        let list: Vec<String> = (0..n).map(|i| format!("{p}{i}")).collect();
        format!("$d {} $.", list.join(" "))
    };
    let (g, f, e, d) = (
        group(GROUPS[0]),
        group(GROUPS[1]),
        group(GROUPS[2]),
        group(GROUPS[3]),
    );
    format!(
        "
$c ( ) -> wff |- $.
$v ph ps {} $.
wph $f wff ph $.
wps $f wff ps $.
{floats}wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
axid $a |- ( ph -> ph ) $.
${{
  $d {} {} $.
  bg.1 $e |- {} $.
  bg $a |- ( ph -> ph ) $.
$}}
${{
  {d} {e} {f}
  t52 $p |- ( ph -> ph ) $= {proof} $.
$}}
${{
  {d} {e} {f} {g}
  t53 $p |- ( ph -> ph ) $= {proof} $.
  t53n $p |- ( ph -> ph ) $= {proof} $.
$}}
",
        names.join(" "),
        names[16],
        names[17],
        nest(&names)
    )
}

const BG: [(u32, &str); 2] = [(0, "bg"), (1, "axv")];

/// The second list holds 52 pairs and the finish takes them, 53 and it answers EG_TOO_LARGE with
/// nothing bound, EG_DONE and everything else as it was; so does the same theorem when the proof
/// binds nothing, because the setup reads the list before it looks for an unknown.
#[test]
fn fifty_two_dummy_pairs_finish_and_fifty_three_are_refused_before_anything_is_bound() {
    let f = fx(&pairs_src());
    let mut case = f.ended(f.eg(WS_ABOVE), "t52", &BG);
    for budget in [128, 1] {
        let done = case.run(&f.mirror, budget);
        assert_eq!((done.left, done.verdict), (0, 1), "t52 at {budget}");
        assert!(done.assigns > 0, "t52 binds");
        let eg = &mut case.eg;
        assert_eq!(
            (eg.var("V_NPAIR"), eg.var("V_FDUM")),
            (0, 52),
            "no pair of the first list, 52 of the second"
        );
    }
    let assigns = case.model.assigns;
    println!("t52: {assigns} assigns, {} back-ups", case.model.backups);
    let mut big = f.ended(f.eg(WS_ABOVE), "t53", &BG);
    assert!(big.opened.finished(), "the model has no limit of pairs");
    assert!(big.model.assigns > 0 && big.unbound > 0);
    for budget in [128, 1] {
        big.refused(budget, TOO_LARGE, false, |_| {});
    }
    let mut nothing = f.ended(f.eg(WS_ABOVE), "t53n", &[(0, "axid")]);
    assert_eq!((nothing.unbound, nothing.model.assigns), (0, 0));
    assert!(nothing.opened.finished());
    nothing.refused(128, TOO_LARGE, false, |_| {});
}

/// The finish at the three places of the workspace, and with the border at C000h inside each table
/// the finish owns that can straddle it: the copy of EG_DONE, the typecodes and the set of the
/// theorem's own variables. EG_RANK and EG_LENS lie wholly above C000h whenever the workspace
/// clears the fixed block at B000h and wholly below it otherwise.
#[test]
fn a_finish_with_back_ups_is_the_same_wherever_the_workspace_lies() {
    let f = fx(&pairs_src());
    let g = fx(&src(0));
    let inside = |name: &'static str, delta: usize| (name, 0xC000 - (k(name) + delta));
    let size = [
        ("FIN_DONE", k("EG_DONE_SIZE")),
        ("FIN_TC", 127),
        ("FIN_OWN", 16),
    ];
    let mut bases: Vec<(u16, Option<(&str, usize)>)> =
        vec![(WS_BELOW, None), (WS_ACROSS, None), (WS_ABOVE, None)];
    for ((name, base), (_, len)) in [
        inside("FIN_DONE", 12),
        inside("FIN_TC", 60),
        inside("FIN_OWN", 8),
    ]
    .into_iter()
    .zip(size)
    {
        bases.push((base as u16, Some((name, len))));
    }
    let fixed = k("EG_FIXED")..k("EG_FIXED") + k("EG_FIXED_SIZE");
    for (base, table) in bases {
        let workspace = usize::from(base)..usize::from(base) + k("EG_SIZE");
        assert!(
            workspace.end <= fixed.start || workspace.start >= fixed.end,
            "{base:04X}: the workspace clears the fixed block"
        );
        let border = |range: &std::ops::Range<usize>| range.start < 0xC000 && range.end > 0xC000;
        if let Some((name, len)) = table {
            let at = usize::from(base) + k(name);
            assert!(
                border(&(at..at + len)),
                "{name} straddles C000h at {base:04X}"
            );
        }
        assert_eq!(
            border(&workspace),
            base != WS_BELOW && base != WS_ABOVE,
            "{base:04X}"
        );
        for (fx, theorem, steps) in [
            (&g, "t", [(0, "ax"), (1, "axv")]),
            (&f, "t52", [(0, "bg"), (1, "axv")]),
        ] {
            let mut case = fx.placed(base, theorem, &steps);
            let done = case.run(&fx.mirror, 128);
            assert_eq!((done.left, done.verdict), (0, 1), "{theorem} at {base:04X}");
            assert!(done.backups > 0, "{theorem} at {base:04X} backs up");
            let eg = &mut case.eg;
            assert_eq!(eg.var("V_FIN"), 1);
        }
    }
}

/// The visits of one assign are counted from zero: solin and sbth make far more visits than the
/// cap of 2,048 over all their assigns, and finish.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_cap_of_visits_counts_one_assign_at_a_time() {
    let (db, bytes) = library("ring");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut eg = Eg::new(&bytes, WS_ABOVE);
    eg.watch = false;
    let cap = k("EG_MAX_VISITS") as u64;
    assert_eq!(cap, 2048);
    for label in ["solin", "sbth"] {
        let mut case = walked(eg, &db, &mirror, label).ok().unwrap();
        for budget in [128, 1] {
            let done = case.run(&mirror, budget);
            let counted: u64 = done.run.each.iter().map(|c| u64::from(c.1)).sum();
            println!(
                "{label} at {budget}: {counted} visits and assigns counted over {} calls",
                done.run.calls
            );
            assert!(
                counted > 10 * cap,
                "{label}: {counted} visits pass the cap many times over"
            );
            assert_eq!((done.left, done.verdict), (0, 1));
        }
        eg = case.eg;
    }
}

/// What eg_finish writes below its stack pointer on the paths that refuse, each measured over its
/// own run: the cap of assigns, a check that passes the cap of visits, the second list too long,
/// a reader that answers a status in the pair list and in the tables, and no session.
pub fn refusal_depths() -> Vec<(&'static str, usize)> {
    let mut depths = Vec::new();
    let mut measure = |path: &'static str, case: &mut crate::finish_case::Case| {
        let depth = case.eg.depths.take().unwrap()["EG_FINISH"];
        depths.push((path, depth));
    };
    let small = fx(&src(0));
    let mut case = small.ended(small.eg(WS_ABOVE), "t", &[(0, "ax"), (1, "axv")]);
    case.refused(128, SEARCH, true, |eg| {
        patch_cap(eg, 8);
        eg.probe_stack();
    });
    measure("EG_SEARCH", &mut case);
    case.refused(128, 5, false, |eg| {
        eg.rig.poke(eg.base + k("V_THEOREM") as u16, &[0xFF, 0x7F]);
        eg.probe_stack();
    });
    measure("a reader's status", &mut case);
    case.refused(128, 3, false, |eg| {
        crate::finish_holes::spoil_typecodes(eg);
        eg.probe_stack();
    });
    measure("a reader's status in the tables", &mut case);
    case.refused(128, NO_SESSION, false, |eg| {
        eg.rig.poke(eg.base + k("V_STATE") as u16, &[0]);
        eg.probe_stack();
    });
    measure("EG_NO_SESSION", &mut case);
    let big = fx(&pairs_src());
    let mut case = big.ended(big.eg(WS_ABOVE), "t53", &BG);
    case.refused(128, TOO_LARGE, false, |eg| eg.probe_stack());
    measure("EG_TOO_LARGE, the second list", &mut case);
    let (db, bytes) = library("ring");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut eg = Eg::new(&bytes, WS_ABOVE);
    eg.watch = false;
    let mut case = walked(eg, &db, &mirror, "solin").ok().unwrap();
    case.refused(128, TOO_LARGE, true, |eg| {
        patch_visit_cap(eg, 1);
        eg.probe_stack();
    });
    measure("EG_TOO_LARGE, a check", &mut case);
    depths
}

/// What `refusal_depths` measured: all within the 12 bytes of the header.
pub const REFUSAL_STACK: [(&str, usize); 6] = [
    ("EG_SEARCH", 12),
    ("a reader's status", 6),
    ("a reader's status in the tables", 10),
    ("EG_NO_SESSION", 0),
    ("EG_TOO_LARGE, the second list", 10),
    ("EG_TOO_LARGE, a check", 12),
];

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_refusals_of_the_finish_write_what_they_are_measured_to() {
    let got = refusal_depths();
    println!("{got:?}");
    assert_eq!(got, REFUSAL_STACK);
    assert!(got.iter().all(|d| d.1 <= FINISH_STACK));
}
