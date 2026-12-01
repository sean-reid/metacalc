use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::state::State;
use crate::support::*;
use mcedit::{Act, Catalog};
use mcpack::mm::{Database, Grammar};

const HEAD: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
";

/// An assertion with `hyps` essential hypotheses, each `|- ( ph -> ps )`.
fn many(label: &str, hyps: usize) -> String {
    let mut out = String::from("${\n");
    for i in 0..hyps {
        out.push_str(&format!("  {label}.{i} $e |- ( ph -> ps ) $.\n"));
    }
    out.push_str(&format!("  {label} $a |- ( ph -> ps ) $.\n$}}\n"));
    out
}

const SEVEN: &str = "( ph -> ( ph -> ( ph -> ph ) ) )";

fn goals_src() -> String {
    format!(
        "{HEAD}{}{}{}{}${{ t $p |- ( ph -> ps ) $= wph wps zero $. $}}\n",
        many("m32", 32),
        many("m31", 31),
        many("one", 1),
        many("zero", 0)
    )
}

fn unknowns_src() -> String {
    format!(
        "{HEAD}
${{ s3.1 $e |- ( ph -> ps ) $. s3 $a |- ( ph -> ch ) $. $}}
s1 $a |- ( ph -> ph ) $.
tax $a |- ( ph -> ps ) $.
${{ t $p |- ( ph -> ps ) $= wph wps tax $. $}}
"
    )
}

fn heap_src() -> String {
    format!(
        "{HEAD}
${{ hb.1 $e |- {SEVEN} $. hb $a |- {SEVEN} $. $}}
${{ hd.1 $e |- ph $. hd.2 $e |- ( ph -> ps ) $. hd.3 $e |- ( ph -> ps ) $. hd $a |- {SEVEN} $. $}}
tax $a |- {SEVEN} $.
${{ t.1 $e |- ( ps -> ( ps -> ( ps -> ps ) ) ) $. t $p |- {SEVEN} $= wph tax $. $}}
"
    )
}

const DV_HEAD: &str = "
$c ( ) -> -. wff |- setvar A. $.
$v ph ps ch x y z w $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
vx $f setvar x $.
vy $f setvar y $.
vz $f setvar z $.
vw $f setvar w $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
wal $a wff A. x ph $.
";

fn dv_src() -> String {
    format!(
        "{DV_HEAD}
${{ $d x y z w $. dvk.1 $e |- ( A. x A. y ph -> A. z A. w ph ) $.
  dvk $a |- ( A. x A. y ph -> A. z A. w ph ) $. $}}
${{ $d x y z w $. tax $a |- ( A. x A. y ph -> A. z A. w ph ) $. $}}
${{ $d x y z w $. t $p |- ( A. x A. y ph -> A. z A. w ph ) $= wph vx vy vz vw tax $. $}}
"
    )
}

/// A theorem whose goal's chain of `ax-mp` applications doubles no work but nests one binding
/// deeper at each step.
fn mp_src() -> String {
    format!(
        "{HEAD}
${{ mp.1 $e |- ph $. mp.2 $e |- ( ph -> ps ) $. mp $a |- ps $. $}}
tax $a |- ps $.
${{ t $p |- ps $= wps tax $. $}}
"
    )
}

struct Lib {
    db: Database,
    bytes: Vec<u8>,
}

fn lib(src: &str) -> Lib {
    let db = parse(src);
    let bytes = pack_all(&db);
    Lib { db, bytes }
}

fn run<R>(l: &Lib, theorem: &str, base: u16, f: impl Fn(&mut Both) -> R) -> R {
    both_interrupt_states(|| {
        let grammar = Grammar::new(&l.db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&l.db, &grammar, crc(&l.bytes));
        let mirror = Mirror::new(&l.db, catalog, &l.bytes);
        let mut both = Both::start(&l.bytes, base, &mirror, theorem).unwrap();
        both.thorough = false;
        f(&mut both)
    })
}

fn apply(b: &Both, label: &str) -> Act {
    Act::Apply(b.mirror.db.find(label).unwrap())
}

#[test]
fn the_goal_table_holds_96_and_refuses_the_97th() {
    let l = lib(&goals_src());
    run(&l, "t", WS_BELOW, |b| {
        let (m32, m31) = (apply(b, "m32"), apply(b, "m31"));
        b.taken(0, m32, "to 33 goals");
        b.taken(1, m32, "to 65 goals");
        assert_eq!(b.eg.var("V_NGOAL"), 65);
        b.refused(2, m32, CAP_GOALS, "m32 at 65 goals makes the 97th");
        b.taken(2, m31, "m31 at 65 goals makes the 96th");
        assert_eq!(b.eg.var("V_NGOAL"), 96);
        let zero = apply(b, "zero");
        b.taken(95, zero, "zero at the limit");
        assert_eq!(b.eg.var("V_NGOAL"), 96);
        let one = apply(b, "one");
        b.refused(94, one, CAP_GOALS, "one at 96 goals");
        b.thorough = true;
        b.compare("eg_following after every goal of 96");
        b.thorough = false;
    });
}

#[test]
fn the_unknowns_hold_255_and_refuse_the_256th() {
    let l = lib(&unknowns_src());
    run(&l, "t", WS_ABOVE, |b| {
        b.chain("s3", 84, "to 252");
        assert_eq!(b.eg.var("V_NUNK"), 252);
        b.chain("s3", 1, "to 255");
        assert_eq!(b.eg.var("V_NUNK"), 255);
        let st = State::read(&mut b.eg);
        let heap = &st.ws[k("EG_HEAP")..k("EG_HEAP") + st.heap_used()];
        let leaf = |id: u8| heap.windows(2).any(|w| w == [0xFF, id]);
        assert!(leaf(0) && leaf(254), "ids 0 and 254 are in terms");
        assert!(!leaf(255));
        let last = b.trial.session().goal_count() as u32 - 1;
        let (s3, s1) = (apply(b, "s3"), apply(b, "s1"));
        b.refused(last, s3, CAP_UNKNOWNS, "s3 at 255 unknowns");
        b.refused(last, s1, CAP_UNKNOWNS, "s1 at 255 unknowns");
    });
}

#[test]
fn the_heap_holds_1400_bytes_and_refuses_one_more() {
    let l = lib(&heap_src());
    run(&l, "t", WS_BELOW, |b| {
        b.chain("hb", 62, "to 1378");
        assert_eq!(b.eg.word(k("V_HEAP")) as usize - k("EG_HEAP"), 1378);
        let last = b.trial.session().goal_count() as u32 - 1;
        let hd = apply(b, "hd");
        b.refused(last, hd, CAP_HEAP, "hd needs 23 bytes of 22");
        b.chain("hb", 1, "to 1400");
        assert_eq!(b.eg.word(k("V_HEAP")) as usize - k("EG_HEAP"), 1400);
        let last = b.trial.session().goal_count() as u32 - 1;
        let hb = apply(b, "hb");
        b.refused(last, hb, CAP_HEAP, "hb at 1400");
    });
}

#[test]
fn the_conditions_hold_192_and_refuse_the_193rd() {
    set_caller_ports(4, 0x81);
    let l = lib(&dv_src());
    run(&l, "t", WS_ACROSS, |b| {
        b.chain("dvk", 32, "to 192");
        assert_eq!(b.eg.var("V_NCOND"), 192);
        let last = b.trial.session().goal_count() as u32 - 1;
        let dvk = apply(b, "dvk");
        b.refused(last, dvk, CAP_CONDS, "dvk at 192 conditions");
    });
}

#[test]
fn a_chain_of_bindings_is_refused_where_the_model_refuses_it() {
    let l = lib(&mp_src());
    run(&l, "t", WS_BELOW, |b| {
        let mp = apply(b, "mp");
        let mut taken = 0;
        loop {
            let goal = b.trial.session().goal_count() as u32 - 1;
            let (status, error) = b.step(goal, mp);
            match error {
                None => {
                    assert_eq!(status, OK);
                    b.compare("the chain");
                    taken += 1;
                    assert!(taken < 200, "the chain is never refused");
                }
                Some(e) => {
                    assert_eq!((status, e), (TOO_LARGE, mcedit::Error::TooLarge));
                    break;
                }
            }
        }
        println!("ax-mp chain: {taken} steps taken, the next refused as too large");
        assert_eq!(taken, 33);
    });
}

/// Starts of libraries at the edge of what the engine takes.
fn start_status(src: &str, theorem: &str) -> (u8, u8) {
    let l = lib(src);
    let grammar = Grammar::new(&l.db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&l.db, &grammar, crc(&l.bytes));
    let mirror = Mirror::new(&l.db, catalog, &l.bytes);
    let mut eg = Eg::new(&l.bytes, WS_BELOW);
    eg.rig.poke(WS_BELOW, &vec![0x5A; k("EG_SIZE")]);
    eg.rig.poke(WS_BELOW + k("V_STATE") as u16, &[0xA5]);
    let status = eg.start(mirror.number(theorem));
    if status != OK {
        assert_eq!(eg.var("V_STATE"), 0, "a refused start leaves no session");
        assert_eq!(eg.apply(0, 0).status(), NO_SESSION);
    }
    (status, eg.var("V_STATE"))
}

fn variables_src(n: usize) -> String {
    let mut s = String::from("$c ( ) -> wff |- $.\n$v");
    (0..n).for_each(|i| s.push_str(&format!(" v{i}")));
    s.push_str(" $.\n");
    (0..n).for_each(|i| s.push_str(&format!("w{i} $f wff v{i} $.\n")));
    s.push_str("wi $a wff ( v0 -> v1 ) $.\ntax $a |- v0 $.\n${ t $p |- v0 $= w0 tax $. $}\n");
    s
}

fn syntax_src(n: usize) -> String {
    let mut s = String::from("$c ( ) -> wff |- ");
    (0..n).for_each(|i| s.push_str(&format!(" c{i}")));
    s.push_str(" $.\n$v ph $.\nwph $f wff ph $.\n");
    (0..n).for_each(|i| s.push_str(&format!("s{i} $a wff c{i} $.\n")));
    s.push_str("tax $a |- ph $.\n${ t $p |- ph $= wph tax $. $}\n");
    s
}

#[test]
fn a_library_of_127_variables_or_127_syntax_axioms_starts_and_one_more_does_not() {
    assert_eq!(start_status(&variables_src(127), "t"), (OK, 0xA5));
    let (status, state) = start_status(&variables_src(128), "t");
    assert_eq!((status, state), (LIBRARY, 0));
    assert_eq!(start_status(&syntax_src(127), "t"), (OK, 0xA5));
    assert_eq!(start_status(&syntax_src(128), "t"), (LIBRARY, 0));
}

/// A theorem of seven hypotheses of 190 nodes and a conclusion of `nodes`, chains of negations.
fn heavy_src(nodes: usize) -> String {
    let chain = |n: usize| format!("{}ph", "-. ".repeat(n - 1));
    let conclusion = chain(nodes);
    let mut src = format!("{HEAD}$c -. $.\nwn $a wff -. ph $.\n");
    src.push_str(&format!("tax $a |- {conclusion} $.\n${{\n"));
    (0..7).for_each(|i| src.push_str(&format!("h.{i} $e |- {} $.\n", chain(190))));
    src.push_str(&format!("t $p |- {conclusion} $= wph tax $.\n$}}\n"));
    src
}

#[test]
fn a_statement_of_1400_bytes_starts_and_one_of_1401_does_not_and_leaves_no_session() {
    let (status, state) = start_status(&heavy_src(70), "t");
    assert_eq!((status, state), (OK, 0xA5), "1,330 and 70 bytes");
    let (status, state) = start_status(&heavy_src(71), "t");
    assert_eq!((status, state), (CAP_HEAP, 0));
}
