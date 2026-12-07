use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::state::State;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive;
use mcpack::mm::{Database, Grammar};
use mcui::Standing;
use std::rc::Rc;

const OPEN: u8 = 0;
const PARTIAL: u8 = 1;
const DONE: u8 = 2;

/// What a run of checks saw: rows by standing, rows deeper than 8, trees checked, calls made, and the most trail
/// bytes any call wrote.
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub struct Seen {
    pub rows: usize,
    pub by_standing: [usize; 3],
    pub deep: usize,
    pub trees: usize,
    pub calls: usize,
    pub trail: usize,
    pub max_goals: usize,
}

impl Seen {
    pub fn add(&mut self, other: &Seen) {
        self.rows += other.rows;
        for i in 0..3 {
            self.by_standing[i] += other.by_standing[i];
        }
        self.deep += other.deep;
        self.trees += other.trees;
        self.calls += other.calls;
        self.trail = self.trail.max(other.trail);
        self.max_goals = self.max_goals.max(other.max_goals);
    }
}

/// The scratch a row call may write: the trail area, and the base word of the fixed block.
fn scratch() -> [(usize, usize); 1] {
    [(k("EG_TRAIL"), k("EG_TRAIL_SIZE"))]
}

/// Where the walk's block starts in the trail area, and its size; the stack grows from the start of the area.
fn block() -> (usize, usize) {
    (k("RWV_AT") - k("EG_TRAIL"), k("RWV_SIZE"))
}

/// One call of `entry` with the scratch seeded to a marker, every other byte of the workspace and of the fixed block
/// compared before and after: nothing but the scratch may differ. Gives the status, the registers and the trail
/// bytes written.
pub fn call_guarded(
    eg: &mut Eg,
    ctx: &str,
    call: impl FnOnce(&mut Eg) -> (u8, Out),
) -> (u8, Out, usize) {
    for (at, len) in scratch() {
        eg.rig.poke(eg.base + at as u16, &vec![0xC3; len]);
    }
    eg.rig.poke(k("EG_FIXED") as u16, &[0x34, 0x12]);
    let fixed = |eg: &mut Eg| eg.rig.peek(k("EG_FIXED") as u16, k("EG_FIXED_SIZE"));
    let (before, fixed_before) = (eg.workspace(), fixed(eg));
    let (status, out) = call(eg);
    let (after, fixed_after) = (eg.workspace(), fixed(eg));
    let allowed = |i: usize| {
        scratch()
            .iter()
            .any(|&(at, len)| (at..at + len).contains(&i))
    };
    let stray: Vec<usize> = (0..before.len())
        .filter(|&i| before[i] != after[i] && !allowed(i))
        .collect();
    assert!(
        stray.is_empty(),
        "{ctx}: wrote outside the scratch at {stray:?}"
    );
    assert_eq!(
        &fixed_before[2..],
        &fixed_after[2..],
        "{ctx}: the fixed block past its base word"
    );
    assert_eq!(
        &fixed_after[..2],
        &eg.base.to_le_bytes(),
        "{ctx}: the base word"
    );
    let trail = (k("EG_TRAIL")..k("EG_TRAIL") + block().0)
        .filter(|&i| before[i] != after[i])
        .map(|i| i + 1 - k("EG_TRAIL"))
        .max()
        .unwrap_or(0);
    (status, out, trail)
}

/// Every row and every goal of the session on both sides of `b`, against the model's tree and the engine's own table:
/// the refusals at the count, at the count plus one and at FFh included.
pub fn check_tree(b: &mut Both, ctx: &str) -> Seen {
    let Both { eg, trial, .. } = b;
    let session = trial.session();
    let order = session.tree_order();
    let outline = mcui::outline(session);
    let count = session.goal_count();
    assert!((1..0xFF).contains(&count), "{ctx}: {count} goals");
    assert_eq!(order.len(), count, "{ctx}: every goal is a row");
    assert_eq!(
        outline.iter().map(|o| (o.0, o.1)).collect::<Vec<_>>(),
        order,
        "{ctx}: the outline is the tree's order"
    );
    let st = State::read(eg);
    assert_eq!(st.goals(), count, "{ctx}: the engine's goals");
    let mut seen = Seen {
        trees: 1,
        max_goals: count,
        ..Seen::default()
    };
    let mut rows_of = vec![usize::MAX; count];
    for (row, &(goal, depth, standing)) in outline.iter().enumerate() {
        rows_of[goal as usize] = row;
        let code = match standing {
            Standing::Open => OPEN,
            Standing::Partial => PARTIAL,
            Standing::Done => DONE,
        };
        seen.rows += 1;
        seen.by_standing[usize::from(code)] += 1;
        seen.deep += usize::from(depth > 8);
        let term = st.goal(goal as usize).term;
        let want = |b: usize| {
            (
                (depth as u16) << 8 | goal as u16,
                (b as u16) << 8 | u16::from(code),
                term as u16,
            )
        };
        let (status, out, trail) =
            call_guarded(eg, &format!("{ctx} row {row}"), |eg| eg.row(row as u8));
        assert_eq!(status, OK, "{ctx}: row {row}");
        assert_eq!(
            (out.de, out.bc, out.hl),
            want(count),
            "{ctx}: row {row} is goal {goal} at depth {depth}, standing {code}"
        );
        seen.trail = seen.trail.max(trail);
        let (status, out, trail) = call_guarded(eg, &format!("{ctx} goal {goal}"), |eg| {
            eg.row_of(goal as u8)
        });
        assert_eq!(status, OK, "{ctx}: goal {goal}");
        assert_eq!(
            (out.de, out.bc, out.hl),
            want(row),
            "{ctx}: goal {goal} is row {row}"
        );
        seen.trail = seen.trail.max(trail);
        seen.calls += 2;
    }
    assert!(
        rows_of.iter().all(|&r| r != usize::MAX),
        "{ctx}: a goal has no row"
    );
    for past in [count as u8, count as u8 + 1, 0xFF] {
        for (what, entry) in [("row", true), ("goal", false)] {
            let (status, out, _) = call_guarded(eg, &format!("{ctx} {what} {past}"), |eg| {
                if entry { eg.row(past) } else { eg.row_of(past) }
            });
            assert_eq!(status, NO_GOAL, "{ctx}: {what} {past} of {count}");
            assert_eq!(
                out.bc >> 8,
                count as u16,
                "{ctx}: B is the count after {what} {past}"
            );
            seen.calls += 1;
        }
    }
    seen
}

/// One theorem's own proof on both sides, the tree checked before the first step and after every one.
pub fn walk_proof(
    library: &[u8],
    mirror: &Mirror,
    catalog: &Rc<Catalog>,
    db: &Database,
    label: &str,
    base: u16,
) -> Seen {
    let driven = drive(catalog, db.find(label).unwrap()).unwrap();
    let eg = Eg::new(library, base);
    let mut both = Both::start_in(eg, mirror, label).unwrap();
    let mut seen = check_tree(&mut both, &format!("{label} start"));
    for (n, logged) in driven.trial.log().iter().enumerate() {
        both.taken(
            logged.step.goal,
            logged.step.act,
            &format!("{label} step {n}"),
        );
        seen.add(&check_tree(&mut both, &format!("{label} step {n}")));
    }
    seen
}

pub struct Fixture {
    pub db: Database,
    pub library: Vec<u8>,
}

pub fn fixture() -> Fixture {
    let db = parse(SRC);
    let library = pack_all(&db);
    Fixture { db, library }
}

#[test]
fn every_row_and_every_goal_of_the_fixture_proofs_are_the_models_at_every_step() {
    let f = fixture();
    let grammar = Grammar::new(&f.db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&f.db, &grammar, crc(&f.library));
    let mirror = Mirror::new(&f.db, catalog.clone(), &f.library);
    let mut runs = Vec::new();
    both_interrupt_states(|| {
        let mut all = Seen::default();
        for label in ["a1i", "t1", "bk"] {
            all.add(&walk_proof(
                &f.library, &mirror, &catalog, &f.db, label, WS_ABOVE,
            ));
        }
        runs.push(all);
    });
    println!("fixture proofs: {runs:?}");
    assert_eq!(runs.len(), 2, "with interrupts off and on");
    for all in runs {
        assert_eq!(all.by_standing.iter().sum::<usize>(), all.rows);
        assert_eq!(all, FIXTURE_SEEN);
    }
}

const FIXTURE_SEEN: Seen = Seen {
    rows: 30,
    by_standing: [12, 6, 12],
    deep: 0,
    trees: 12,
    calls: 132,
    trail: 3,
    max_goals: 3,
};

#[test]
fn with_no_session_both_entries_answer_no_session_and_write_only_their_scratch() {
    let f = fixture();
    let grammar = Grammar::new(&f.db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&f.db, &grammar, crc(&f.library));
    let mirror = Mirror::new(&f.db, catalog, &f.library);
    let mut eg = Eg::new(&f.library, WS_BELOW);
    eg.rig.poke(WS_BELOW, &vec![0x5A; k("EG_SIZE")]);
    let mut asked = 0;
    for round in 0..2 {
        if round == 1 {
            assert_eq!(
                eg.start(mirror.number("ax-1")),
                THEOREM,
                "an axiom has no proof"
            );
        }
        for goal in [0, 1, 0xFF] {
            let (status, ..) = call_guarded(&mut eg, "no session, eg_row", |eg| eg.row(goal));
            assert_eq!(status, NO_SESSION, "eg_row {goal}, round {round}");
            let (status, ..) = call_guarded(&mut eg, "no session, eg_row_of", |eg| eg.row_of(goal));
            assert_eq!(status, NO_SESSION, "eg_row_of {goal}, round {round}");
            asked += 2;
        }
    }
    assert_eq!(asked, 12);
}
