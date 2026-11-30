mod support;

use mcedit::{Act, AutoOrder, AutoOutcome, Error, Step};
use support::{catalog, id, snapshot, start};

const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
j $a |- ( ph -> ph ) $.
x1 $a |- ( ph -> ps ) $.
x2 $a |- ( ( ph -> ps ) -> ph ) $.
${
  d1.1 $e |- ( ph -> ph ) $.
  d1 $a |- ( ( ph -> ph ) -> ps ) $.
$}
${ au $p |- ( ( ph -> ph ) -> ph ) $= ? $. $}
${ ad $p |- ( ( ph -> ph ) -> ( ph -> ph ) ) $= ? $. $}
${
  ah.1 $e |- ( ph -> ps ) $.
  ah $p |- ( ph -> ps ) $= ? $.
$}
${
  u1.1 $e |- ( ph -> ps ) $.
  u1 $a |- ( ph -> ph ) $.
$}
${ uu $p |- ( ph -> ph ) $= ? $. $}
";

fn apply(goal: u32, cat: &mcedit::Catalog, label: &str) -> Step {
    Step {
        goal,
        act: Act::Apply(id(cat, label)),
    }
}

#[test]
fn candidate_order_and_database_order_find_different_steps() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "au");
    // larger first: x2 at once. Database order: j fails, then x1.
    let run = t.auto(0, || false).unwrap();
    assert_eq!(run.outcome, AutoOutcome::Found(vec![apply(0, &cat, "x2")]));
    assert_eq!(run.attempts, 1);
    let run = t.auto_ordered(0, AutoOrder::Database, || false).unwrap();
    assert_eq!(run.outcome, AutoOutcome::Found(vec![apply(0, &cat, "x1")]));
    assert_eq!(run.attempts, 2);
}

#[test]
fn a_hypothesis_closes_the_goal_before_any_assertion_is_tried() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "ah");
    let run = t.auto(0, || panic!("no attempt is made")).unwrap();
    assert_eq!(run.attempts, 0);
    let close = Step {
        goal: 0,
        act: Act::Close(id(&cat, "ah.1")),
    };
    assert_eq!(run.outcome, AutoOutcome::Found(vec![close]));
}

#[test]
fn auto_nests_two_applications_and_the_caller_logs_them_as_one_group() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "ad");
    let before = snapshot(&t);
    let run = t.auto(0, || false).unwrap();
    // x2 fails, d1 applies and leaves ( ph -> ph ), where x2, d1 and au fail and j solves it
    let steps = vec![apply(0, &cat, "d1"), apply(1, &cat, "j")];
    assert_eq!(run.outcome, AutoOutcome::Found(steps.clone()));
    assert_eq!(run.attempts, 6);
    assert_eq!(snapshot(&t), before);
    t.group(&steps).unwrap();
    assert_eq!(
        t.log().iter().map(|l| l.first).collect::<Vec<_>>(),
        [true, false]
    );
    assert!(t.finished());
    assert_eq!(t.undo(), Ok(0));
    assert_eq!(snapshot(&t), before);
}

#[test]
fn auto_needs_an_open_goal_with_no_unknown() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "uu");
    t.apply(0, id(&cat, "u1")).unwrap();
    assert_eq!(t.session().show_goal(1).as_deref(), Some("|- ( ph -> ?1 )"));
    let before = snapshot(&t);
    assert_eq!(t.auto(1, || false), Err(Error::HasUnknowns));
    assert_eq!(t.auto(0, || false), Err(Error::GoalNotOpen));
    assert_eq!(t.auto(7, || false), Err(Error::NoSuchGoal));
    assert_eq!(snapshot(&t), before);
}

fn budget_db() -> String {
    let n = 600;
    let consts: String = (1..=n).map(|i| format!(" c{i}")).collect();
    let mut src = format!(
        "$c ( ) -> wff |-{consts} $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\nwi $a wff ( ph -> ps ) $.\n"
    );
    for i in 1..=n {
        src.push_str(&format!("wc{i} $a wff c{i} $.\n"));
    }
    for i in 1..=n {
        src.push_str(&format!("f{i} $a |- ( ph -> c{i} ) $.\n"));
    }
    src.push_str("${ t500 $p |- ( ph -> c500 ) $= ? $. $}\n");
    src.push_str("${ t501 $p |- ( ph -> c501 ) $= ? $. $}\n");
    src
}

#[test]
fn the_budget_is_500_attempts_found_at_the_500th_and_stopped_at_the_501st() {
    let cat = catalog(&budget_db());
    let mut asked = 0;
    let mut t = start(&cat, "t500");
    let run = t
        .auto(0, || {
            asked += 1;
            false
        })
        .unwrap();
    assert_eq!(
        run.outcome,
        AutoOutcome::Found(vec![apply(0, &cat, "f500")])
    );
    assert_eq!((run.attempts, asked), (500, 500));

    let mut asked = 0;
    let mut t = start(&cat, "t501");
    let run = t
        .auto(0, || {
            asked += 1;
            false
        })
        .unwrap();
    assert_eq!(run.outcome, AutoOutcome::Stopped);
    assert_eq!((run.attempts, asked), (500, 500));
}

#[test]
fn the_hook_stops_a_search_that_would_have_found_it() {
    let cat = catalog(&budget_db());
    let mut t = start(&cat, "t500");
    let before = snapshot(&t);
    let mut asked = 0;
    let run = t
        .auto(0, || {
            asked += 1;
            asked == 400
        })
        .unwrap();
    assert_eq!(
        (run.outcome, run.attempts, asked),
        (AutoOutcome::Stopped, 399, 400)
    );
    assert_eq!(snapshot(&t), before);
}

const CHAIN: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
j $a |- ( ph -> ph ) $.
${ a1.1 $e |- ( ph -> ph ) $. a1 $a |- ( ( ph -> ph ) -> ph ) $. $}
${ a2.1 $e |- ( ( ph -> ph ) -> ph ) $. a2 $a |- ( ( ( ph -> ph ) -> ph ) -> ph ) $. $}
${ three $p |- ( ( ( ps -> ps ) -> ps ) -> ps ) $= ? $. $}
${ two $p |- ( ( ps -> ps ) -> ps ) $= ? $. $}
";

#[test]
fn a_goal_that_needs_three_nested_applications_is_beyond_auto_and_two_is_not() {
    let cat = catalog(CHAIN);
    let mut two = start(&cat, "two");
    // three and a2 fail to unify, a1 applies and leaves ( ps -> ps ), where three, a2 and a1 fail
    // and j solves it
    let run = two.auto(0, || false).unwrap();
    assert_eq!(
        run.outcome,
        AutoOutcome::Found(vec![apply(0, &cat, "a1"), apply(1, &cat, "j")])
    );
    assert_eq!(run.attempts, 7);

    let mut three = start(&cat, "three");
    let before = snapshot(&three);
    let run = three.auto(0, || false).unwrap();
    // a2 applies and leaves ( ( ps -> ps ) -> ps ); a2 fails there, a1 applies and its goal is
    // past the depth, j fails; then a1 and j fail on the goal itself
    assert_eq!((run.outcome, run.attempts), (AutoOutcome::Nothing, 6));
    assert_eq!(snapshot(&three), before);
    // by hand the three steps close it
    three.apply(0, id(&cat, "a2")).unwrap();
    three.apply(1, id(&cat, "a1")).unwrap();
    three.apply(2, id(&cat, "j")).unwrap();
    assert!(three.finished());
}
