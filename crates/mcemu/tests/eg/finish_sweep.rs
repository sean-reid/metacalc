//! The finish of every theorem of the shipped libraries whose own proof reaches no open goal, at a
//! budget of 128 visits and of 1, against the model's.

use crate::finish_case::{Case, ended};
use crate::library::{Tally, shipped, walk};
use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use mcedit::Catalog;
use mcedit::oracle::proof_tree;
use mcpack::mm::Database;
use mcpack::mm::Grammar;

/// The ceiling on any call at a budget of 128, in T-states.
pub const CALL_CEILING: u32 = 1_200_000;

/// What a shard found.
#[derive(Debug, Default)]
pub struct Totals {
    pub theorems: usize,
    /// Theorems whose proof the caps or a bare unknown stop.
    pub stopped: usize,
    pub finished: usize,
    pub binders: usize,
    pub assigns: usize,
    pub backups: usize,
    /// Theorems with a back-up: name, assigns, back-ups.
    pub backed_up: Vec<(String, usize, usize)>,
    /// Calls at 128 and at 1.
    pub calls: (usize, usize),
    /// Calls at 1 of the theorems that bind something, and at 128.
    pub binder_calls: (usize, usize),
    /// Finishes that make two or more assigns, each of which a budget of 1 cuts into more calls.
    pub multi: usize,
    pub tstates: u64,
    /// The five dearest calls at 128: T-states, visits counted, theorem.
    pub dearest: Vec<(u32, u16, String)>,
    /// The most visits one condition made, with its theorem.
    pub condition: (u16, String),
    /// The most visits one call at 128 counted, with its theorem.
    pub counted: (u16, String),
}

/// The theorem's own proof driven to its end on both sides with nothing compared on the way.
pub fn walked<'a>(
    eg: Eg,
    db: &Database,
    mirror: &Mirror<'a>,
    label: &str,
) -> Result<Case<'a>, Box<Eg>> {
    let root = proof_tree(db, db.find(label).unwrap()).unwrap();
    let mut both = Both::start_in(eg, mirror, label).unwrap();
    both.thorough = false;
    both.quiet = true;
    walk(&mut both, db, root, &mut Tally::default());
    ended(both)
}

/// The library's `name`, parsed, with its mirror's inputs.
pub fn library(name: &str) -> (Database, Vec<u8>) {
    let (src, bytes) = shipped(name);
    (mcpack::mm::parse(src.into_bytes()).unwrap(), bytes)
}

pub fn finish_library(name: &str, base: u16) -> Totals {
    let (db, bytes) = library(name);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut totals = Totals::default();
    let mut eg = Eg::new(&bytes, base);
    eg.watch = name == "pred";
    for theorem in db.theorems() {
        let label = db.stmt(theorem).label.clone();
        totals.theorems += 1;
        match walked(eg, &db, &mirror, &label) {
            Err(back) => {
                totals.stopped += 1;
                eg = *back;
            }
            Ok(mut case) => {
                add(&mut totals, &mut case, &mirror);
                eg = case.eg;
            }
        }
    }
    totals.dearest.sort_by_key(|c| std::cmp::Reverse(c.0));
    totals.dearest.truncate(5);
    totals
}

fn add(totals: &mut Totals, case: &mut Case, mirror: &Mirror) {
    let label = case.label.clone();
    let wide = case.run(mirror, 128);
    let one = case.run(mirror, 1);
    assert_eq!(wide.verdict, 1, "{label}: every finish ends finished");
    assert_eq!(wide.left, 0, "{label}: no unknown left");
    let binds = case.unbound > 0;
    assert_eq!(
        binds,
        wide.assigns > 0,
        "{label}: a finish assigns when an unknown is unbound"
    );
    assert!(
        one.run.calls >= wide.run.calls,
        "{label}: a budget of 1 makes no fewer calls"
    );
    totals.finished += 1;
    totals.assigns += wide.assigns;
    totals.backups += wide.backups;
    totals.calls.0 += wide.run.calls;
    totals.calls.1 += one.run.calls;
    if binds {
        totals.binders += 1;
        totals.binder_calls.0 += wide.run.calls;
        totals.binder_calls.1 += one.run.calls;
        if wide.assigns > 1 {
            totals.multi += 1;
            assert!(
                one.run.calls > wide.run.calls,
                "{label}: a cut at every place makes more calls"
            );
        }
    }
    if wide.backups > 0 {
        totals
            .backed_up
            .push((label.clone(), wide.assigns, wide.backups));
    }
    totals.tstates += wide.run.tstates;
    for &(tstates, visits, ..) in &wide.run.each {
        totals.dearest.push((tstates, visits, label.clone()));
        if visits > totals.counted.0 {
            totals.counted = (visits, label.clone());
        }
    }
    totals.dearest.sort_by_key(|c| std::cmp::Reverse(c.0));
    totals.dearest.truncate(5);
    let condition = case.stepped(128, &wide.after);
    for &(_, spent, ..) in &wide.run.each {
        assert!(
            spent <= 128 + condition,
            "{label}: a call counted {spent} visits, past 128 by more than the {condition} of one condition"
        );
    }
    if condition > totals.condition.0 {
        totals.condition = (condition, label);
    }
}
