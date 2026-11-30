mod common;

use common::*;
use mcedit::{Clash, Error, GoalState, Op, Session};

#[test]
fn modus_ponens_leaves_a_metavariable_that_a_close_resolves() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "t1");
    assert_eq!(s.show_goal(0).unwrap(), "|- ps");
    let out = s.apply(0, id(&db, "ax-mp")).unwrap();
    assert_eq!(out.goals, 1..3);
    assert_eq!(out.metas, 0..2);
    assert_eq!(s.show_goal(1).unwrap(), "|- ?0");
    assert_eq!(s.show_goal(2).unwrap(), "|- ( ?0 -> ps )");
    assert_eq!(s.status().open, [1, 2]);
    assert_eq!(s.status().metas, [0]);

    s.close(2, id(&db, "t1.2")).unwrap();
    assert_eq!(s.show_goal(1).unwrap(), "|- ph");
    assert!(s.status().metas.is_empty());
    assert_eq!(s.status().open, [1]);
    s.close(1, id(&db, "t1.1")).unwrap();
    assert!(s.status().open.is_empty());

    let done = s.export().unwrap();
    assert_eq!(labels(&db, &done), "wph wps t1.1 t1.2 ax-mp");
    assert_eq!(verified(&db, &done), Ok(()));
}

#[test]
fn a_failed_apply_changes_nothing() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "tax5-ok");
    let (sizes, saved) = (s.sizes(), s.ops().to_vec());
    assert_eq!(
        s.apply(0, id(&db, "ax-1")).unwrap_err(),
        Error::Unify(Clash::Constructor)
    );
    assert_eq!(s.sizes(), sizes);
    assert_eq!(s.ops(), saved);
    assert_eq!(s.show_goal(0).unwrap(), "|- ( ps -> A. y ps )");
    assert!(matches!(s.goal(0).unwrap().state, GoalState::Open));
    assert!(s.apply(0, id(&db, "ax-5")).is_ok());
}

#[test]
fn operations_on_the_wrong_things_are_refused() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "t1");
    assert_eq!(s.apply(7, id(&db, "ax-mp")), Err(Error::NoSuchGoal));
    assert_eq!(s.apply(0, id(&db, "wi")), Err(Error::NotAnAssertion));
    assert_eq!(s.apply(0, id(&db, "t1.1")), Err(Error::NotAnAssertion));
    assert_eq!(s.close(0, id(&db, "ax-1")), Err(Error::NotAHypothesis));
    s.close(0, id(&db, "t1.1")).unwrap_err();
    s.apply(0, id(&db, "ax-mp")).unwrap();
    assert_eq!(s.apply(0, id(&db, "ax-mp")), Err(Error::GoalNotOpen));
    assert_eq!(s.assign(9, 0), Err(Error::NoSuchMeta));
    assert_eq!(
        Session::start_in(cat.clone(), id(&db, "ax-mp")).err(),
        Some(Error::NotATheorem)
    );
}

#[test]
fn only_assertions_before_the_theorem_may_be_cited() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut early = session(&cat, "tfwd");
    assert_eq!(early.apply(0, id(&db, "tafter")), Err(Error::Forward));
    assert_eq!(early.apply(0, id(&db, "tfwd")), Err(Error::Forward));
    assert!(early.apply(0, id(&db, "a1i")).is_ok());

    let mut late = session(&cat, "tafter");
    assert!(late.apply(0, id(&db, "tfwd")).is_ok());
}

#[test]
fn assign_picks_a_declared_variable_of_the_right_typecode() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "t1");
    s.apply(0, id(&db, "ax-mp")).unwrap();
    assert_eq!(s.assign(0, sym(&db, "x")), Err(Error::NotAVariable));
    assert_eq!(s.assign(0, sym(&db, "->")), Err(Error::NotAVariable));
    s.assign(0, sym(&db, "th")).unwrap();
    assert_eq!(s.show_goal(1).unwrap(), "|- th");
    assert_eq!(s.assign(0, sym(&db, "ph")), Err(Error::AlreadyBound));
}

#[test]
fn rolling_back_one_checkpoint_at_a_time_reverses_every_kind_of_operation() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "t1");
    let steps = [
        Op::Apply {
            goal: 0,
            assertion: id(&db, "ax-mp"),
        },
        Op::Refine {
            meta: 0,
            syntax: id(&db, "wi"),
        },
        Op::Assign {
            meta: 2,
            var: sym(&db, "ph"),
        },
        Op::Assign {
            meta: 3,
            var: sym(&db, "ps"),
        },
        Op::Close {
            goal: 1,
            hyp: id(&db, "t1.2"),
        },
    ];
    let mut points = Vec::new();
    for op in steps {
        points.push((s.checkpoint(), s.ops().to_vec(), s.status(), s.sizes()));
        match op {
            Op::Apply { goal, assertion } => s.apply(goal, assertion),
            Op::Close { goal, hyp } => s.close(goal, hyp),
            Op::Assign { meta, var } => s.assign(meta, var),
            Op::Refine { meta, syntax } => s.refine(meta, syntax),
        }
        .unwrap();
    }
    assert_eq!(s.ops(), steps);
    assert_eq!(s.show_goal(1).unwrap(), "|- ( ph -> ps )");
    assert_eq!(points.len(), 5);
    for (back, ops, status, sizes) in points.into_iter().rev() {
        s.rollback(back);
        assert_eq!(s.ops(), ops);
        assert_eq!(s.status(), status);
        assert_eq!(s.sizes(), sizes);
    }
    assert_eq!(s.show_goal(0).unwrap(), "|- ps");
    assert_eq!(s.goal_count(), 1);
}

#[test]
fn export_refuses_an_unfinished_proof() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "t1");
    assert_eq!(
        s.export().unwrap_err(),
        Error::Unfinished {
            open: 1,
            metas: 0,
            violations: 0
        }
    );
    s.apply(0, id(&db, "ax-mp")).unwrap();
    s.close(1, id(&db, "t1.1")).unwrap();
    assert_eq!(
        s.export().unwrap_err(),
        Error::Unfinished {
            open: 1,
            metas: 0,
            violations: 0
        }
    );
    s.close(2, id(&db, "t1.2")).unwrap();
    assert!(s.export().is_ok());
}

#[test]
fn export_refuses_while_a_metavariable_remains() {
    let db = db();
    let g = grammar(&db);
    let cat = catalog(&db, &g);
    let mut s = session(&cat, "tnew");
    s.apply(0, id(&db, "axfree")).unwrap();
    s.apply(1, id(&db, "ax-gen")).unwrap();
    s.close(2, id(&db, "tnew.1")).unwrap();
    assert!(s.status().open.is_empty());
    assert_eq!(
        s.export().unwrap_err(),
        Error::Unfinished {
            open: 0,
            metas: 1,
            violations: 0
        }
    );
}
