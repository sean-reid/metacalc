//! One finish on the Z80 against the model's: a session at the end of its proof, the engine's
//! finish run to its end from that state, and everything it must leave equal to a Trial opened
//! from the saved log with the finish on.

use crate::finish::{Run, finish, resolve_unknown};
use crate::finish_fx::finish_end;
use crate::finish_probe::stepped_condition_visits;
use crate::mirror::Mirror;
use crate::model_state::same_session_but_held;
use crate::oracle::Both;
use crate::rig::*;
use crate::state::State;
use crate::support::Out;
use mcedit::{Catalog, Finish, GoalState, Trial};
use mcemu::Snapshot;
use std::ops::Range;
use std::rc::Rc;

/// The workspace's tables in order, each by its label and the label of its size. They tile
/// the workspace.
const TABLES: [&str; 15] = [
    "EG_VARS",
    "EG_GOALS",
    "EG_UNK",
    "EG_HEAP",
    "EG_COND",
    "EG_DONE",
    "EG_ARITY",
    "EG_HYPS",
    "EG_PAIRS",
    "EG_TRAIL",
    "EG_FRAMES",
    "EG_RANK",
    "EG_VSET",
    "EG_LENS",
    "EG_SNAP",
];

/// The tables the finish leaves as they were, byte for byte.
const KEPT: [&str; 7] = [
    "EG_GOALS", "EG_HEAP", "EG_COND", "EG_ARITY", "EG_HYPS", "EG_PAIRS", "EG_SNAP",
];

/// The variables the finish and the checks it makes write, with their widths. Any other byte of
/// EG_VARS is what it was.
pub const SCRATCH: [(&str, usize); 27] = [
    ("V_VISITS", 2),
    ("V_FRAMES", 1),
    ("V_TRAIL", 1),
    ("V_FOUND", 1),
    ("V_FSTATE", 1),
    ("V_FSP", 2),
    ("V_FUNK", 1),
    ("V_FNEXT", 1),
    ("V_FDUM", 1),
    ("V_SPENT", 2),
    ("V_FASSIGN", 2),
    ("V_FNV", 1),
    ("V_FBACK", 2),
    ("V_BUDGET", 2),
    ("V_STEP", 1),
    ("V_PAIRCNT", 1),
    ("V_WMODE", 1),
    ("V_LEAF", 2),
    ("V_LAST", 2),
    ("V_FACT", 1),
    ("V_FIN", 1),
    ("V_SETP", 2),
    ("V_TMP", 3),
    ("V_RETURN", 2),
    ("V_SAVEF", 1),
    ("V_SAVEFSP", 2),
    ("V_OCCID", 1),
];

/// The leaves the finish binds an unknown to: the variable index of each, EG_LENS from 0.
pub const LEAVES: usize = 127;

pub fn tables() -> Vec<(&'static str, Range<usize>)> {
    let all: Vec<_> = TABLES
        .iter()
        .map(|&name| (name, k(name)..k(name) + k(&format!("{name}_SIZE"))))
        .collect();
    assert_eq!(all[0].1.start, 0);
    for pair in all.windows(2) {
        assert_eq!(
            pair[0].1.end, pair[1].1.start,
            "{} meets {}",
            pair[0].0, pair[1].0
        );
    }
    assert_eq!(all.last().unwrap().1.end, k("EG_SIZE"));
    all
}

/// The bytes of EG_VARS the finish may change.
fn scratch_bytes() -> Vec<usize> {
    SCRATCH
        .iter()
        .flat_map(|&(name, width)| k(name)..k(name) + width)
        .collect()
}

/// What one finish cost, by call.
pub struct Done {
    pub run: Run,
    pub assigns: usize,
    pub backups: usize,
    pub left: usize,
    pub verdict: u8,
    /// The workspace at the end.
    pub after: Vec<u8>,
}

/// A session at the end of its proof on both sides.
pub struct Case<'a> {
    pub label: String,
    pub eg: Eg,
    pub opened: Trial<'a>,
    pub model: Finish,
    pub unbound: usize,
    pub unknowns: usize,
    snapshot: Snapshot,
}

/// The theorem's proof driven to its end on both sides with the model's finish off, and the model's
/// finish run on a second trial opened from the saved log. Err hands the machine back when the
/// proof is refused before its end or leaves a goal open.
pub fn ended<'a>(both: Both<'a, '_>) -> Result<Case<'a>, Box<Eg>> {
    let session = both.trial.session();
    let open = (0..session.goal_count() as u32)
        .filter(|&g| session.goal(g).unwrap().state == GoalState::Open)
        .count();
    if open > 0 {
        return Err(Box::new(both.eg));
    }
    let saved = both.trial.save(both.screen);
    Ok(Case::new(both.eg, both.label, &both.mirror.catalog, &saved))
}

impl<'a> Case<'a> {
    /// A machine at the end of a proof and the log of its steps, which the model opens with its
    /// finish on.
    pub fn new(mut eg: Eg, label: String, catalog: &Rc<Catalog<'a>>, saved: &[u8]) -> Case<'a> {
        let (opened, _) = Trial::open(catalog.clone(), saved).unwrap();
        let unknowns = opened.session().store().meta_count();
        let (status, counted) = eg.counts();
        assert_eq!(status, OK);
        assert_eq!(
            usize::from(counted.bc as u8),
            unknowns,
            "{label}: the unknowns made"
        );
        let unbound = usize::from(eg.unbound().1.bc >> 8);
        assert_eq!(eg.var("V_FIN"), 0, "{label}: no verdict before the finish");
        let snapshot = eg.rig.m.snapshot();
        Case {
            label,
            model: opened.finish(),
            eg,
            opened,
            unbound,
            unknowns,
            snapshot,
        }
    }
}

impl Case<'_> {
    /// Runs the engine's finish from the end state at `budget` and compares everything with the
    /// model's.
    pub fn run(&mut self, mirror: &Mirror, budget: u16) -> Done {
        self.run_with(mirror, budget, finish)
    }

    /// The same with the finish driven by `drive`, which must end it with the answer OK.
    pub fn run_with(
        &mut self,
        mirror: &Mirror,
        budget: u16,
        drive: impl FnOnce(&mut Eg, u16) -> Run,
    ) -> Done {
        let label = format!("{} at {budget}", self.label);
        self.eg.rig.m.restore(&self.snapshot);
        let eg = &mut self.eg;
        let before = eg.workspace();
        let heap = eg.counts().1.hl;
        let run = drive(eg, budget);
        let after = eg.workspace();
        let (_, cut) = run.each.split_last().expect("a call was made");
        for (n, call) in cut.iter().enumerate() {
            assert!(
                call.1 >= budget.max(1),
                "{label}: call {n} answered EG_MORE having counted {} of {budget}",
                call.1
            );
        }

        let left = self.opened.session().store().unbound().count();
        let verdict = u8::from(self.opened.finished());
        assert_eq!(
            (usize::from(run.last.bc >> 8), run.last.bc as u8),
            (left, verdict),
            "{label}: the unknowns left and the verdict"
        );
        assert_eq!(eg.var("V_FIN"), verdict, "{label}: V_FIN");
        assert_eq!(
            (
                usize::from(eg.word(k("V_FASSIGN"))),
                usize::from(eg.word(k("V_FBACK")))
            ),
            (self.model.assigns, self.model.backups),
            "{label}: the assigns and back-ups"
        );
        assert_eq!(eg.counts().1.hl, heap, "{label}: the heap count");
        assert_eq!(
            usize::from(heap),
            self.opened.counts().heap,
            "{label}: the model's heap"
        );
        let st = State::read(eg);
        same_session_but_held(&st, &self.opened, mirror, &label);
        let store = self.opened.session().store();
        for m in 0..self.unknowns {
            let mut want = Vec::new();
            mirror.resolved(store, store.meta_term(m as u32).unwrap(), &mut want);
            assert_eq!(resolve_unknown(eg, m as u8), want, "{label}: unknown {m}");
        }
        assert_eq!(
            eg.rig.peek(k("EG_FIXED") as u16, 2),
            eg.base.to_le_bytes(),
            "{label}: the base word"
        );
        let shape = Shape {
            unbound: self.unbound,
            left,
            leaves: self.unbound > 0,
            rechecked: left == 0,
        };
        kept(&label, &before, &after, shape);
        Done {
            run,
            assigns: self.model.assigns,
            backups: self.model.backups,
            left,
            verdict,
            after,
        }
    }

    /// The machine as the proof ended, the engine's code included.
    pub fn restore(&mut self) {
        self.eg.rig.m.restore(&self.snapshot);
    }

    /// The finish from the end state, after `prepare` has set the machine up, which must answer
    /// `status` and leave the session as it was: the workspace is `kept`, nothing is bound and
    /// EG_DONE is what it was. `leaves` is whether the setup reached the leaf table.
    pub fn refused(
        &mut self,
        budget: u16,
        status: u8,
        leaves: bool,
        prepare: impl FnOnce(&mut Eg),
    ) -> Out {
        self.restore();
        prepare(&mut self.eg);
        let before = self.eg.workspace();
        let (out, _) = finish_end(&mut self.eg, budget);
        let after = self.eg.workspace();
        assert_eq!(out.status(), status, "{}: the refusal", self.label);
        let shape = Shape {
            unbound: self.unbound,
            left: self.unbound,
            leaves,
            rechecked: false,
        };
        kept(&self.label, &before, &after, shape);
        out
    }

    /// The most visits one condition made, from a finish at `budget` run an instruction at a time
    /// from the end state, which must leave the workspace `after`.
    pub fn stepped(&mut self, budget: u16, after: &[u8]) -> u16 {
        self.eg.rig.m.restore(&self.snapshot);
        let most = stepped_condition_visits(&mut self.eg, budget);
        assert!(
            self.eg.workspace() == after,
            "{}: the stepped finish left another workspace",
            self.label
        );
        most
    }
}

/// What a finish did, for `kept`: `unbound` unknowns were unbound at the start and `left` are
/// after it, `leaves` is whether the setup got as far as writing the leaves and `rechecked`
/// whether the recheck emptied EG_DONE.
#[derive(Clone, Copy)]
pub struct Shape {
    pub unbound: usize,
    pub left: usize,
    pub leaves: bool,
    pub rechecked: bool,
}

/// The bytes the finish may change and the ones it may not, between the workspace `before` a
/// finish and `after` it.
pub fn kept(label: &str, before: &[u8], after: &[u8], shape: Shape) {
    let Shape {
        unbound,
        left,
        leaves,
        rechecked,
    } = shape;
    let tables = tables();
    let range = |name: &str| tables.iter().find(|t| t.0 == name).unwrap().1.clone();
    for name in KEPT {
        let r = range(name);
        assert!(before[r.clone()] == after[r], "{label}: {name} changed");
    }
    let allowed = scratch_bytes();
    let vars = range("EG_VARS");
    let changed: Vec<usize> = vars.clone().filter(|&i| before[i] != after[i]).collect();
    let stray: Vec<&usize> = changed.iter().filter(|i| !allowed.contains(i)).collect();
    assert!(
        stray.is_empty(),
        "{label}: variable bytes {stray:?} changed and are not the finish's"
    );
    for name in ["V_FSTATE", "V_FACT"] {
        assert_eq!(after[k(name)], 0, "{label}: {name} at the end");
    }
    let unk = range("EG_UNK");
    let nunk = usize::from(before[k("V_NUNK")]);
    let (mut bound, mut unbound_before) = (0, 0);
    for id in 0..255 {
        let at = unk.start + 3 * id;
        assert_eq!(
            before[at + 2],
            after[at + 2],
            "{label}: unknown {id}'s variable"
        );
        let (was, now) = (
            u16::from_le_bytes([before[at], before[at + 1]]),
            u16::from_le_bytes([after[at], after[at + 1]]),
        );
        if id >= nunk || was != 0 {
            assert_eq!(
                was, now,
                "{label}: unknown {id} was not the finish's to change"
            );
            continue;
        }
        unbound_before += 1;
        let leaf = usize::from(now).checked_sub(k("EG_LENS"));
        match leaf {
            _ if now == 0 => {}
            Some(var) if var < LEAVES => {
                bound += 1;
                assert_eq!(
                    after[k("EG_LENS") + var],
                    0x80 + var as u8,
                    "{label}: the leaf of {var}"
                );
            }
            _ => panic!("{label}: unknown {id} bound to {now}, not a leaf"),
        }
    }
    assert_eq!(
        unbound_before, unbound,
        "{label}: unknowns unbound at the start"
    );
    assert_eq!(
        bound,
        unbound_before - left,
        "{label}: unknowns the finish bound"
    );
    let lens = range("EG_LENS");
    let tail = lens.start + LEAVES..lens.end;
    assert!(
        before[tail.clone()] == after[tail],
        "{label}: EG_LENS past the leaves"
    );
    if leaves {
        for var in 0..LEAVES {
            assert_eq!(
                after[lens.start + var],
                0x80 + var as u8,
                "{label}: leaf {var}"
            );
        }
    } else {
        assert!(
            before[lens.clone()] == after[lens],
            "{label}: EG_LENS before the setup writes it"
        );
    }
    let done = range("EG_DONE");
    if rechecked {
        assert!(
            after[done].iter().all(|&b| b == 0),
            "{label}: EG_DONE after the recheck"
        );
    } else {
        assert!(
            before[done.clone()] == after[done],
            "{label}: EG_DONE as it was"
        );
    }
}
