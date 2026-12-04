//! The dry-step candidate list against the unifying list on every goal of every theorem's own
//! replayed proof in the shipped libraries. MCEDIT_LIBRARIES names the directory of the exported
//! libraries; run them through scripts/require-tests.sh with --release and --ignored.

use mcedit::oracle::{Failure, drive_with};
use mcedit::{AutoOrder, Candidate, Candidates, Catalog, Error, Trial, fits};
use mcpack::library;
use mcpack::mm::{self, Grammar};

#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    theorems: usize,
    /// Theorems of a syntax typecode, which the screens do not prove.
    syntax: usize,
    goals: usize,
    /// Goals whose two lists differ.
    differing: usize,
    /// Listed by shape past a cap, refused by apply with the cap error.
    capped: usize,
    /// Listed by unification and refused by apply as too large.
    too_large: usize,
    /// Listed by both, with the count of every hypothesis where a cap lets the step through.
    recounted: usize,
    /// Candidates, over every goal, the dry step lists.
    listed: usize,
}

fn list(t: &mut Trial, goal: u32) -> Vec<Candidate> {
    match t.candidates(goal, usize::MAX).unwrap() {
        Candidates::List(l) => l,
        Candidates::Unconstrained => panic!("a bare goal"),
    }
}

fn run(name: &str) -> (Tally, Vec<String>) {
    let dir = std::env::var("MCEDIT_LIBRARIES").expect("MCEDIT_LIBRARIES names the libraries");
    let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).unwrap();
    let db = mm::parse(src.clone().into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let cat = Catalog::new(&db, &grammar, library::crc32(src.as_bytes()));
    let mut tally = Tally::default();
    let mut named = Vec::new();
    for theorem in db.theorems() {
        let label = db.stmt(theorem).label.clone();
        if db.syms[db.stmt(theorem).expr[0] as usize].name != "|-" {
            tally.syntax += 1;
            continue;
        }
        let step = std::cell::Cell::new(0);
        let driven = drive_with(&cat, theorem, |t, goal| {
            let at = step.replace(step.get() + 1);
            if t.session().is_bare(goal) {
                return;
            }
            tally.goals += 1;
            let old = match t.unifying_candidates(goal, usize::MAX).unwrap() {
                Candidates::List(l) => l,
                Candidates::Unconstrained => unreachable!(),
            };
            let new = list(t, goal);
            tally.listed += new.len();
            let parsed = |c: &Candidate| cat.parsed(c.assertion).unwrap();
            let term = t.session().goal(goal).unwrap().term;
            for c in &new {
                assert!(
                    fits(t.session().store(), &db, term, &parsed(c).conclusion),
                    "{name} {label} step {at}: {} does not fit",
                    db.stmt(c.assertion).label
                );
            }
            let mut by_number = new.clone();
            by_number.sort_by_key(|c| c.assertion);
            t.set_candidate_order(AutoOrder::Database);
            let database = list(t, goal);
            t.set_candidate_order(AutoOrder::Candidates);
            assert_eq!(
                database, by_number,
                "{name} {label} step {at}: database order"
            );
            if new == old {
                return;
            }
            tally.differing += 1;
            let only = |a: &[Candidate], b: &[Candidate]| -> Vec<Candidate> {
                a.iter()
                    .filter(|c| !b.iter().any(|d| d.assertion == c.assertion))
                    .copied()
                    .collect()
            };
            for (list, cap) in [(only(&new, &old), true), (only(&old, &new), false)] {
                for c in list {
                    let mark = t.mark();
                    let done = t.apply(goal, c.assertion);
                    t.rollback(mark);
                    let what = format!(
                        "{name} {label} step {at} goal {goal}: {} {done:?}",
                        db.stmt(c.assertion).label
                    );
                    match (cap, done) {
                        (true, Err(Error::Cap(_))) => tally.capped += 1,
                        (false, Err(Error::TooLarge)) => tally.too_large += 1,
                        _ => panic!("unexplained: {what}"),
                    }
                    named.push(what);
                }
            }
            // what both lists hold agrees, but for the count of one a cap lets through
            for c in &new {
                let Some(o) = old.iter().find(|o| o.assertion == c.assertion) else {
                    continue;
                };
                if c == o {
                    continue;
                }
                let hyps = parsed(c).hyps.len();
                let mark = t.mark();
                let done = t.apply(goal, c.assertion);
                t.rollback(mark);
                let what = format!(
                    "{name} {label} step {at} goal {goal}: {} counts {} not {} ({done:?})",
                    db.stmt(c.assertion).label,
                    c.new_goals,
                    o.new_goals
                );
                assert!(
                    matches!(done, Err(Error::Cap(_))) && c.new_goals == hyps,
                    "unexplained: {what}"
                );
                tally.recounted += 1;
                named.push(what);
            }
        });
        match driven {
            Ok(_) => tally.theorems += 1,
            Err(Failure::Original(_)) => {}
            Err(e) => panic!("{label}: {e:?}"),
        }
    }
    (tally, named)
}

fn check(name: &str, expected: Tally) {
    let (tally, named) = run(name);
    println!("{name}: {tally:?}");
    for n in &named {
        println!("  {n}");
    }
    assert_eq!(tally, expected, "{name}");
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn prop() {
    check(
        "prop",
        Tally {
            theorems: 756,
            syntax: 0,
            goals: 2473,
            differing: 0,
            capped: 0,
            too_large: 0,
            recounted: 0,
            listed: 209404,
        },
    );
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn pred() {
    check(
        "pred",
        Tally {
            theorems: 1125,
            syntax: 2,
            goals: 4122,
            differing: 0,
            capped: 0,
            too_large: 0,
            recounted: 0,
            listed: 438338,
        },
    );
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn ring() {
    check(
        "ring",
        Tally {
            theorems: 3049,
            syntax: 2,
            goals: 19611,
            differing: 12,
            capped: 35,
            too_large: 0,
            recounted: 1,
            listed: 3678856,
        },
    );
}
