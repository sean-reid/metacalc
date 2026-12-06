mod support;

use mcedit::{Cap, Error, MAX_GOALS, Saved, Trial};
use support::{catalog, forge, id, number, snapshot, start};

const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}
${ nf.1 $e |- ph $. nf $a |- ( ph -> ph ) $. $}
${ r1.1 $e |- ph $. r1 $p |- ( ps -> ph ) $= ? $. $}
${ rr.1 $e |- ph $. rr $p |- ph $= ? $. $}
${ late $p |- ( ph -> ph ) $= ? $. $}
";

/// A library whose `big` has 95 hypotheses, and so makes 96 goals in one step.
fn full_table() -> String {
    let hyps: String = (0..95)
        .map(|i| format!("big.{i} $e |- ( ph -> ps ) $. "))
        .collect();
    format!("{SRC}${{ {hyps} big $a |- ( ph -> ps ) $. $}}\n${{ t $p |- ( ph -> ps ) $= ? $. $}}\n")
}

#[test]
fn a_full_goal_table_refuses_before_it_unifies() {
    let cat = catalog(&full_table());
    let mut t = start(&cat, "t");
    // nf concludes ( ph -> ph ), which does not fit ( ph -> ps ), and would add a goal
    assert!(matches!(t.apply(0, id(&cat, "nf")), Err(Error::Unify(_))));
    t.apply(0, id(&cat, "big")).unwrap();
    assert_eq!(t.session().goal_count(), MAX_GOALS);
    let before = snapshot(&t);
    assert_eq!(t.apply(95, id(&cat, "nf")), Err(Error::Cap(Cap::Goals)));
    assert_eq!(snapshot(&t), before);
}

#[test]
fn a_barred_assertion_is_refused_before_a_bare_unknown_is() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r1");
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    assert!(t.session().is_bare(1));
    assert_eq!(t.apply(1, id(&cat, "ax-1")), Err(Error::BareUnknown));
    t.bar([id(&cat, "ax-1")]);
    let before = snapshot(&t);
    assert_eq!(t.apply(1, id(&cat, "ax-1")), Err(Error::Barred));
    assert_eq!(snapshot(&t), before);
}

#[test]
fn a_goal_that_is_not_open_is_refused_before_an_assertion_that_is_not_usable() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "r1");
    assert_eq!(t.apply(0, id(&cat, "late")), Err(Error::Forward));
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    let before = snapshot(&t);
    assert_eq!(t.apply(0, id(&cat, "late")), Err(Error::GoalNotOpen));
    assert_eq!(t.apply(99, id(&cat, "late")), Err(Error::NoSuchGoal));
    assert_eq!(snapshot(&t), before);
}

/// The position of the step that does not replay and the model's reason.
fn opened(theorem: &str, steps: &[(u8, u16)]) -> Result<(), (usize, Error)> {
    let cat = catalog(SRC);
    match Trial::open(cat.clone(), &forge(&cat, theorem, steps)) {
        Ok(_) => Ok(()),
        Err(Error::Saved(Saved::Replay(at, why))) => Err((at, *why)),
        Err(Error::Saved(other)) => panic!("{other:?}"),
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn saved_bytes_that_do_not_replay_are_refused_at_the_step_that_fails() {
    let cat = catalog(SRC);
    let n = |label: &str| number(&cat, label);
    let (mp, ax1) = (n("ax-mp"), n("ax-1"));
    let close = |index: u16| 0x4000 | index;

    // an assertion numbered at the theorem or after it
    for number in [n("r1"), n("late")] {
        assert_eq!(opened("r1", &[(0x80, number)]), Err((0, Error::Forward)));
        assert_eq!(
            opened("r1", &[(0x80, mp), (0x82, number)]),
            Err((1, Error::Forward))
        );
    }
    assert_eq!(opened("r1", &[(0x80, mp), (0x82, ax1)]), Ok(()));
    // a number that is no assertion of the library
    assert_eq!(
        opened("r1", &[(0x80, 0x3fff)]),
        Err((0, Error::NotAnAssertion))
    );

    // a step on a goal that is closed, or applied, or does not exist
    assert_eq!(opened("rr", &[(0x80, close(0))]), Ok(()));
    assert_eq!(
        opened("rr", &[(0x80, close(0)), (0x80, close(0))]),
        Err((1, Error::GoalNotOpen))
    );
    assert_eq!(
        opened("r1", &[(0x80, mp), (0x80, ax1)]),
        Err((1, Error::GoalNotOpen))
    );
    assert_eq!(opened("r1", &[(0x85, ax1)]), Err((0, Error::NoSuchGoal)));
    assert_eq!(
        opened("r1", &[(0x80, mp), (0x83, ax1)]),
        Err((1, Error::NoSuchGoal))
    );

    // a hypothesis index past the theorem's own count
    assert_eq!(
        opened("r1", &[(0x80, mp), (0x81, close(1))]),
        Err((1, Error::NotAHypothesis))
    );
    assert_eq!(
        opened("late", &[(0x80, close(0))]),
        Err((0, Error::NotAHypothesis))
    );
    assert_eq!(
        opened("r1", &[(0x80, close(2))]),
        Err((0, Error::NotAHypothesis))
    );
    assert_eq!(
        opened("rr", &[(0x80, close(1))]),
        Err((0, Error::NotAHypothesis))
    );
}
