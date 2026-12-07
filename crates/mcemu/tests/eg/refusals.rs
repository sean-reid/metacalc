use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::support::*;
use mcedit::{Act, Catalog, Error};
use mcpack::mm::{Database, Grammar};

/// Floats, syntax, a few axioms in a fixed order, then the theorems the steps run on. `ax-last`
/// is the assertion just before `t`, `ax-late` comes after it.
const SRC: &str = "
$c ( ) -> -. wff |- setvar A. ~~ $.
$v ph ps ch x y $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
vx $f setvar x $.
vy $f setvar y $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
wal $a wff A. x ph $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
ax-id $a |- ( ph -> ph ) $.
${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}
${ dup.1 $e |- ( ph -> ( ph -> ph ) ) $. dup $a |- ps $. $}
${ $d x ph $. ax-5 $a |- ( ph -> A. x ph ) $. $}
tax $a |- ps $.
ax-last $a |- ph $.
${ t.1 $e |- ph $. t.2 $e |- ( ph -> ps ) $. t $p |- ps $= wps tax $. $}
ax-late $a |- ph $.
ax-late2 $a |- ( ph -> ph ) $.
${ $d x ps $. tax3d $a |- ( ps -> A. x ps ) $. $}
tax3 $a |- ( ps -> A. x ps ) $.
tax4 $a |- ( ps -> ( ps -> -. ch ) ) $.
${ $d x ps $. t3d $p |- ( ps -> A. x ps ) $= wps vx tax3d $. $}
t3 $p |- ( ps -> A. x ps ) $= wps vx tax3 $.
t4 $p |- ( ps -> ( ps -> -. ch ) ) $= wps wch tax4 $.
wlate $a wff ~~ ph $.
";

struct Fixture {
    db: Database,
    bytes: Vec<u8>,
}

fn fixture() -> Fixture {
    let db = parse(SRC);
    let bytes = pack_all(&db);
    Fixture { db, bytes }
}

fn with<R>(f: &Fixture, theorem: &str, base: u16, body: impl Fn(&mut Both) -> R) -> R {
    both_interrupt_states(|| {
        let grammar = Grammar::new(&f.db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&f.db, &grammar, crc(&f.bytes));
        let mirror = Mirror::new(&f.db, catalog, &f.bytes);
        let mut both = Both::start(&f.bytes, base, &mirror, theorem).unwrap();
        both.thorough = false;
        body(&mut both)
    })
}

fn apply(b: &Both, label: &str) -> Act {
    Act::Apply(b.mirror.db.find(label).unwrap())
}

/// A hook that bars the assertion `number` and no other.
/// The hook lies in the image's flash page, past its code: RAM outside page 1 is not executable.
const HOOK_AT: u16 = 0x7FC0;

fn put_hook(eg: &mut Eg, code: &[u8]) {
    let end = usize::from(EG.org) + EG.code.len();
    assert!(
        end < usize::from(HOOK_AT),
        "the image runs into the hook at {HOOK_AT:#x}: it ends at {end:#x}"
    );
    eg.rig
        .m
        .load_flash(mcemu::FLASH_TEST_PAGE, usize::from(HOOK_AT - 0x4000), code);
}

fn install_hook(b: &mut Both, label: &str) {
    let n = b.mirror.number(label) as u16;
    b.trial.bar([b.mirror.db.find(label).unwrap()]);
    assert!(n < 0x100);
    let code = [
        0x7D, 0xEE, n as u8, 0xB4, 0x20, 0x03, 0x3E, 0x01, 0xC9, 0xAF, 0xC9,
    ];
    put_hook(&mut b.eg, &code);
    b.hook = HOOK_AT;
}

/// The engine alone, with the model unable to name the step: the status, the session unchanged.
fn engine_only(b: &mut Both, entry: &str, goal: u8, number: u16, status: u8, ctx: &str) {
    let before = b.snapshot();
    let mut regs = b.eg.regs(goal, number);
    regs.de = 0;
    assert_eq!(b.eg.call(entry, regs).status(), status, "{ctx}");
    assert!(b.snapshot() == before, "{ctx}: the session changed");
}

#[test]
fn a_barred_assertion_is_refused_before_the_goal_is_looked_at() {
    let f = fixture();
    with(&f, "t", WS_BELOW, |b| {
        install_hook(b, "ax-1");
        let (one, id) = (apply(b, "ax-1"), apply(b, "ax-id"));
        b.refused(0, one, BARRED, "barred on a goal");
        b.refused(9, one, BARRED, "barred on no goal: the bar comes first");
        b.refused(1, id, NO_GOAL, "the first goal past the table");
        let before = b.snapshot();
        b.taken(0, apply_or(b, "ax-last"), "an assertion the hook lets by");
        assert!(b.snapshot() != before);
    });
}

fn apply_or(b: &Both, label: &str) -> Act {
    apply(b, label)
}

#[test]
fn a_closed_or_applied_goal_is_not_open_whatever_else_is_wrong_with_the_step() {
    let f = fixture();
    with(&f, "t", WS_ABOVE, |b| {
        let (mp, late) = (apply(b, "ax-mp"), apply(b, "ax-late"));
        b.taken(0, mp, "ax-mp");
        b.refused(0, mp, NOT_OPEN, "an applied goal");
        b.refused(0, late, NOT_OPEN, "an applied goal and a forward assertion");
        install_hook(b, "ax-mp");
        b.refused(0, mp, BARRED, "an applied goal and a barred assertion");
        b.hook = 0;
        b.trial.bar([]);
        b.refused(1, late, FORWARD, "a bare goal and a forward assertion");
        b.taken(
            2,
            Act::Close(b.mirror.db.find("t.2").unwrap()),
            "close goal 2",
        );
        b.refused(2, mp, NOT_OPEN, "a closed goal");
    });
}

#[test]
fn an_assertion_is_forward_from_the_theorems_own_number_and_not_before() {
    let f = fixture();
    with(&f, "t", WS_BELOW, |b| {
        let theorem = b.mirror.number("t");
        assert_eq!(b.mirror.number("ax-last"), theorem - 1);
        assert_eq!(b.mirror.number("ax-late"), theorem + 1);
        let (last, late) = (apply(b, "ax-last"), apply(b, "ax-late"));
        let own = Act::Apply(b.mirror.db.find("t").unwrap());
        b.refused(0, late, FORWARD, "the number after the theorem's");
        b.refused(0, own, FORWARD, "the theorem's own number");
        b.taken(0, last, "the number before the theorem's");
    });
}

#[test]
fn a_number_past_the_library_is_not_an_assertion_and_that_comes_before_forward() {
    let f = fixture();
    with(&f, "t", WS_ABOVE, |b| {
        let count = b.mirror.catalog.assertion_count() as u16;
        let theorem = b.mirror.number("t") as u16;
        assert!(count > theorem + 1, "assertions after the theorem");
        engine_only(b, "EG_APPLY", 0, count, NOT_ASSERTION, "past the last");
        engine_only(b, "EG_APPLY", 0, 0xFFFF, NOT_ASSERTION, "far past");
        assert_eq!(b.mirror.number("wlate"), usize::from(count) - 1);
        let last = b.mirror.number("t4") as u16;
        assert_eq!(last, count - 2);
        engine_only(
            b,
            "EG_APPLY",
            0,
            last,
            FORWARD,
            "the last provable assertion",
        );
    });
}

#[test]
fn a_bare_unknown_takes_no_assertion_and_a_close_may_close_one() {
    let f = fixture();
    with(&f, "t", WS_BELOW, |b| {
        let (mp, id) = (apply(b, "ax-mp"), apply(b, "ax-id"));
        b.taken(0, mp, "ax-mp");
        b.refused(1, id, BARE, "a bare goal");
        let min = Act::Close(b.mirror.db.find("t.1").unwrap());
        b.taken(1, min, "closing the bare goal with a hypothesis");
    });
}

#[test]
fn a_close_names_a_hypothesis_of_the_theorem() {
    let f = fixture();
    with(&f, "t", WS_ABOVE, |b| {
        let nhyp = b.eg.var("V_NHYP") as u16;
        assert_eq!(nhyp, 2);
        engine_only(
            b,
            "EG_CLOSE",
            0,
            nhyp,
            NO_HYP,
            "the first index past the hypotheses",
        );
        engine_only(b, "EG_CLOSE", 0, 0x100, NO_HYP, "an index past a byte");
        engine_only(b, "EG_CLOSE", 1, 0, NO_GOAL, "no goal");
        let ax = b.mirror.db.find("ax-1").unwrap();
        assert_eq!(b.trial.close(0, ax), Err(Error::NotAHypothesis));
        let last = Act::Close(b.mirror.db.find("t.2").unwrap());
        engine_only(
            b,
            "EG_CLOSE",
            0,
            nhyp - 1,
            CONSTRUCTOR,
            "the last hypothesis",
        );
        let model = b.trial.close(0, b.mirror.db.find("t.2").unwrap());
        assert!(matches!(model, Err(Error::Unify(_))), "{last:?}");
    });
}

#[test]
fn a_clash_gives_back_the_old_unknown_it_bound_on_the_way() {
    let f = fixture();
    with(&f, "t", WS_ACROSS, |b| {
        let (mp, ax1) = (apply(b, "ax-mp"), apply(b, "ax-1"));
        b.taken(0, mp, "ax-mp");
        let bound = |b: &mut Both| {
            let st = crate::state::State::read(&mut b.eg);
            (0..st.unknowns()).filter(|&m| st.unknown(m).0 != 0).count()
        };
        let before = bound(b);
        b.refused(
            2,
            ax1,
            CONSTRUCTOR,
            "ax-1 on ( ?ph -> ps ) binds ?ph, then ps is not a ( )",
        );
        assert_eq!(bound(b), before, "the bindings are as they were");
    });
}

#[test]
fn an_unknown_inside_the_term_it_would_take_is_refused_by_the_occurs_check() {
    let f = fixture();
    with(&f, "t", WS_BELOW, |b| {
        let (dup, id) = (apply(b, "dup"), apply(b, "ax-id"));
        b.taken(0, dup, "dup");
        b.refused(1, id, OCCURS, "( ?ph -> ?ph ) on ( ?ph -> ( ?ph -> ?ph ) )");
    });
}

#[test]
fn a_distinct_variable_pair_the_theorem_does_not_declare_is_refused() {
    let f = fixture();
    with(&f, "t3", WS_ABOVE, |b| {
        let ax5 = apply(b, "ax-5");
        b.refused(0, ax5, DISTINCT, "ax-5 on a theorem with no $d");
    });
    with(&f, "t3d", WS_ABOVE, |b| {
        let ax5 = apply(b, "ax-5");
        b.taken(0, ax5, "ax-5 on a theorem with the $d");
    });
}

#[test]
fn a_step_that_breaks_a_rule_and_comes_after_a_forward_one_answers_forward() {
    let f = fixture();
    with(&f, "t", WS_BELOW, |b| {
        let (late2, twin) = (apply(b, "ax-late2"), apply(b, "ax-id"));
        b.refused(0, late2, FORWARD, "forward and a clash");
        let one = apply(b, "ax-1");
        b.refused(0, one, CONSTRUCTOR, "the clash alone");
        b.refused(0, twin, CONSTRUCTOR, "the twin of the forward one alone");
    });
}

#[test]
fn no_entry_answers_before_a_session_and_the_bar_does_not_come_first() {
    let f = fixture();
    let grammar = Grammar::new(&f.db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&f.db, &grammar, crc(&f.bytes));
    let mirror = Mirror::new(&f.db, catalog, &f.bytes);
    let mut eg = Eg::new(&f.bytes, WS_BELOW);
    eg.rig.poke(WS_BELOW, &vec![0x5A; k("EG_SIZE")]);
    let mut regs = eg.regs(0, mirror.number("ax-1") as u16);
    regs.de = 0;
    assert_eq!(eg.call("EG_APPLY", regs).status(), NO_SESSION);
    put_hook(&mut eg, &[0x3E, 0x01, 0xC9]);
    regs.de = HOOK_AT;
    assert_eq!(eg.call("EG_APPLY", regs).status(), NO_SESSION, "bar after");
    for entry in [
        "EG_CLOSE",
        "EG_LOG_START",
        "EG_GOAL",
        "EG_COUNTS",
        "EG_FOLLOWING",
    ] {
        assert_eq!(
            eg.call(entry, eg.regs(0, LOG_AT)).status(),
            NO_SESSION,
            "{entry}"
        );
    }
    assert_eq!(eg.resolve(k("EG_HEAP"), 8).0, NO_SESSION);
}

/// Every syntax axiom of the fixture applied to goal 0 and to a bare goal: the model's
/// NotAnAssertion, which the engine answers from the typecode of the assertion's conclusion.
#[test]
fn a_syntax_axiom_is_not_an_assertion_wherever_it_lies_and_whatever_else_is_wrong() {
    let f = fixture();
    with(&f, "t", WS_BELOW, |b| {
        let theorem = b.mirror.number("t");
        let syntax: Vec<&str> = ["wi", "wn", "wal", "wlate"].into();
        assert_eq!(syntax.len(), b.mirror.syntax.len());
        assert!(b.mirror.number("wlate") > theorem && b.mirror.number("wi") < theorem);
        for label in &syntax {
            b.refused(0, apply(b, label), NOT_ASSERTION, label);
        }
        b.taken(0, apply(b, "ax-mp"), "ax-mp");
        for label in &syntax {
            b.refused(1, apply(b, label), NOT_ASSERTION, "a bare goal");
            b.refused(0, apply(b, label), NOT_OPEN, "an applied goal comes first");
            b.refused(9, apply(b, label), NO_GOAL, "no goal comes first");
        }
        install_hook(b, "wi");
        b.refused(1, apply(b, "wi"), BARRED, "the bar comes first");
        b.refused(1, apply(b, "wn"), NOT_ASSERTION, "the hook lets wn by");
        b.hook = 0;
        b.trial.bar([]);
        b.refused(
            2,
            apply(b, "ax-late"),
            FORWARD,
            "a forward axiom is not a syntax axiom",
        );
        let before = b.snapshot();
        b.taken(
            1,
            Act::Close(b.mirror.db.find("t.1").unwrap()),
            "a close still works",
        );
        assert!(b.snapshot() != before);
    });
}
