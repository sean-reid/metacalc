//! What a theorem's own proof asks of a user at the Try screen, from the model's driver: the steps in the order the screen
//! offers its goals, each the assertion to apply or the hypothesis to use, with the model's saved form of the proof once the
//! step is taken, and how the proof ends: finished, not valid yet, or at a step the model refuses.

use crate::sweep_rig::*;
use crate::theorem_rig::*;
use mcedit::oracle::{End, Unfinished, drive_with};
use mcedit::{Act, Catalog, GoalId, Trial};
use mcpack::mm::{self, Grammar, Kind};
use std::ops::Range;

pub const TOO_LARGE: &str = "Its proof is too large";
pub const TOO_MANY_UNKNOWNS: &str = "Too many unknowns are left";
pub const DISTINCT: &str = "It breaks a distinct variable rule";
pub const NOT_KNOWN: &str = "Not known yet";

/// What a step does: apply the assertion labelled so, or close with the essential hypothesis of that index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Aply(String),
    Use(usize),
}

/// A step: the goal it is taken on and the model's saved form of the proof after it, the next goal on screen.
pub struct Move {
    pub goal: u8,
    pub what: Do,
    pub after: Vec<u8>,
}

/// How a proof ends. A refused step is the one the model's driver could not take, with the notice's text and what the
/// refusal was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    Finished,
    NotValid,
    /// The run stops after the steps it was given, the proof not over.
    Cut,
    Refused {
        text: &'static str,
        why: String,
        tried: Do,
        goal: u8,
    },
}

pub struct Plan {
    pub number: usize,
    pub label: String,
    pub moves: Vec<Move>,
    pub ending: Ending,
}

/// The labels of the theorems the library numbers that are not of the provable typecode, which no plan covers: the Try screen
/// opens no proof on them and the sweeps count them as neither theorems nor steps.
pub fn unprovable(sweep: &Sweep) -> Vec<String> {
    let db = mm::parse(sweep.source.clone().into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(&db, &grammar, lib_of(sweep.built).crc());
    db.theorems()
        .filter(|&t| {
            catalog.number(t).is_some() && db.syms[db.stmt(t).expr[0] as usize].name != "|-"
        })
        .map(|t| db.stmt(t).label.clone())
        .collect()
}

/// The plan of every theorem numbered in `range` that the Try screen opens a proof on, in the order of the library.
pub fn plans(sweep: &Sweep, range: Range<usize>) -> Vec<Plan> {
    let db = mm::parse(sweep.source.clone().into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(&db, &grammar, lib_of(sweep.built).crc());
    let mut out = Vec::new();
    for theorem in db.theorems() {
        let Some(number) = catalog.number(theorem) else {
            continue;
        };
        if !range.contains(&number) || db.syms[db.stmt(theorem).expr[0] as usize].name != "|-" {
            continue;
        }
        let mut stops: Vec<(usize, GoalId, Vec<u8>)> = Vec::new();
        let driven = drive_with(&catalog, theorem, |trial: &mut Trial<'_>, goal| {
            stops.push((trial.log().len(), goal, trial.save(Some(goal))));
        })
        .unwrap_or_else(|e| panic!("{}: {e:?}", db.stmt(theorem).label));
        let label = db.stmt(theorem).label.clone();
        let log = driven.trial.log();
        let hyps = driven.trial.session().hypotheses();
        let done = stops.len() - usize::from(driven.attempt.is_some());
        let what_of = |stmt| match db.stmt(stmt).kind {
            Kind::Essential => Do::Use(hyps.iter().position(|&(s, _)| s == stmt).expect("a hyp")),
            _ => Do::Aply(db.stmt(stmt).label.clone()),
        };
        let mut moves = Vec::new();
        for (j, (len, goal, _)) in stops[..done].iter().enumerate() {
            let what = match log[*len].step.act {
                Act::Apply(a) => what_of(a),
                Act::Close(h) => what_of(h),
            };
            let after = match stops.get(j + 1) {
                Some((_, _, saved)) => saved.clone(),
                None => driven.trial.save(None),
            };
            moves.push(Move {
                goal: *goal as u8,
                what,
                after,
            });
        }
        let ending = match (&driven.end, driven.attempt) {
            (_, Some(stmt)) => {
                let (text, why) = match &driven.end {
                    End::Refused { cap, .. } => (TOO_LARGE, format!("{cap:?}")),
                    End::Search { .. } => (TOO_MANY_UNKNOWNS, "Search".to_string()),
                    End::Stuck { .. } => (NOT_KNOWN, "BareUnknown".to_string()),
                    End::Unfinished(Unfinished::Rule) => (DISTINCT, "Distinct".to_string()),
                    other => panic!("{label}: a refusal ended as {other:?}"),
                };
                Ending::Refused {
                    text,
                    why,
                    tried: what_of(stmt),
                    goal: stops[done].1 as u8,
                }
            }
            (End::Finished, None) => Ending::Finished,
            (End::Unfinished(_), None) => Ending::NotValid,
            (other, None) => panic!("{label}: ended as {other:?} with no step refused"),
        };
        assert!(
            moves
                .last()
                .is_none_or(|m| m.after.len() <= 16 + 3 * LOG_STEPS),
            "{label}: the proof fits the log"
        );
        out.push(Plan {
            number,
            label,
            moves,
            ending,
        });
    }
    out
}
