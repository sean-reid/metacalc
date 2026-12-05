//! Try on saved prefixes of the shipped theorems' own proofs, on the calculator and the model: every prefix of prop, and
//! samples of pred and ring that hold the goals with the most unknowns, the goals past 126 bytes of term and the goal unk.md
//! names as the slowest. The settled frame of each is compared with the model's, and the goals that hold an unknown, the
//! goals that fold and the ellipsis rows are counted. They need the built libraries and fail without them.

use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_pending::settled_phases_of;
use crate::try_screen::*;
use crate::try_sweeps::{delete_log, plant_prefix};
use mcedit::oracle::drive_with;
use mcedit::{Catalog, Head, TermId, Trial};
use mcpack::mm::{self, Grammar};
use mcui::Key;
use mcui::expr::{Expr, Shape};
use mcui::fold::has_unknown;
use std::collections::BTreeMap;

/// What the model's goal on screen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub tokens: usize,
    pub bytes: usize,
    pub unknowns: usize,
}

/// A saved prefix of a theorem's proof. The stats are the model's where the driver stops at it, which is where its
/// finish has closed what it closes, and none where the prefix cuts a group.
pub struct Prefix {
    pub close: Close,
    pub label: String,
    pub stats: Option<Stats>,
    /// The proof's own next step: its goal byte with the group mark and its word, an assertion's number or a close.
    pub next: (u8, u16),
}

/// The bytes the engine writes for a term: one a node, a variable included, and two for an unbound unknown.
fn engine_bytes(trial: &Trial, term: TermId) -> usize {
    let store = trial.session().store();
    match store.head(term) {
        Some(Head::Meta(_)) => 2,
        Some(Head::App(_)) => {
            1 + store
                .children(term)
                .iter()
                .map(|&kid| engine_bytes(trial, kid))
                .sum::<usize>()
        }
        _ => 1,
    }
}

/// The expression the proving screen builds of a term.
pub fn shape(trial: &Trial, term: TermId) -> Shape {
    let session = trial.session();
    let (store, db) = (session.store(), session.db());
    match store.head(term) {
        Some(Head::Var(var)) => Shape::leaf(&db.syms[var as usize].name),
        Some(Head::Meta(meta)) => Shape::leaf(&format!("?{meta}")),
        Some(Head::App(syntax)) => {
            let stmt = db.stmt(syntax);
            let kids = store.children(term);
            let parts = stmt.expr[1..]
                .iter()
                .map(|&sym| {
                    let slot = db.syms[sym as usize]
                        .is_var
                        .then(|| {
                            stmt.frame
                                .hyps
                                .iter()
                                .position(|&h| db.stmt(h).expr[1] == sym)
                        })
                        .flatten();
                    match slot {
                        Some(i) => shape(trial, kids[i]),
                        None => Shape::tok(&db.syms[sym as usize].name),
                    }
                })
                .collect();
            Shape::node(parts)
        }
        None => panic!("a goal's term is in the store"),
    }
}

fn sum(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)))
}

/// Every prefix of every theorem's proof that fits the log, from one step to the log's 96, with the next step's goal on
/// screen, in the order of the library. A prefix is the saved form cut after its steps and its header made again.
pub fn prefixes(sweep: &Sweep) -> Vec<Prefix> {
    let db = mm::parse(sweep.source.clone().into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(&db, &grammar, lib_of(sweep.built).crc());
    let mut out = Vec::new();
    for theorem in db.theorems() {
        let Some(number) = catalog.number(theorem) else {
            continue;
        };
        if db.syms[db.stmt(theorem).expr[0] as usize].name != "|-" {
            continue;
        }
        let label = db.stmt(theorem).label.clone();
        let mut stops: BTreeMap<usize, Stats> = BTreeMap::new();
        let driven = drive_with(&catalog, theorem, |trial: &mut Trial<'_>, goal| {
            let term = trial.session().goal(goal).expect("a goal").term;
            let expr = Expr::build(vec!["|-".into()], &shape(trial, term));
            let unknowns = expr
                .tokens()
                .iter()
                .filter(|t| t.len() > 1 && t.starts_with('?'))
                .count();
            assert_eq!(unknowns > 0, has_unknown(&expr));
            let stats = Stats {
                tokens: expr.tokens().len(),
                bytes: engine_bytes(trial, term),
                unknowns,
            };
            stops.insert(trial.log().len(), stats);
        });
        let Ok(driven) = driven else {
            continue;
        };
        let full = driven.trial.save(None);
        let count = (full.len() - 16) / 3;
        for k in 1..count.min(LOG_STEPS + 1) {
            let mut bytes = full[..16 + 3 * k].to_vec();
            bytes[11] = full[16 + 3 * k] & 0x7F;
            bytes[12..14].copy_from_slice(&(k as u16).to_le_bytes());
            let check = sum(&bytes[..14]).wrapping_add(sum(&bytes[16..]));
            bytes[14..16].copy_from_slice(&check.to_le_bytes());
            out.push(Prefix {
                close: Close {
                    theorem: number,
                    step: k,
                    hyp: 0,
                    prefix: bytes,
                    after: Vec::new(),
                    leading: false,
                },
                label: label.clone(),
                stats: stops.get(&k).copied(),
                next: (
                    full[16 + 3 * k],
                    u16::from_le_bytes([full[17 + 3 * k], full[18 + 3 * k]]),
                ),
            });
        }
    }
    out
}

/// What opening each of the prefixes did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub prefixes: usize,
    pub with_unknown: usize,
    pub folded: usize,
    pub ellipsis: usize,
    pub most_bytes: usize,
    pub most_tokens: usize,
    pub most_unknowns: usize,
}

/// Runs `body` on each prefix of `picked` from the theorem's screen, theorem by theorem on one list, which the body leaves
/// as it found it.
pub fn each_prefix(
    sweep: &Sweep,
    real: bool,
    picked: &[&Prefix],
    body: &mut dyn FnMut(&mut Walker, &Prefix),
) {
    each_prefix_opened(sweep, real, picked, &opened_on, body);
}

/// `each_prefix` with the rig that opens the first theorem's screen given: `open(built, real, stage, n)`.
pub fn each_prefix_opened(
    sweep: &Sweep,
    real: bool,
    picked: &[&Prefix],
    open: &dyn Fn(&'static crate::app::Built, bool, usize, usize) -> Walker,
    body: &mut dyn FnMut(&mut Walker, &Prefix),
) {
    let mut walker: Option<Walker> = None;
    let mut at = 0;
    while at < picked.len() {
        let n = picked[at].close.theorem;
        let group: Vec<&Prefix> = picked[at..]
            .iter()
            .take_while(|p| p.close.theorem == n)
            .copied()
            .collect();
        at += group.len();
        let w = match walker.as_mut() {
            None => walker.insert(open(sweep.built, real, sweep.stage(), n)),
            Some(w) => {
                w.back();
                crate::theorem_rig::calculator_model(&mut w.list.ui);
                w.hold_preview();
                w.goto(n);
                w.hold_preview();
                w.open();
                w
            }
        };
        let mark = w.list.log.len();
        for p in group {
            w.list.run.shell.at_rest();
            body(w, p);
        }
        w.list.log.truncate(mark);
    }
}

/// Opens each prefix of `picked` on the calculator, every frame the model's, then leaves.
pub fn open_all(sweep: &Sweep, real: bool, picked: &[&Prefix]) -> Opened {
    let lib = lib_of(sweep.built);
    let mut tally = Opened::default();
    each_prefix(sweep, real, picked, &mut |w, p| {
        let c = &p.close;
        let n = c.theorem;
        let what = format!("{} step {}", p.label, c.step);
        plant_prefix(w, c);
        w.list.ui.press(Key::F4);
        w.list.log.push(Key::F4);
        let want = w.list.shown();
        w.tap(F4);
        settled_phases_of(w, &want, &what, &|k| lib.label(k).to_string());
        assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}");
        assert_eq!(w.frame()[5], c.prefix[11], "{what}: the goal on screen");
        let tokens = w.list.ui.goal_tokens().expect("a goal");
        let bytes = w.list.ui.goal_term_bytes().expect("a goal");
        let unknowns = tokens
            .iter()
            .filter(|t| t.len() > 1 && t.starts_with('?'))
            .count();
        let got = Stats {
            tokens: tokens.len(),
            bytes,
            unknowns,
        };
        assert!(
            p.stats.is_none_or(|s| s == got),
            "{what}: the model's goal is {got:?}, the driver's {:?}",
            p.stats
        );
        let tlen = w.var16("TY_TLEN");
        assert_eq!(
            tlen, bytes,
            "{what}: the engine's term and the model's count"
        );
        tally.prefixes += 1;
        tally.with_unknown += usize::from(unknowns > 0);
        tally.folded += usize::from(w.list.ui.goal_folded() == Some(true));
        tally.ellipsis += usize::from(tlen == 0);
        tally.most_bytes = tally.most_bytes.max(bytes);
        tally.most_tokens = tally.most_tokens.max(tokens.len());
        tally.most_unknowns = tally.most_unknowns.max(unknowns);
        assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR leaves");
        assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}");
        delete_log(w, n);
    });
    tally
}

/// The `k` prefixes with stats that have the most unknowns, ties to the earlier.
pub fn most_unknowns(all: &[Prefix], k: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..all.len()).filter(|&i| all[i].stats.is_some()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(all[i].stats.unwrap().unknowns), i));
    order.truncate(k);
    order
}

/// Every prefix of `name`, with the most tokens, term bytes and unknowns of any of their goals asserted: no goal of the
/// shipped libraries comes near the calculator's room of 238 tokens or the engine's 192 bytes of term.
fn shipped(name: &'static str) -> (Sweep, Vec<Prefix>) {
    let sweep = Sweep::shipped(name);
    let all = prefixes(&sweep);
    let stops: Vec<Stats> = all.iter().filter_map(|p| p.stats).collect();
    let most = |field: fn(&Stats) -> usize| stops.iter().map(field).max().unwrap();
    let got = (
        all.len(),
        stops.len(),
        most(|s| s.tokens),
        most(|s| s.bytes),
        most(|s| s.unknowns),
    );
    println!("{name}: prefixes, stops, most tokens, bytes and unknowns: {got:?}");
    let want = match name {
        "prop" => (1718, 1718, 78, 55, 12),
        "pred" => (2998, 2998, 78, 55, 16),
        _ => (16551, 16551, 148, 153, 40),
    };
    assert_eq!(got, want, "{name}");
    (sweep, all)
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_prefixes_stub() {
    let (sweep, all) = shipped("prop");
    let picked: Vec<&Prefix> = all.iter().collect();
    let got = open_all(&sweep, false, &picked);
    println!("prop: {got:?}");
    assert_eq!(got, PROP);
}

/// The sample of `name`: the ten goals with the most unknowns, the prefixes `extra` names and every k-th of the rest, with
/// the goals past 126 bytes of term as (theorem, step, bytes) in `big` and the ten with the most unknowns as (theorem,
/// step, unknowns) in `most`, asserted.
pub fn selection(
    name: &'static str,
    extra: &dyn Fn(&Stats) -> bool,
    big: &[(&str, usize, usize)],
    most: &[(&str, usize, usize)],
) -> (Sweep, Vec<Prefix>, Vec<usize>) {
    let (sweep, all) = shipped(name);
    let top = most_unknowns(&all, 10);
    let past: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].stats.is_some_and(|s| s.bytes > 126))
        .collect();
    let key = |at: &[usize], field: fn(&Stats) -> usize| -> Vec<(String, usize, usize)> {
        at.iter()
            .map(|&i| {
                let p = &all[i];
                (p.label.clone(), p.close.step, field(&p.stats.unwrap()))
            })
            .collect()
    };
    let want = |list: &[(&str, usize, usize)]| -> Vec<(String, usize, usize)> {
        list.iter()
            .map(|&(l, k, n)| (l.to_string(), k, n))
            .collect()
    };
    println!(
        "{name}: past 126 bytes {:?}, most unknowns {:?}",
        key(&past, |s| s.bytes),
        key(&top, |s| s.unknowns)
    );
    assert_eq!(key(&past, |s| s.bytes), want(big), "{name}: past 126 bytes");
    assert_eq!(
        key(&top, |s| s.unknowns),
        want(most),
        "{name}: most unknowns"
    );
    let forced = |i: usize| top.contains(&i) || all[i].stats.is_some_and(|s| extra(&s));
    let picked: Vec<usize> = sample(&all, 300, &forced);
    (sweep, all, picked)
}

fn opened_sample(sweep: &Sweep, all: &[Prefix], picked: Vec<usize>, name: &str) -> Opened {
    let picked: Vec<&Prefix> = picked.into_iter().map(|i| &all[i]).collect();
    let got = open_all(sweep, false, &picked);
    println!("{name}: {got:?}");
    got
}

/// Ring's sample: the goals past 126 bytes, the one of 107 tokens and 40 unknowns that unk.md names as the slowest, the ten
/// with the most unknowns and every k-th of the rest.
pub fn ring_selection() -> (Sweep, Vec<Prefix>, Vec<usize>) {
    selection(
        "ring",
        &|s| s.bytes > 126 || (s.tokens == 107 && s.unknowns == 40),
        &RING_BIG,
        &RING_TOP,
    )
}

/// `all` thinned to about `target`: the prefixes `forced` names, then every k-th of the rest.
pub fn sample(all: &[Prefix], target: usize, forced: &dyn Fn(usize) -> bool) -> Vec<usize> {
    let must: Vec<usize> = (0..all.len()).filter(|&i| forced(i)).collect();
    let stride = (all.len() / target.saturating_sub(must.len()).max(1)).max(1);
    let mut picked: Vec<usize> = (0..all.len()).step_by(stride).collect();
    picked.extend(must);
    picked.sort_unstable();
    picked.dedup();
    picked
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_prefixes_stub() {
    let (sweep, all, picked) = selection("pred", &|s| s.bytes > 126, &[], &PRED_TOP);
    assert_eq!(opened_sample(&sweep, &all, picked, "pred"), PRED);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_prefixes_stub() {
    let (sweep, all, picked) = ring_selection();
    assert_eq!(opened_sample(&sweep, &all, picked, "ring"), RING);
}

const PROP: Opened = Opened {
    prefixes: 1718,
    with_unknown: 748,
    folded: 10,
    ellipsis: 0,
    most_bytes: 55,
    most_tokens: 78,
    most_unknowns: 12,
};
const PRED: Opened = Opened {
    prefixes: 308,
    with_unknown: 137,
    folded: 14,
    ellipsis: 0,
    most_bytes: 55,
    most_tokens: 78,
    most_unknowns: 16,
};
const RING: Opened = Opened {
    prefixes: 303,
    with_unknown: 228,
    folded: 48,
    ellipsis: 0,
    most_bytes: 153,
    most_tokens: 148,
    most_unknowns: 40,
};

const PRED_TOP: [(&str, usize, usize); 10] = [
    ("eu6lem", 14, 16),
    ("dfbi1", 2, 12),
    ("dfbi1", 3, 12),
    ("eu6lem", 10, 12),
    ("eu6lem", 11, 11),
    ("eu6lem", 15, 10),
    ("eu6", 4, 9),
    ("sbbi", 7, 8),
    ("eu6lem", 16, 8),
    ("sbequ2", 5, 7),
];
const RING_TOP: [(&str, usize, usize); 10] = [
    ("isrng", 58, 40),
    ("isring", 55, 40),
    ("ringdilem", 18, 24),
    ("ringdilem", 36, 24),
    ("frrlem6", 4, 23),
    ("frrrel", 1, 23),
    ("frrlem2", 3, 22),
    ("frrlem6", 9, 22),
    ("sbth", 27, 22),
    ("ringdilem", 14, 19),
];
const RING_BIG: [(&str, usize, usize); 4] = [
    ("isrng", 58, 129),
    ("isrng", 59, 153),
    ("isring", 55, 129),
    ("isring", 56, 153),
];
