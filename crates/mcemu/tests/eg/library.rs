use crate::mirror::Mirror;
use crate::oracle::{Both, status_of};
use crate::rig::*;
use crate::state::State;
use mcedit::oracle::{ProofNode, proof_tree};
use mcedit::{Act, Catalog, GoalState};
use mcpack::mm::{self, Database, Grammar, Kind};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;

pub fn shipped(name: &str) -> (String, Vec<u8>) {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).expect("the source reads");
    let bytes = std::fs::read(format!("{dir}/{name}.mclib")).expect("the library reads");
    (src, bytes)
}

/// What a sweep did.
#[derive(Debug, Default)]
pub struct Tally {
    pub theorems: usize,
    pub skipped: usize,
    pub steps: usize,
    pub replays: usize,
    pub applies: usize,
    pub closes: usize,
    pub closed_by_the_step: usize,
    pub refused: BTreeMap<u8, usize>,
    /// The theorems whose proof the engine and the model both refuse, with the status and the
    /// number of steps taken before.
    pub refused_at: Vec<(String, u8, usize)>,
    pub stuck: Vec<String>,
    /// T-states of each accepted step with its theorem and its place, for a measuring run.
    pub apply_costs: Vec<(u32, String, usize)>,
    pub close_costs: Vec<(u32, String, usize)>,
    pub start_costs: Vec<(u32, String)>,
    /// The open and the whole replay of each theorem's log, with its steps.
    pub replay_costs: Vec<(u32, String, usize)>,
    /// The longest single call of any kind.
    pub longest: u32,
    /// The deepest stack by entry, on a measuring run.
    pub depths: BTreeMap<String, usize>,
}

/// One theorem's own proof on both sides, goals in the order the screen offers them, the whole
/// state compared after every step including the one a cap refuses.
fn walk(both: &mut Both, db: &Database, root: Rc<ProofNode>, tally: &mut Tally) {
    let label = both.label.clone();
    let mut todo: HashMap<u32, Rc<ProofNode>> = HashMap::from([(0, root)]);
    let mut after = None;
    let mut taken = 0;
    while let Some(goal) = both.trial.following(after) {
        let node = todo.remove(&goal).expect("every open goal has its node");
        let act = if db.stmt(node.label).kind == Kind::Essential {
            Act::Close(node.label)
        } else {
            Act::Apply(node.label)
        };
        let (status, error) = both.step(goal, act);
        let ctx = format!("{label} step {taken}");
        match error {
            None => {
                assert_eq!(status, OK, "{ctx}");
                both.compare(&ctx);
                tally.steps += 1;
                tally.longest = tally.longest.max(both.spent);
                let cost = (both.spent, label.clone(), taken);
                match act {
                    Act::Apply(_) => {
                        tally.applies += 1;
                        tally.apply_costs.push(cost);
                    }
                    Act::Close(_) => {
                        tally.closes += 1;
                        tally.close_costs.push(cost);
                    }
                }
                let session = both.trial.session();
                for (child, sub) in session.children(goal).zip(&node.children) {
                    match session.goal(child).map(|g| g.state) {
                        Some(GoalState::Open) => {
                            todo.insert(child, sub.clone());
                        }
                        _ => tally.closed_by_the_step += 1,
                    }
                }
                taken += 1;
                after = Some(goal);
            }
            Some(e) => {
                assert_eq!(status, status_of(&e), "{ctx}: {e:?}");
                assert_eq!(
                    both.eg.word(k("V_VISITS")) as usize,
                    both.trial.work(),
                    "{ctx}: the visits of a refused step"
                );
                both.compare(&ctx);
                *tally.refused.entry(status).or_default() += 1;
                if status == BARE {
                    tally.stuck.push(label);
                } else {
                    tally.refused_at.push((label, status, taken));
                }
                return;
            }
        }
    }
}

/// The log the direct run kept, opened and replayed in slices of 1 and 3 steps and whole,
/// leaves the session bytes the direct run has.
fn replays_equal(both: &mut Both, tally: &mut Tally) {
    let want = State::read(&mut both.eg).session();
    let log = both.eg.log_bytes(LOG_AT);
    for budget in [1u16, 3, 0] {
        let out = both.eg.open(LOG_AT, &log);
        assert_eq!(out.status(), OK, "{} open", both.label);
        let mut slices = 0;
        loop {
            slices += 1;
            match both.eg.replay(LOG_AT, budget).status() {
                MORE => assert!(slices <= log.len(), "{}: no end", both.label),
                OK => break,
                s => panic!("{} replay status {s}", both.label),
            }
        }
        let got = State::read(&mut both.eg).session();
        assert!(got == want, "{} replayed at budget {budget}", both.label);
        assert_eq!(both.eg.log_bytes(LOG_AT), log);
        tally.replays += 1;
    }
}

/// What opening the theorem's log and replaying it whole costs, and the longest slice of one step.
fn replay_cost(both: &mut Both, tally: &mut Tally) {
    let log = both.eg.log_bytes(LOG_AT);
    let steps = (log.len() - 16) / 3;
    let opened = both.eg.open(LOG_AT, &log);
    assert_eq!(opened.status(), OK, "{} open", both.label);
    let done = both.eg.replay(LOG_AT, 0);
    assert_eq!(done.status(), OK, "{} replay", both.label);
    tally.longest = tally.longest.max(opened.tstates).max(done.tstates);
    tally
        .replay_costs
        .push((opened.tstates + done.tstates, both.label.clone(), steps));
}

/// The theorems `range` indexes of a shipped library, each driven through `walk`.
pub fn sweep(name: &str, base: u16, range: Range<usize>, every: usize, quiet: bool) -> Tally {
    let (src, bytes) = shipped(name);
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let mut tally = Tally::default();
    let mut eg = Eg::new(&bytes, base);
    if quiet {
        eg.probe_stack();
    }
    let mut machine = Some(eg);
    for (i, theorem) in db.theorems().enumerate() {
        if !range.contains(&i) || i % every != 0 {
            continue;
        }
        let label = db.stmt(theorem).label.clone();
        let Ok(root) = proof_tree(&db, theorem) else {
            tally.skipped += 1;
            continue;
        };
        let mut both = Both::start_in(machine.take().unwrap(), &mirror, &label)
            .unwrap_or_else(|| panic!("{label} does not start"));
        both.thorough = false;
        both.quiet = quiet;
        tally.theorems += 1;
        tally.start_costs.push((both.start_spent, label.clone()));
        walk(&mut both, &db, root, &mut tally);
        if quiet {
            replay_cost(&mut both, &mut tally);
        } else {
            replays_equal(&mut both, &mut tally);
        }
        machine = Some(both.eg);
    }
    tally.depths = machine.and_then(|m| m.depths).unwrap_or_default();
    tally
}

/// Every `every`th theorem of each shipped library.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn a_sample_of_every_shipped_library_leaves_the_z80_equal_to_the_model() {
    for (name, every, base) in [
        ("prop", 7, WS_BELOW),
        ("pred", 23, WS_ACROSS),
        ("ring", 61, WS_ABOVE),
    ] {
        let t = sweep(name, base, 0..usize::MAX, every, false);
        println!("{name}: {t:?}");
        assert!(t.theorems > 0 && t.applies > 0 && t.closes > 0);
    }
}

fn show(name: &str, t: &Tally) {
    println!(
        "{name}: theorems {} skipped {} steps {} (applies {}, closes {}, closed by a step {}) replays {} refused {:?} stuck {:?}",
        t.theorems,
        t.skipped,
        t.steps,
        t.applies,
        t.closes,
        t.closed_by_the_step,
        t.replays,
        t.refused,
        t.stuck
    );
    println!("{name}: refused at {:?}", t.refused_at);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_theorem_of_prop() {
    show("prop", &sweep("prop", WS_BELOW, 0..usize::MAX, 1, false));
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_theorem_of_pred() {
    show("pred", &sweep("pred", WS_ACROSS, 0..usize::MAX, 1, false));
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_theorem_of_ring() {
    show("ring", &sweep("ring", WS_ABOVE, 0..usize::MAX, 1, false));
}
