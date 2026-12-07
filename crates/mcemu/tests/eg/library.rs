use crate::finish_case::ended;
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
    /// Profiles of the steps named in `PROFILE_AT`.
    pub profiles: Vec<crate::profile::Profile>,
    /// The finishes run at the end of a proof, those that bound an unknown, and their assigns.
    pub finishes: usize,
    pub binders: usize,
    pub assigns: usize,
}

thread_local! {
    /// The theorem and step a sweep profiles, set by the profiling test.
    pub static PROFILE_AT: std::cell::RefCell<Vec<(String, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// One theorem's own proof on both sides, goals in the order the screen offers them, the whole
/// state compared after every step including the one a cap refuses.
pub fn walk(both: &mut Both, db: &Database, root: Rc<ProofNode>, tally: &mut Tally) {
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
        let ctx = format!("{label} step {taken}");
        if PROFILE_AT.with(|at| at.borrow().contains(&(label.clone(), taken))) {
            both.eg.profile = Some(crate::profile::Profile::new(&ctx));
        }
        let (status, error) = both.step(goal, act);
        tally.profiles.append(&mut both.eg.profiled);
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

/// What opening the theorem's log and replaying it in slices of one step costs, and the longest
/// slice.
fn replay_cost(both: &mut Both, tally: &mut Tally) {
    let log = both.eg.log_bytes(LOG_AT);
    let steps = (log.len() - 16) / 3;
    let opened = both.eg.open(LOG_AT, &log);
    assert_eq!(opened.status(), OK, "{} open", both.label);
    let (mut total, mut slices) = (opened.tstates, 0);
    tally.longest = tally.longest.max(opened.tstates);
    loop {
        let out = both.eg.replay(LOG_AT, 1);
        total += out.tstates;
        slices += 1;
        tally.longest = tally.longest.max(out.tstates);
        match out.status() {
            MORE => assert!(slices <= steps, "{}: no end", both.label),
            OK => break,
            s => panic!("{} replay status {s}", both.label),
        }
    }
    assert_eq!(slices, steps.max(1), "{}", both.label);
    tally.replay_costs.push((total, both.label.clone(), steps));
}

/// The theorems `range` indexes of a shipped library, each driven through `walk`.
pub fn sweep(name: &str, base: u16, range: Range<usize>, every: usize, quiet: bool) -> Tally {
    sweep_with(name, base, range, every, quiet, false)
}

/// The same, and with `finish` the engine's finish run at the end of each proof that reaches its
/// end, at a budget of 128, against the model's.
pub fn sweep_with(
    name: &str,
    base: u16,
    range: Range<usize>,
    every: usize,
    quiet: bool,
    finish: bool,
) -> Tally {
    let (src, bytes) = shipped(name);
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let mut tally = Tally::default();
    let mut eg = Eg::new(&bytes, base);
    eg.watch = every > 1 || quiet;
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
        machine = Some(if finish {
            finishing(both, &mirror, &mut tally)
        } else {
            both.eg
        });
    }
    tally.depths = machine.and_then(|m| m.depths).unwrap_or_default();
    tally
}

/// The finish of the proof just walked, when it reaches no open goal, compared with the model's.
fn finishing(both: Both, mirror: &Mirror, tally: &mut Tally) -> Eg {
    match ended(both) {
        Err(eg) => *eg,
        Ok(mut case) => {
            let done = case.run(mirror, 128);
            tally.finishes += 1;
            tally.binders += usize::from(done.assigns > 0);
            tally.assigns += done.assigns;
            case.eg
        }
    }
}

/// Every `every`th theorem of each shipped library.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn a_sample_of_every_shipped_library_leaves_the_z80_equal_to_the_model() {
    let mut seen = Vec::new();
    let mut finished = Vec::new();
    for (name, every, base) in [
        ("prop", 7, WS_BELOW),
        ("pred", 23, WS_ACROSS),
        ("ring", 61, WS_ABOVE),
    ] {
        let t = sweep_with(name, base, 0..usize::MAX, every, false, true);
        println!("{name}: {t:?}");
        seen.push((t.theorems, t.applies, t.closes));
        finished.push((t.finishes, t.binders, t.assigns));
    }
    assert_eq!(seen, [(108, 248, 80), (49, 143, 39), (51, 357, 61)]);
    assert_eq!(
        finished,
        [(108, 0, 0), (49, 2, 6), (50, 5, 334)],
        "the finishes at the end of the sampled proofs: finished, binding, assigns"
    );
}

/// What a sweep of every theorem must have done, from the model's own counts: 2,474, 4,125 and
/// 19,602 steps are what mcedit's trial_work_libraries pins.
struct Expect {
    theorems: usize,
    steps: usize,
    applies: usize,
    closes: usize,
    closed_by_a_step: usize,
    refused: &'static [(u8, usize)],
    refused_at: &'static [(&'static str, u8, usize)],
    stuck: &'static [&'static str],
}

fn check(name: &str, base: u16, e: Expect) {
    let t = sweep(name, base, 0..usize::MAX, 1, false);
    println!(
        "{name}: theorems {} steps {} (applies {}, closes {}, closed by a step {}) replays {} refused {:?} at {:?} stuck {:?}",
        t.theorems,
        t.steps,
        t.applies,
        t.closes,
        t.closed_by_the_step,
        t.replays,
        t.refused,
        t.refused_at,
        t.stuck
    );
    assert_eq!(t.skipped, 0, "{name}: every theorem has a proof");
    assert_eq!(t.theorems, e.theorems, "{name}: theorems");
    assert_eq!(
        (t.steps, t.applies, t.closes),
        (e.steps, e.applies, e.closes),
        "{name}: steps"
    );
    assert_eq!(t.steps, t.applies + t.closes);
    assert_eq!(
        t.closed_by_the_step, e.closed_by_a_step,
        "{name}: goals closed by a step"
    );
    assert_eq!(
        t.replays,
        3 * e.theorems,
        "{name}: replays at budgets 1, 3 and whole"
    );
    let refused: Vec<(u8, usize)> = t.refused.iter().map(|(&k, &v)| (k, v)).collect();
    assert_eq!(refused, e.refused, "{name}: refused steps by status");
    let at: Vec<(&str, u8, usize)> = t
        .refused_at
        .iter()
        .map(|(l, s, n)| (l.as_str(), *s, *n))
        .collect();
    assert_eq!(at, e.refused_at, "{name}: refused theorems");
    assert_eq!(t.stuck, e.stuck, "{name}: stuck theorems");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_theorem_of_prop() {
    check(
        "prop",
        WS_BELOW,
        Expect {
            theorems: 756,
            steps: 2474,
            applies: 1833,
            closes: 641,
            closed_by_a_step: 311,
            refused: &[],
            refused_at: &[],
            stuck: &[],
        },
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_theorem_of_pred() {
    check(
        "pred",
        WS_ACROSS,
        Expect {
            theorems: 1127,
            steps: 4125,
            applies: 3330,
            closes: 795,
            closed_by_a_step: 456,
            refused: &[],
            refused_at: &[],
            stuck: &[],
        },
    );
}

/// The 12 theorems the caps refuse, by name with the status the engine and the model give and
/// the steps taken before, and the two that end on a bare unknown.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_theorem_of_ring() {
    check(
        "ring",
        WS_ABOVE,
        Expect {
            theorems: 3051,
            steps: 19602,
            applies: 17502,
            closes: 2100,
            closed_by_a_step: 1060,
            refused: &[(BARE, 2), (CAP_GOALS, 2), (CAP_HEAP, 10)],
            refused_at: &[
                ("oprabidw", CAP_HEAP, 77),
                ("tfrlem1", CAP_HEAP, 69),
                ("tfrlem11", CAP_HEAP, 71),
                ("tz7.44-2", CAP_HEAP, 77),
                ("00id", CAP_HEAP, 73),
                ("mul02lem1", CAP_HEAP, 71),
                ("addrid", CAP_GOALS, 84),
                ("cnegex", CAP_HEAP, 77),
                ("grprcan", CAP_HEAP, 49),
                ("rnglz", CAP_GOALS, 87),
                ("rglcom4d", CAP_HEAP, 57),
                ("ringcom", CAP_HEAP, 63),
            ],
            stuck: &["opabbii", "relopabi"],
        },
    );
}

/// The engine does not look for a disjoint pair on a syntax axiom: none of the libraries has one.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn no_syntax_axiom_of_the_three_libraries_has_a_disjoint_pair() {
    for (name, count) in [("prop", 12), ("pred", 18), ("ring", 123)] {
        let (src, _) = shipped(name);
        let db = mm::parse(src.into_bytes()).unwrap();
        let provable = db.syms.iter().position(|s| s.name == "|-").unwrap() as u32;
        let syntax: Vec<_> = (0..db.stmts.len() as u32)
            .filter(|&i| db.stmt(i).kind == Kind::Axiom && db.stmt(i).expr[0] != provable)
            .collect();
        assert_eq!(syntax.len(), count, "{name}: syntax axioms");
        let pairs: usize = syntax.iter().map(|&i| db.stmt(i).frame.dv.len()).sum();
        assert_eq!(pairs, 0, "{name}");
    }
}

/// Every syntax axiom of each shipped library applied to goal 0 of the library's first theorem:
/// the engine refuses it as the model does, and the session is as it was after each.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_syntax_axiom_of_the_three_libraries_is_refused_as_the_model_refuses_it() {
    for (name, count, base) in [
        ("prop", 12, WS_BELOW),
        ("pred", 18, WS_ACROSS),
        ("ring", 123, WS_ABOVE),
    ] {
        let (src, bytes) = shipped(name);
        let db = mm::parse(src.into_bytes()).unwrap();
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&db, &grammar, crc(&bytes));
        let mirror = Mirror::new(&db, catalog, &bytes);
        let provable = db.syms.iter().position(|s| s.name == "|-").unwrap() as u32;
        let syntax: Vec<_> = (0..db.stmts.len() as u32)
            .filter(|&i| db.stmt(i).kind == Kind::Axiom && db.stmt(i).expr[0] != provable)
            .collect();
        assert_eq!(syntax.len(), count, "{name}: syntax axioms");
        let first = db.stmt(db.theorems().next().unwrap()).label.clone();
        let mut both = Both::start(&bytes, base, &mirror, &first).unwrap();
        both.thorough = false;
        let mut refused = 0;
        for &s in &syntax {
            let label = db.stmt(s).label.clone();
            both.refused(0, Act::Apply(s), NOT_ASSERTION, &format!("{name} {label}"));
            refused += 1;
        }
        println!("{name}: {refused} syntax axioms refused on {first}");
        assert_eq!(refused, count);
    }
}
