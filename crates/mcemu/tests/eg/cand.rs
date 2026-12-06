use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::scanlib::*;
use crate::start::SRC;
use crate::state::State;
use crate::support::*;
use mcedit::oracle::{ProofNode, proof_tree};
use mcedit::{Act, Candidates, Catalog, GoalState, fits};
use mcpack::mm::{Database, Grammar, Kind};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// 16 compared entries, in lib_scan's units.
pub const BUDGET: u16 = 16 * 8;

/// Where the tests put the packed arities lib_scan copies, 64 bytes in bank B beside the block.
pub const PACKED_AT: u16 = SCAN_BLOCK + 0x10;

pub fn is_cap(status: u8) -> bool {
    matches!(status, CAP_GOALS | CAP_UNKNOWNS | CAP_HEAP | CAP_CONDS)
}

impl Eg {
    pub fn place(&self) -> Place {
        Place {
            block: SCAN_BLOCK,
            goal: TERM_AT,
            arities: PACKED_AT,
        }
    }

    /// One call of lib_pack on the engine's table of syntax arities, into `place().arities`.
    pub fn pack_arities(&mut self) -> Out {
        let regs = Regs {
            a: 0xA5,
            hl: self.base + k("EG_ARITY") as u16,
            de: PACKED_AT,
            ..Regs::default()
        };
        let out = self.rig.call("LIB_PACK", regs);
        assert_eq!(out.status(), OK, "lib_pack");
        out
    }

    /// The goal's term as eg_resolve writes it.
    pub fn goal_term(&mut self, goal: u8) -> Vec<u8> {
        let (status, entry) = self.goal_at(goal);
        assert_eq!(status, OK);
        let at = self.rig.peek(entry, 2);
        let (status, term) =
            self.resolve(usize::from(u16::from_le_bytes([at[0], at[1]])), TERM_MAX);
        assert_eq!(status, OK);
        term
    }

    /// One call of lib_scan on the term in TERM_AT.
    pub fn scan_once(&mut self, term: &[u8], next: u16, bound: u16, budget: u16) -> Scan {
        self.pack_arities();
        let place = self.place();
        self.rig.scan_call(
            place,
            [next, bound, budget, place.arities],
            term,
            None,
            None,
        )
    }

    /// Every number lib_scan finds below `bound`, and the longest call.
    pub fn scan_numbers(&mut self, term: &[u8], bound: u16, budget: u16) -> (Vec<u16>, u32) {
        let (mut found, mut next, mut longest) = (Vec::new(), 0u16, 0u32);
        for _ in 0..2 * usize::from(bound) + 4 {
            let s = self.scan_once(term, next, bound, budget);
            longest = longest.max(s.out.tstates);
            match s.status {
                ST_OK => {
                    found.push(s.hl);
                    next = s.next;
                }
                11 => next = s.next,
                12 => return (found, longest),
                other => panic!("lib_scan status {other} at {next}"),
            }
        }
        panic!("lib_scan did not reach its end below {bound}: next is {next}")
    }
}

/// The model's candidates for `goal` in the section's order, as (number, new goals).
pub fn model_list(both: &mut Both, goal: u32) -> Vec<(u16, usize)> {
    let found = both.trial.candidates(goal, usize::MAX).unwrap();
    match found {
        Candidates::List(list) => list
            .iter()
            .map(|c| {
                (
                    both.mirror.catalog.number(c.assertion).unwrap() as u16,
                    c.new_goals,
                )
            })
            .collect(),
        Candidates::Unconstrained => panic!("a bare goal"),
    }
}

/// The assertions below the theorem whose conclusion passes `fits`, by the model.
pub fn model_fits(both: &Both, goal: u32) -> (HashSet<u16>, HashSet<u16>) {
    let session = both.trial.session();
    let term = session.goal(goal).unwrap().term;
    let theorem = both.mirror.catalog.number(session.theorem()).unwrap();
    let (mut fit, mut unusable) = (HashSet::new(), HashSet::new());
    for n in 0..theorem {
        let id = both.mirror.catalog.assertion(n).unwrap();
        let db = both.mirror.db;
        let provable = db.syms[db.stmt(id).expr[0] as usize].name == "|-";
        match both.mirror.catalog.parsed(id) {
            Ok(parsed) if provable => {
                if fits(session.store(), db, term, &parsed.conclusion) {
                    fit.insert(n as u16);
                }
            }
            _ => {
                unusable.insert(n as u16);
            }
        }
    }
    (fit, unusable)
}

/// What one goal's checks found.
#[derive(Default, Debug)]
pub struct Found {
    pub goals: usize,
    pub scanned: usize,
    pub s: usize,
    pub listed: usize,
    pub statuses: BTreeMap<u8, usize>,
    pub extras: usize,
}

/// The session bytes a try must leave alone.
pub fn kept(eg: &mut Eg) -> (Vec<u8>, Vec<u8>, u8) {
    let st = State::read(eg);
    (st.session(), st.constants(), eg.var("V_TRY"))
}

/// Scans `goal`, tries every assertion the scan finds, and compares with the model's list.
pub fn check_goal(both: &mut Both, goal: u32, found: &mut Found, ctx: &str) -> Vec<(u16, u8)> {
    let theorem = both
        .mirror
        .catalog
        .number(both.trial.session().theorem())
        .unwrap() as u16;
    let term = both.eg.goal_term(goal as u8);
    let want = model_list(both, goal);
    let (fit, unusable) = model_fits(both, goal);
    let (s, _) = both.eg.scan_numbers(&term, theorem, BUDGET);
    let s_set: HashSet<u16> = s.iter().copied().collect();
    let order = model_hits(
        &both.mirror.catalog,
        &both.mirror.syntax,
        &term,
        usize::from(theorem),
    );
    assert_eq!(s, order, "{ctx}: the scan's order is the model's");
    assert!(
        fit.is_subset(&s_set),
        "{ctx}: the scan misses {:?}",
        fit.difference(&s_set).collect::<Vec<_>>()
    );
    for n in s_set.difference(&fit) {
        assert!(
            unusable.contains(n),
            "{ctx}: the scan found {n}, which does not fit"
        );
        found.extras += 1;
    }
    assert_eq!(both.eg.save().status(), OK);
    let before = kept(&mut both.eg);
    let mut list = Vec::new();
    for &n in &s {
        let out = both.eg.try_apply(goal as u8, usize::from(n));
        let status = out.status();
        *found.statuses.entry(status).or_default() += 1;
        let wanted = want.iter().find(|w| w.0 == n);
        match wanted {
            Some(&(_, k)) => {
                assert!(status == OK || is_cap(status), "{ctx}: {n} status {status}");
                assert_eq!(usize::from(out.de as u8), k, "{ctx}: {n} new goals");
                list.push((n, out.de as u8));
            }
            None => assert!(
                status != OK && !is_cap(status),
                "{ctx}: {n} is not listed, the try says {status}"
            ),
        }
        assert!(
            kept(&mut both.eg) == before,
            "{ctx}: try {n} (status {status}) changed the session"
        );
    }
    let want_list: Vec<(u16, u8)> = want.iter().map(|&(n, k)| (n, k as u8)).collect();
    assert_eq!(list, want_list, "{ctx}: the list");
    found.goals += 1;
    found.scanned += usize::from(theorem);
    found.s += s.len();
    found.listed += list.len();
    list
}

/// A try between eg_save and the step neither makes the copy valid nor spoils it: the real step
/// of the first assertion that lists, then eg_restore, give back the session the save took.
/// True when some listed row steps, so the test ran.
pub fn tries_and_the_copy(both: &mut Both, goal: u32, list: &[(u16, u8)], ctx: &str) -> bool {
    let Some(&(n, _)) = list
        .iter()
        .find(|&&(n, _)| both.eg.try_apply(goal as u8, usize::from(n)).status() == OK)
    else {
        return false;
    };
    let log_before = both.eg.log_bytes(LOG_AT);
    assert_eq!(both.eg.save().status(), OK);
    assert_eq!(both.eg.var("V_SNAP"), 1);
    let before = kept(&mut both.eg);
    for &(m, _) in list {
        both.eg.try_apply(goal as u8, usize::from(m));
        assert_eq!(
            both.eg.var("V_SNAP"),
            1,
            "{ctx}: a try leaves the copy as saved"
        );
    }
    assert!(kept(&mut both.eg) == before, "{ctx}");
    let done = both.eg.apply(goal as u8, usize::from(n));
    assert_eq!(done.status(), OK, "{ctx}: the step the try listed");
    assert_eq!(
        both.eg.var("V_SNAP"),
        2,
        "{ctx}: the step makes the copy valid"
    );
    assert_eq!(both.eg.log_append(LOG_AT, goal as u8 | 0x80, n), OK);
    let restored = both.eg.restore(LOG_AT);
    assert_eq!(
        restored.status(),
        OK,
        "{ctx}: eg_restore after tries and a step"
    );
    let (mut after, mut taken) = (kept(&mut both.eg), before.clone());
    assert_eq!(after.0[12 + 1], 0, "{ctx}: eg_restore consumed the copy");
    after.0[12 + 1] = 1;
    taken.0[12 + 1] = 1;
    assert!(
        after == taken,
        "{ctx}: the session after eg_restore is the one eg_save took"
    );
    assert_eq!(both.eg.log_bytes(LOG_AT), log_before, "{ctx}: the log");
    true
}

/// Takes every step of the theorem's own proof, calling `at_goal` on each goal first. True when the proof ran to its end,
/// false when a step was refused.
pub fn drive(
    both: &mut Both,
    db: &Database,
    root: Rc<ProofNode>,
    mut at_goal: impl FnMut(&mut Both, u32, usize),
) -> bool {
    let mut todo: HashMap<u32, Rc<ProofNode>> = HashMap::from([(0, root)]);
    let (mut after, mut taken) = (None, 0);
    while let Some(goal) = both.trial.following(after) {
        let node = todo.remove(&goal).expect("every open goal has its node");
        if !both.trial.session().is_bare(goal) {
            at_goal(both, goal, taken);
        }
        let act = if db.stmt(node.label).kind == Kind::Essential {
            Act::Close(node.label)
        } else {
            Act::Apply(node.label)
        };
        let (status, error) = both.step(goal, act);
        if error.is_some() {
            return false;
        }
        assert_eq!(status, OK);
        let session = both.trial.session();
        for (child, sub) in session.children(goal).zip(&node.children) {
            if session.goal(child).map(|g| g.state) == Some(GoalState::Open) {
                todo.insert(child, sub.clone());
            }
        }
        taken += 1;
        after = Some(goal);
    }
    true
}

#[test]
fn the_scan_and_the_try_list_what_the_model_lists_on_every_goal_of_the_fixture_proofs() {
    both_interrupt_states(|| {
        let db = parse(SRC);
        let bytes = pack_all(&db);
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&db, &grammar, 0);
        let mirror = Mirror::new(&db, catalog, &bytes);
        let mut found = Found::default();
        let (mut copies, mut ended) = (0, 0);
        for label in ["a1i", "t1", "bk"] {
            let theorem = db.find(label).unwrap();
            let root = proof_tree(&db, theorem).unwrap();
            let mut both = Both::start(&bytes, WS_BELOW, &mirror, label).unwrap();
            both.thorough = false;
            both.eg.rig.sp = STACK_TOP;
            ended += usize::from(drive(&mut both, &db, root, |both, goal, step| {
                let ctx = format!("{label} step {step}");
                let list = check_goal(both, goal, &mut found, &ctx);
                copies += usize::from(tries_and_the_copy(both, goal, &list, &ctx));
            }));
        }
        println!(
            "{found:?}, the copy test ran on {copies} goals, {ended} proofs driven to their end"
        );
        assert_eq!(found.goals, 8, "{found:?}");
        assert_eq!(copies, 8, "goals where the copy test ran");
        assert_eq!(ended, 3, "proofs driven to their end");
        assert_eq!(
            found.statuses,
            BTreeMap::from([(OK, 16)]),
            "every try the scan finds is accepted: no cap, no refusal"
        );
        assert_eq!(
            (found.extras, found.s, found.listed),
            (0, 16, 16),
            "{found:?}"
        );
    });
}

#[test]
fn the_try_goes_as_deep_on_the_stack_as_the_steps_do_and_two_bytes_more() {
    let db = parse(SRC);
    let bytes = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut found = Found::default();
    let mut machine = Some(Eg::new(&bytes, WS_BELOW));
    for label in ["a1i", "t1", "bk"] {
        let root = proof_tree(&db, db.find(label).unwrap()).unwrap();
        let mut both = Both::start_in(machine.take().unwrap(), &mirror, label).unwrap();
        both.thorough = false;
        if both.eg.depths.is_none() {
            both.eg.probe_stack();
        }
        drive(&mut both, &db, root, |both, goal, step| {
            check_goal(both, goal, &mut found, &format!("{label} step {step}"));
        });
        machine = Some(both.eg);
    }
    let depths = machine.unwrap().depths.unwrap();
    println!("{depths:?}");
    let get = |name: &str| depths[name];
    assert_eq!(
        get("EG_TRY"),
        get("EG_APPLY") + 2,
        "eg_try is eg_apply's chain and its own call"
    );
}
