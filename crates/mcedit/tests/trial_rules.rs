mod support;

use mcedit::{Candidates, Error, GoalId, GoalState, Violation, ViolationKind};
use support::{catalog, id, snapshot, start};

const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${
  min $e |- ph $.
  maj $e |- ( ph -> ps ) $.
  ax-mp $a |- ps $.
$}
${
  ii.1 $e |- ph $.
  ii.2 $e |- ps $.
  ax-ii $a |- ( ph -> ps ) $.
$}
${
  cut.1 $e |- ( ph -> ps ) $.
  cut $a |- ( ph -> ch ) $.
$}
${
  $d ph ch $.
  axf.1 $e |- ( ch -> ps ) $.
  axf $a |- ( ph -> ps ) $.
$}
axv $a |- ( ph -> ps ) $.
${
  r1.1 $e |- ph $.
  r1.2 $e |- ps $.
  r1 $p |- ( ph -> ps ) $= ? $.
$}
${
  r2.1 $e |- ph $.
  r2.2 $e |- ph $.
  r2.3 $e |- ps $.
  r2 $p |- ( ph -> ps ) $= ? $.
$}
${
  r3.1 $e |- ph $.
  r3 $p |- ( ps -> ph ) $= ? $.
$}
${
  r4.1 $e |- ( ph -> ps ) $.
  r4 $p |- ( ph -> ps ) $= ? $.
$}
${
  a7 $p |- ( ph -> ch ) $= ? $.
$}
${
  $d ps ch $.
  b7 $p |- ( ps -> ch ) $= ? $.
$}
${
  n7 $p |- ( ( ph -> ( ps -> ch ) ) -> ch ) $= ? $.
$}
${
  thr.1 $e |- ph $.
  thr.2 $e |- ps $.
  thr.3 $e |- ch $.
  thr $a |- ( ph -> ( ps -> ch ) ) $.
$}
anyax $a |- ps $.
${
  rt.1 $e |- ph $.
  rt $p |- ( ph -> ( ps -> ch ) ) $= ? $.
$}
${
  ex.1 $e |- ( ph -> ( ps -> ph ) ) $.
  ex $a |- ( ps -> ( ph -> ps ) ) $.
$}
${ u1 $p |- ( ch -> ( ph -> ch ) ) $= ? $. $}
";

fn state(t: &mcedit::Trial, goal: GoalId) -> GoalState {
    t.session().goal(goal).unwrap().state
}

#[test]
fn a_new_goal_equal_to_a_hypothesis_is_closed_in_the_step_and_one_undo_reopens_the_parent() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r1");
    let fresh = snapshot(&t);
    t.apply(0, id(&cat, "ax-ii")).unwrap();
    assert_eq!(t.session().goal_count(), 3);
    assert_eq!(
        state(&t, 1),
        GoalState::Closed {
            hyp: id(&cat, "r1.1")
        }
    );
    assert_eq!(
        state(&t, 2),
        GoalState::Closed {
            hyp: id(&cat, "r1.2")
        }
    );
    assert_eq!(t.log().len(), 1);
    assert!(t.finished());
    assert_eq!(t.undo(), Ok(0));
    assert_eq!(state(&t, 0), GoalState::Open);
    assert_eq!(snapshot(&t), fresh);
}

#[test]
fn the_first_hypothesis_in_the_theorems_order_closes_the_goal() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r2");
    t.apply(0, id(&cat, "ax-ii")).unwrap();
    assert_eq!(
        state(&t, 1),
        GoalState::Closed {
            hyp: id(&cat, "r2.1")
        }
    );
    assert_eq!(
        state(&t, 2),
        GoalState::Closed {
            hyp: id(&cat, "r2.3")
        }
    );
}

#[test]
fn a_goal_that_equals_a_hypothesis_only_after_a_later_binding_stays_open() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r3");
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    assert_eq!(t.session().show_goal(1).as_deref(), Some("|- ?0"));
    t.apply(2, id(&cat, "ax-1")).unwrap();
    assert_eq!(t.session().show_goal(1).as_deref(), Some("|- ph"));
    assert_eq!(state(&t, 1), GoalState::Open);
    assert!(!t.finished());
    t.close(1, id(&cat, "r3.1")).unwrap();
    assert!(t.finished());
}

#[test]
fn a_goal_that_matches_a_hypothesis_but_holds_an_unknown_stays_open() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r4");
    t.apply(0, id(&cat, "cut")).unwrap();
    assert_eq!(t.session().show_goal(1).as_deref(), Some("|- ( ph -> ?1 )"));
    assert_eq!(state(&t, 1), GoalState::Open);
    assert_eq!(t.session().hypotheses().len(), 1);
}

const DV: &str = "
$c ( ) -> A. wff |- setvar $.
$v ph ps x y $.
wph $f wff ph $.
wps $f wff ps $.
vx $f setvar x $.
vy $f setvar y $.
wi $a wff ( ph -> ps ) $.
wal $a wff A. x ph $.
${
  $d x ph $.
  ax-5 $a |- ( ph -> A. x ph ) $.
$}
${ bad $p |- ( ps -> A. y ps ) $= ? $. $}
${ $d y ps $. ok $p |- ( ps -> A. y ps ) $= ? $. $}
${ $d y ps $. shared $p |- ( ( ps -> A. y ps ) -> A. y ( ps -> A. y ps ) ) $= ? $. $}
";

#[test]
fn a_step_that_breaks_a_distinct_variable_rule_is_refused_and_changes_nothing() {
    let cat = catalog(DV);
    let sym = |name: &str| cat.db.syms.iter().position(|s| s.name == name).unwrap() as u32;
    let ax5 = id(&cat, "ax-5");
    let pair = |a: u32, b: u32| (a.min(b), a.max(b));
    for (theorem, vars, kind) in [
        ("bad", pair(sym("ps"), sym("y")), ViolationKind::Undeclared),
        ("shared", pair(sym("y"), sym("y")), ViolationKind::Shared),
    ] {
        let mut t = start(&cat, theorem);
        let before = snapshot(&t);
        let bytes = t.save(None);
        let expected = Violation {
            assertion: ax5,
            x: vars.0,
            y: vars.1,
            kind,
        };
        assert_eq!(
            t.apply(0, ax5),
            Err(Error::Distinct(vec![expected])),
            "{theorem}"
        );
        assert_eq!(t.save(None), bytes);
        assert_eq!(snapshot(&t), before);
        assert!(!t.finished());
    }
    let mut ok = start(&cat, "ok");
    ok.apply(0, ax5).unwrap();
    assert!(ok.finished());
}

#[test]
fn a_goal_that_is_a_bare_unknown_has_nothing_to_apply() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r3");
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    let before = snapshot(&t);
    let bytes = t.save(None);
    assert_eq!(t.apply(1, id(&cat, "ax-1")), Err(Error::BareUnknown));
    assert_eq!(t.apply(1, id(&cat, "axv")), Err(Error::BareUnknown));
    assert_eq!(t.auto(1, || false), Err(Error::BareUnknown));
    assert_eq!(t.candidates(1, 10), Ok(Candidates::Unconstrained));
    assert_eq!(t.save(None), bytes);
    assert_eq!(snapshot(&t), before);
    t.close(1, id(&cat, "r3.1")).unwrap();
    assert_eq!(
        state(&t, 1),
        GoalState::Closed {
            hyp: id(&cat, "r3.1")
        }
    );
}

/// The leftover unknown after ax-v closes the hypothesis goal of the other assertion.
fn leftover(theorem: &str, first: &str) -> mcedit::Trial<'static> {
    let cat = catalog(SRC);
    let mut t = start(&cat, theorem);
    t.apply(0, id(&cat, first)).unwrap();
    assert!(t.session().is_open(1));
    t.apply(1, id(&cat, "axv")).unwrap();
    t
}

#[test]
fn an_unknown_left_at_the_finish_gets_the_theorems_own_variable_first() {
    let t = leftover("a7", "cut");
    let s = t.session();
    // cut made unknowns 0 to 2, axv 3 and 4; the proof leaves 4 free
    assert_eq!(s.store().meta_count(), 5);
    assert_eq!(s.store().unbound().count(), 0);
    let term = s.store().meta_term(4).unwrap();
    assert_eq!(s.show(term).as_deref(), Some("ph"));
    assert!(t.finished());
    assert_eq!(t.log().len(), 2);
}

#[test]
fn the_first_variable_that_breaks_no_rule_is_taken() {
    let t = leftover("b7", "axf");
    let s = t.session();
    // ps would share a variable with the term it must stay apart from; ch is declared apart
    let term = s.store().meta_term(3).unwrap();
    assert_eq!(s.show(term).as_deref(), Some("ch"));
    assert!(t.finished());
}

#[test]
fn an_unknown_no_variable_fits_stays_and_the_proof_is_not_finished() {
    let mut t = leftover("n7", "axf");
    let s = t.session();
    assert!((0..s.goal_count() as GoalId).all(|g| !s.is_open(g)));
    assert_eq!(s.store().unbound().collect::<Vec<_>>(), [3]);
    assert!(!t.finished());
    let bytes = t.save(None);
    assert_eq!(t.undo(), Ok(1));
    assert_eq!(t.save(None).len(), bytes.len() - 3);
}

#[test]
fn a_step_inside_auto_obeys_the_distinct_variable_rules() {
    let cat = catalog(DV);
    let mut bad = start(&cat, "bad");
    // ax-5 is the only provable assertion before the theorem, and applying it breaks a rule
    let run = bad.auto(0, || false).unwrap();
    assert_eq!(run.outcome, mcedit::AutoOutcome::Nothing);
    assert_eq!(run.attempts, 1);
    let mut ok = start(&cat, "ok");
    let run = ok.auto(0, || false).unwrap();
    assert_eq!(
        run.outcome,
        mcedit::AutoOutcome::Found(vec![mcedit::Step {
            goal: 0,
            act: mcedit::Act::Apply(id(&cat, "ax-5"))
        }])
    );
}

#[test]
fn the_screen_moves_to_the_next_open_goal_with_bare_unknowns_last() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r3");
    assert_eq!(t.following(None), Some(0));
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    assert_eq!(t.session().tree_order(), [(0, 0), (1, 1), (2, 1)]);
    // goal 1 is a bare unknown and waits behind goal 2, even from goal 0 and from goal 2 itself
    for after in [None, Some(0), Some(1), Some(2)] {
        assert_eq!(t.following(after), Some(2), "{after:?}");
    }
    t.apply(2, id(&cat, "axv")).unwrap();
    assert_eq!(t.following(Some(2)), Some(1));
    t.close(1, id(&cat, "r3.1")).unwrap();
    assert_eq!(t.following(Some(1)), None);
}

#[test]
fn rolling_a_session_back_to_a_checkpoint_reopens_what_the_steps_closed() {
    let cat = catalog(SRC);
    let theorem = id(&cat, "r3");
    let mut s = mcedit::Session::start_in(cat.clone(), theorem).unwrap();
    s.apply(0, id(&cat, "ax-mp")).unwrap();
    let mut expected = mcedit::Session::start_in(cat.clone(), theorem).unwrap();
    expected.apply(0, id(&cat, "ax-mp")).unwrap();
    let back = s.checkpoint();
    s.apply(2, id(&cat, "ax-1")).unwrap();
    s.close(1, id(&cat, "r3.1")).unwrap();
    assert!(s.status().open.is_empty());
    s.rollback(back);
    let show = |s: &mcedit::Session| {
        (
            (0..s.goal_count() as GoalId)
                .map(|g| (s.show_goal(g), s.goal(g).unwrap().state))
                .collect::<Vec<_>>(),
            s.ops().to_vec(),
            s.status(),
            s.sizes().terms,
        )
    };
    assert_eq!(show(&s), show(&expected));
    assert_eq!(s.status().open, [1, 2]);
}

#[test]
fn opened_bytes_close_a_new_goal_that_equals_a_hypothesis_and_undo_keeps_it_closed() {
    let cat = catalog(SRC);
    let number = |l: &str| support::number(&cat, l);
    let bytes = support::forge(
        &cat,
        "rt",
        &[
            (0x80, number("thr")),
            (0x82, number("anyax")),
            (0x83, number("anyax")),
        ],
    );
    let (mut t, _) = mcedit::Trial::open(cat.clone(), &bytes).unwrap();
    let closed = GoalState::Closed {
        hyp: id(&cat, "rt.1"),
    };
    assert_eq!(t.session().goal_count(), 4);
    assert_eq!(state(&t, 1), closed);
    assert!(matches!(state(&t, 2), GoalState::Applied { .. }));
    assert!(t.finished());
    assert_eq!(t.log().len(), 3, "the close is in no step of the log");
    for left in [2, 1] {
        assert_eq!(t.undo().map(|_| t.log().len()), Ok(left));
        assert_eq!(state(&t, 1), closed, "{left} steps left");
        assert!(!t.finished());
    }
    assert_eq!(t.session().status().open, [2, 3]);
}

#[test]
fn a_new_goal_equal_to_an_instance_of_an_assertion_with_no_hypotheses_stays_open() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "u1");
    t.apply(0, id(&cat, "ex")).unwrap();
    assert_eq!(
        t.session().show_goal(1).as_deref(),
        Some("|- ( ph -> ( ch -> ph ) )")
    );
    assert_eq!(state(&t, 1), GoalState::Open);
    assert!(t.session().hypotheses().is_empty());
    assert_eq!(t.log().len(), 1);
    assert!(!t.finished());
    t.apply(1, id(&cat, "ax-1")).unwrap();
    assert!(t.finished());
}

const WALKED: &str = "
$c ( ) -> wff |- setvar Q $.
$v ph ps x $.
wph $f wff ph $.
wps $f wff ps $.
vx $f setvar x $.
wi $a wff ( ph -> ps ) $.
${ $d x ph $. wq $a wff Q x ph $. $}
${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}
${ t.1 $e |- ph $. t.2 $e |- ( ph -> ps ) $. t $p |- ps $= ? $. $}
";

#[test]
fn a_proof_with_no_goal_open_no_unknown_and_a_broken_rule_is_not_finished() {
    let cat = catalog(WALKED);
    let mut t = start(&cat, "t");
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    t.close(1, id(&cat, "t.1")).unwrap();
    t.close(2, id(&cat, "t.2")).unwrap();
    assert!(t.finished());
    t.corrupt_metas();
    let status = t.session().status();
    assert!(status.open.is_empty(), "no goal is open");
    assert_eq!(
        t.session().store().unbound().count(),
        0,
        "no unknown is left"
    );
    assert!(
        status.corrupt && !status.clean(),
        "the rules cannot be checked"
    );
    assert!(!t.finished());
}
