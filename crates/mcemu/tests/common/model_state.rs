//! The engine's workspace against the model's session: what a run on the Z80 must have
//! reproduced, compared field by field from the bytes. The calls into the engine that the eg target
//! also makes at each step stay with its oracle.

use crate::mirror::Mirror;
use crate::rig::k;
use crate::state::State;
use mcedit::{GoalState, Trial};

/// Every table of `st` against `trial`'s session, with `mirror`'s encoding, naming `ctx` in a
/// failure.
pub fn same_session(st: &State, trial: &Trial, mirror: &Mirror, ctx: &str) {
    same_tables(st, trial, mirror, ctx, true);
}

/// `same_session` without the bits of the conditions found held.
#[allow(dead_code)]
pub fn same_session_but_held(st: &State, trial: &Trial, mirror: &Mirror, ctx: &str) {
    same_tables(st, trial, mirror, ctx, false);
}

fn same_tables(st: &State, trial: &Trial, mirror: &Mirror, ctx: &str, held_too: bool) {
    let session = trial.session();
    let store = session.store();
    let counts = trial.counts();
    assert_eq!(st.goals(), session.goal_count(), "{ctx}: goals");
    assert_eq!(st.unknowns(), store.meta_count(), "{ctx}: unknowns");
    assert_eq!(st.heap_used(), counts.heap, "{ctx}: heap bytes");
    assert_eq!(st.conds(), session.sizes().conditions, "{ctx}: conditions");
    assert_eq!(st.conds(), counts.conditions, "{ctx}: counted conditions");
    for (i, (a, b)) in session.condition_terms().into_iter().enumerate() {
        let (ia, ib) = st.condition(i);
        for (model, id) in [(a, ia), (b, ib)] {
            let mut want = Vec::new();
            mirror.resolved(store, model, &mut want);
            let mut got = Vec::new();
            match st.unknown(usize::from(id)).0 {
                0 => got.extend([0xFF, id]),
                bound => {
                    st.resolve(bound, &mut got);
                }
            }
            assert_eq!(got, want, "{ctx}: condition {i}");
        }
    }
    let done = session.conditions_done();
    assert_eq!(done.len(), st.conds(), "{ctx}: conditions held");
    if held_too {
        for (i, held) in done.iter().enumerate() {
            assert_eq!(st.condition_done(i), *held, "{ctx}: condition {i} held");
        }
        for i in st.conds()..8 * k("EG_DONE_SIZE") {
            assert!(!st.condition_done(i), "{ctx}: condition {i} marked held");
        }
    }
    let mut open = 0;
    for g in 0..session.goal_count() {
        let goal = session.goal(g as u32).unwrap();
        let e = st.goal(g);
        let mut want = Vec::new();
        mirror.resolved(store, goal.term, &mut want);
        let mut got = Vec::new();
        st.resolve(e.term, &mut got);
        assert_eq!(got, want, "{ctx}: goal {g}'s term");
        match goal.state {
            GoalState::Open => {
                open += 1;
                assert_eq!(e.state, 0, "{ctx}: goal {g} open");
            }
            GoalState::Applied {
                assertion,
                metas,
                first,
            } => {
                assert_eq!(e.state, 1, "{ctx}: goal {g} applied");
                assert_eq!(
                    usize::from(e.number),
                    mirror.catalog.number(assertion).unwrap(),
                    "{ctx}: goal {g}'s assertion"
                );
                assert_eq!(
                    u32::from(e.first_unknown),
                    metas,
                    "{ctx}: goal {g} first unknown"
                );
                assert_eq!(
                    u32::from(e.first_child),
                    first,
                    "{ctx}: goal {g} first child"
                );
                assert_eq!(
                    e.children,
                    session.children(g as u32).len(),
                    "{ctx}: children"
                );
            }
            GoalState::Closed { hyp } => {
                assert_eq!(e.state, 2, "{ctx}: goal {g} closed");
                let at = session
                    .hypotheses()
                    .iter()
                    .position(|&(s, _)| s == hyp)
                    .unwrap();
                assert_eq!(usize::from(e.number), at, "{ctx}: goal {g}'s hypothesis");
            }
        }
    }
    assert_eq!(st.byte("V_NOPEN"), open, "{ctx}: open goals");

    for m in 0..store.meta_count() {
        let (bound, var) = st.unknown(m);
        assert_eq!(
            bound != 0,
            !store.is_unbound(m as u32),
            "{ctx}: unknown {m} bound"
        );
        let node = store.meta_term(m as u32).unwrap();
        let mut want = Vec::new();
        mirror.resolved(store, node, &mut want);
        let mut got = Vec::new();
        if bound == 0 {
            got.extend([0xFF, m as u8]);
        } else {
            st.resolve(bound, &mut got);
        }
        assert_eq!(want, got, "{ctx}: unknown {m}");
        assert_eq!(
            Some(mirror.typecode(var)),
            store.meta_typecode(m as u32),
            "{ctx}: unknown {m}'s typecode"
        );
    }
}
