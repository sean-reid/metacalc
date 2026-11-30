mod support;

use mcedit::{Act, Candidate, Candidates, Error, Step};
use support::{catalog, id, snapshot, start};

const SRC: &str = "
$c ( ) -> -. wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
a1 $a |- ( ph -> ( ps -> ph ) ) $.
a2 $a |- ( ph -> ph ) $.
a3 $a |- ( ( ph -> ps ) -> ( ps -> ph ) ) $.
a4 $a |- -. -. ph $.
a5 $a |- -. ph $.
a6 $a |- ( ph -> ( ps -> ph ) ) $.
${
  b1.1 $e |- ph $.
  b1 $a |- ps $.
$}
${
  b2.1 $e |- ph $.
  b2.2 $e |- ps $.
  b2 $a |- ch $.
$}
${
  c1.1 $e |- ps $.
  c1 $a |- ( ph -> ( ps -> ph ) ) $.
$}
${ au1 $p |- ( ph -> ph ) $= ? $. $}
${ n1 $p |- ( ph -> ps ) $= ? $. $}
${
  th.1 $e |- ps $.
  th $p |- ( ph -> ( ps -> ph ) ) $= ? $.
$}
late $a |- ( ph -> ( ps -> ph ) ) $.
${
  b3.1 $e |- ph $.
  b3 $a |- ps $.
$}
";

fn labels(cat: &mcedit::Catalog, ids: &[u32]) -> Vec<String> {
    ids.iter().map(|&i| cat.db.stmt(i).label.clone()).collect()
}

#[test]
fn the_section_orders_by_top_axiom_then_size_then_number_with_bare_conclusions_last() {
    let cat = catalog(SRC);
    // wi before wn; within wi 3, then the 2s by number, then the 1s by number; the bare run last
    let expected = [
        "a3", "a1", "a6", "c1", "th", "late", "a2", "au1", "n1", "a4", "a5", "b1", "b2", "b3",
    ];
    assert_eq!(labels(&cat, cat.section()), expected);
}

#[test]
fn candidates_are_the_goals_run_then_the_bare_run_cut_at_the_theorem() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "th");
    let list = |t: &mut mcedit::Trial, limit| match t.candidates(0, limit).unwrap() {
        Candidates::List(l) => l,
        other => panic!("{other:?}"),
    };
    let found = list(&mut t, 50);
    let at = |label: &str, new_goals| Candidate {
        assertion: id(&cat, label),
        new_goals,
    };
    // c1's hypothesis equals the theorem's, so it leaves nothing; th and late come too late,
    // a3 and a2 do not unify, b3 comes after the theorem
    assert_eq!(
        found,
        [
            at("a1", 0),
            at("a6", 0),
            at("c1", 0),
            at("n1", 0),
            at("b1", 1),
            at("b2", 2)
        ]
    );
    assert_eq!(list(&mut t, 3), found[..3]);
    assert_eq!(list(&mut t, 0), []);
}

#[test]
fn a_barred_assertion_is_listed_but_refused_at_apply() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "th");
    t.bar([id(&cat, "a6")]);
    let before = snapshot(&t);
    let Ok(Candidates::List(found)) = t.candidates(0, 50) else {
        panic!("no list");
    };
    assert!(found.iter().any(|c| c.assertion == id(&cat, "a6")));
    assert_eq!(t.apply(0, id(&cat, "a6")), Err(Error::Barred));
    assert_eq!(snapshot(&t), before);
    t.apply(0, id(&cat, "a1")).unwrap();
}

#[test]
fn auto_does_not_use_a_barred_assertion_and_still_counts_the_attempt() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "au1");
    // a3, a1, a6 and c1 fit the top symbol and fail; a2 solves it
    let run = t.auto(0, || false).unwrap();
    assert_eq!(run.attempts, 5);
    assert_eq!(
        run.outcome,
        mcedit::AutoOutcome::Found(vec![Step {
            goal: 0,
            act: Act::Apply(id(&cat, "a2"))
        }])
    );
    t.bar([id(&cat, "a2")]);
    let before = snapshot(&t);
    let run = t.auto(0, || false).unwrap();
    // a2 counts, then b1 and b2 apply and leave a goal with an unknown
    assert_eq!(run.outcome, mcedit::AutoOutcome::Nothing);
    assert_eq!(run.attempts, 7);
    assert_eq!(snapshot(&t), before);
}

#[test]
fn the_hook_is_asked_before_each_attempt_and_can_stop_the_search() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "n1");
    let mut asked = 0;
    let run = t
        .auto(0, || {
            asked += 1;
            false
        })
        .unwrap();
    // a3, a1, a6, c1, a2, au1 fail on the top symbol's children, b1 and b2 leave unknowns
    assert_eq!(
        (run.outcome, run.attempts, asked),
        (mcedit::AutoOutcome::Nothing, 8, 8)
    );
    let mut asked = 0;
    let before = snapshot(&t);
    let run = t
        .auto(0, || {
            asked += 1;
            asked == 3
        })
        .unwrap();
    assert_eq!(
        (run.outcome, run.attempts, asked),
        (mcedit::AutoOutcome::Stopped, 2, 3)
    );
    assert_eq!(snapshot(&t), before);
}

#[test]
fn candidates_and_auto_leave_the_trial_as_it_was() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "au1");
    t.apply(0, id(&cat, "a1")).unwrap_err();
    let before = snapshot(&t);
    assert!(matches!(t.candidates(0, 50), Ok(Candidates::List(_))));
    assert_eq!(snapshot(&t), before);
    let run = t.auto(0, || false).unwrap();
    assert!(matches!(run.outcome, mcedit::AutoOutcome::Found(_)));
    assert_eq!(snapshot(&t), before);
}

#[test]
fn a_goal_that_does_not_exist_or_is_closed_has_no_candidates() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "th");
    for goal in [1, 99, u32::MAX] {
        assert_eq!(t.candidates(goal, 9), Err(Error::NoSuchGoal), "{goal}");
    }
    t.close(0, id(&cat, "th.1")).unwrap_err();
    t.apply(0, id(&cat, "c1")).unwrap();
    assert_eq!(t.candidates(0, 9), Err(Error::GoalNotOpen));
}
