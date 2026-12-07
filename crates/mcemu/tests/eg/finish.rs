use crate::library::{Tally, shipped, walk};

use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::profile::Profile;
use crate::rig::*;
use crate::state::State;
use crate::support::*;
use mcedit::oracle::proof_tree;
use mcedit::{Catalog, Finish, GoalState, Trial};
use mcemu::Snapshot;
use mcpack::mm::{self, Grammar};

const BUDGET: u16 = 128;
const CALL_LIMIT: usize = 100_000;

/// What a finish cost, call by call.
pub struct Run {
    pub calls: usize,
    pub tstates: u64,
    pub dearest: u32,
    pub last: Out,
    /// (T-states, visits counted against the budget, assigns made so far, V_FSTATE, V_STEP, V_NCOND) of each call.
    pub each: Vec<(u32, u16, u16, u8, u8, u8)>,
}

/// eg_finish started with `budget` and called again until it answers 0, every register it does not read seeded.
pub fn finish(eg: &mut Eg, budget: u16) -> Run {
    finish_with(eg, budget, |_, _| 0)
}

/// The same, with `before` run ahead of every call after the first, given the calls made so far: it
/// may change the machine and answers the A to call with.
pub fn finish_with(eg: &mut Eg, budget: u16, mut before: impl FnMut(&mut Eg, usize) -> u8) -> Run {
    let mut run = Run {
        calls: 0,
        tstates: 0,
        dearest: 0,
        last: Out::default(),
        each: Vec::new(),
    };
    loop {
        let first = if run.calls == 0 {
            1
        } else {
            before(eg, run.calls)
        };
        let mut regs = eg.regs(first, 0x5A5A);
        regs.bc = budget;
        regs.de = 0x5A5A;
        let out = eg.call("EG_FINISH", regs);
        run.calls += 1;
        run.tstates += u64::from(out.tstates);
        run.dearest = run.dearest.max(out.tstates);
        let (spent, assigns) = (eg.word(k("V_SPENT")), eg.word(k("V_FASSIGN")));
        run.each.push((
            out.tstates,
            spent,
            assigns,
            eg.var("V_FSTATE"),
            eg.var("V_STEP"),
            eg.var("V_NCOND"),
        ));
        match out.status() {
            MORE => assert!(run.calls < CALL_LIMIT, "a finish that does not end"),
            OK => {
                run.last = out;
                return run;
            }
            status => panic!("eg_finish answered {status}"),
        }
    }
}

/// eg_resolve of unknown `id`, through a two byte term written just above the heap's top.
pub fn resolve_unknown(eg: &mut Eg, id: u8) -> Vec<u8> {
    let top = eg.word(k("V_HEAP"));
    let kept = eg.rig.peek(eg.base + top, 2);
    eg.rig.poke(eg.base + top, &[0xFF, id]);
    eg.rig
        .poke(eg.base + k("V_HEAP") as u16, &(top + 2).to_le_bytes());
    let (status, bytes) = eg.resolve(usize::from(top), TERM_MAX);
    eg.rig.poke(eg.base + top, &kept);
    eg.rig
        .poke(eg.base + k("V_HEAP") as u16, &top.to_le_bytes());
    assert_eq!(status, OK, "eg_resolve of unknown {id}");
    bytes
}

/// (the theorem, the model's assigns, its back-ups, the T-states of the whole finish at a budget of
/// 128 as the header of eg/eg.z80 gives them): the three dearest finishes of ring.
const THEOREMS: [(&str, usize, usize, u64); 3] = [
    ("solin", 324, 15, 43_700_000),
    ("sbth", 281, 12, 38_700_000),
    ("grpinva", 50, 0, 11_200_000),
];

/// One ring theorem's own proof driven to its end on both sides with the model's finish off, the
/// model's finish run on a second trial opened from the saved log, and the engine's end state saved.
struct Ended<'a> {
    label: &'static str,
    eg: Eg,
    opened: Trial<'a>,
    model: Finish,
    heap: u16,
    unknowns: usize,
    snapshot: Snapshot,
}

fn ended<'a>(
    eg: Eg,
    db: &mm::Database,
    mirror: &Mirror<'a>,
    label: &'static str,
    (assigns, backups): (usize, usize),
) -> Ended<'a> {
    let theorem = db.find(label).unwrap();
    let root = proof_tree(db, theorem).unwrap();
    let mut both = Both::start_in(eg, mirror, label).unwrap();
    both.thorough = false;
    both.quiet = true;
    both.show(None);
    assert!(
        !both.trial.finished(),
        "{label}: a proof not yet begun is unfinished"
    );
    assert_eq!(
        both.eg.log_bytes(both.log_at)[11],
        0xFF,
        "{label}: unfinished, no goal"
    );
    walk(&mut both, db, root, &mut Tally::default());
    let session = both.trial.session();
    assert!(
        (0..session.goal_count() as u32).all(|g| session.goal(g).unwrap().state != GoalState::Open),
        "{label}: the proof's own steps close every goal"
    );
    both.show(None);
    let log = both.eg.log_bytes(both.log_at);
    assert!(!both.trial.finished(), "{label}: unknowns are left");
    assert_eq!(log[11], 0xFF, "{label}: unfinished, no goal");
    assert_eq!(log, both.trial.save(None), "{label}: the log's bytes");
    let saved = both.trial.save(both.screen);
    let (opened, _) = Trial::open(mirror.catalog.clone(), &saved).unwrap();
    let model = opened.finish();
    assert_eq!(
        (model.assigns, model.backups),
        (assigns, backups),
        "{label}: the model's search"
    );
    assert!(opened.finished(), "{label}: the model's finish is clean");
    let unknowns = opened.session().store().meta_count();
    let mut eg = both.eg;
    let (status, counted) = eg.counts();
    assert_eq!(status, OK);
    assert_eq!(
        usize::from(counted.bc as u8),
        unknowns,
        "{label}: the unknowns made"
    );
    let (status, before) = eg.unbound();
    assert_eq!(status, OK);
    assert!(
        before.bc >> 8 > 0,
        "{label}: unknowns are left for the finish"
    );
    assert_eq!(eg.var("V_FIN"), 0, "{label}: no verdict before the finish");
    let snapshot = eg.rig.m.snapshot();
    Ended {
        label,
        eg,
        opened,
        model,
        heap: counted.hl,
        unknowns,
        snapshot,
    }
}

impl Ended<'_> {
    /// Runs the engine's finish from the saved end state at `budget` and compares it with the model's.
    fn compare(&mut self, mirror: &Mirror, budget: u16) -> Run {
        let label = self.label;
        self.eg.rig.m.restore(&self.snapshot);
        let eg = &mut self.eg;
        let run = finish(eg, budget);
        assert_eq!(
            (run.last.bc >> 8, run.last.bc as u8),
            (0, 1),
            "{label} at {budget}: nothing left unbound, the recheck clean"
        );
        assert_eq!(eg.var("V_FIN"), 1, "{label} at {budget}: the verdict");
        assert_eq!(
            (
                usize::from(eg.word(k("V_FASSIGN"))),
                usize::from(eg.word(k("V_FBACK")))
            ),
            (self.model.assigns, self.model.backups),
            "{label} at {budget}: the engine's assigns and back-ups"
        );
        let (status, after) = eg.counts();
        assert_eq!(status, OK);
        assert_eq!(after.hl, self.heap, "{label} at {budget}: the heap count");
        assert_eq!(
            eg.unbound().1.bc >> 8,
            0,
            "{label} at {budget}: no unknown unbound"
        );
        let store = self.opened.session().store();
        for m in 0..self.unknowns {
            let mut want = Vec::new();
            mirror.resolved(store, store.meta_term(m as u32).unwrap(), &mut want);
            assert!(
                want.len() <= usize::from(TERM_MAX),
                "{label}: unknown {m} fits the room"
            );
            assert_eq!(
                resolve_unknown(eg, m as u8),
                want,
                "{label} at {budget}: unknown {m}"
            );
        }
        let st = State::read(eg);
        let goals = self.opened.session();
        for g in 0..goals.goal_count() {
            let mut want = Vec::new();
            mirror.resolved(store, goals.goal(g as u32).unwrap().term, &mut want);
            let (status, got) = eg.resolve(st.goal(g).term, TERM_MAX);
            assert_eq!((status, got), (OK, want), "{label} at {budget}: goal {g}");
        }
        run
    }
}

fn library() -> (mm::Database, Vec<u8>) {
    let (src, bytes) = shipped("ring");
    (mm::parse(src.into_bytes()).unwrap(), bytes)
}

/// The screen byte of the log with no goal on screen: FEh once prop's mp2 is proved to the end,
/// FFh before its first step, each compared whole with the model's save.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn a_finished_proof_logs_fe_for_no_goal_and_an_unfinished_one_ff() {
    let (src, bytes) = shipped("prop");
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let root = proof_tree(&db, db.find("mp2").unwrap()).unwrap();
    let mut both = Both::start(&bytes, WS_ABOVE, &mirror, "mp2").unwrap();
    both.thorough = false;
    both.show(None);
    assert!(!both.trial.finished());
    let log = both.eg.log_bytes(both.log_at);
    assert_eq!(log[11], 0xFF, "mp2 before its first step");
    assert_eq!(log, both.trial.save(None));
    walk(&mut both, &db, root, &mut Tally::default());
    both.show(None);
    assert!(both.trial.finished());
    let log = both.eg.log_bytes(both.log_at);
    assert_eq!(log[11], 0xFE, "mp2 proved to its end");
    assert_eq!(log, both.trial.save(None));
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_finish_of_the_dearest_ring_proofs_takes_the_models_assigns_and_back_ups_and_is_timed() {
    let (db, bytes) = library();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut machine = Eg::new(&bytes, WS_ABOVE);
    machine.watch = false;
    for (label, assigns, backups, figure) in THEOREMS {
        let mut end = ended(machine, &db, &mirror, label, (assigns, backups));
        let run = end.compare(&mirror, BUDGET);
        let one = end.compare(&mirror, 1);
        assert!(
            one.calls > run.calls,
            "{label}: a budget of 1 makes more calls"
        );
        end.eg.rig.m.restore(&end.snapshot);
        let eg = &mut end.eg;
        let mut dear = run.each.clone();
        dear.sort_by_key(|c| std::cmp::Reverse(c.0));
        println!(
            "{label}: the dearest calls (T-states, visits, assigns so far, state, step, conditions): {:?}",
            &dear[..3]
        );
        let mut all = Profile::new(label);
        for call in 0..run.calls {
            eg.profile = Some(Profile::new("eg_finish"));
            let mut regs = eg.regs(u8::from(call == 0), 0x5A5A);
            regs.bc = BUDGET;
            regs.de = 0x5A5A;
            eg.call("EG_FINISH", regs);
            let profiled = eg.profiled.pop().unwrap();
            all.total += profiled.total;
            for (name, row) in profiled.rows {
                let sum = all.rows.entry(name).or_default();
                sum.calls += row.calls;
                sum.exclusive += row.exclusive;
                sum.inclusive += row.inclusive;
            }
        }
        let inclusive = |name: &str| all.rows.get(name).map_or(0, |r| r.inclusive);
        let inside = inclusive("eg_dv") + inclusive("dv_next");
        assert_eq!(
            all.total, run.tstates,
            "{label}: the profiled run is the plain run"
        );
        println!("{}", all.table(12));
        println!(
            "{label}: {assigns} assigns, {backups} back-ups, {} calls at a budget of {BUDGET}: {} T-states in all, dearest call {}, search outside eg_dv {} T-states ({:.2} s checks, {:.2} s the rest); {} calls at a budget of 1",
            run.calls,
            run.tstates,
            run.dearest,
            run.tstates - inside,
            inside as f64 / 6.0e6,
            (run.tstates - inside) as f64 / 6.0e6,
            one.calls,
        );
        assert!(
            run.tstates.abs_diff(figure) <= figure / 50,
            "{label}: a whole finish takes {} T-states, the header says {figure}",
            run.tstates
        );
        machine = end.eg;
    }
}

/// The most any call of eg_finish writes below the stack pointer it is entered with, which the header states.
pub const FINISH_STACK: usize = 12;

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_finish_writes_the_stack_the_header_states() {
    let (db, bytes) = library();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut machine = Eg::new(&bytes, WS_ABOVE);
    machine.watch = false;
    let mut deepest = 0;
    for (label, assigns, backups, _) in THEOREMS {
        let mut end = ended(machine, &db, &mirror, label, (assigns, backups));
        end.eg.probe_stack();
        for budget in [BUDGET, 1] {
            end.compare(&mirror, budget);
        }
        let depth = end.eg.depths.as_ref().unwrap()["EG_FINISH"];
        println!("{label}: eg_finish wrote {depth} bytes below its stack pointer");
        deepest = deepest.max(depth);
        end.eg.depths = None;
        machine = end.eg;
    }
    for (path, depth) in crate::finish_edge::refusal_depths() {
        println!("{path}: eg_finish wrote {depth} bytes below its stack pointer");
        deepest = deepest.max(depth);
    }
    assert_eq!(deepest, FINISH_STACK);
}
