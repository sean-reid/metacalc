mod support;

use mcedit::{Cap, Error, MAX_GOALS};
use support::{catalog, id, snapshot, start};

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
