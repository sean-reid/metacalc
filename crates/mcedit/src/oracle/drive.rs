use super::prooftree::{ProofNode, proof_tree};
use super::replay::Failure;
use crate::catalog::Catalog;
use crate::error::Error;
use crate::session::{GoalId, GoalState};
use crate::trial::{Cap, Counts, Finish, Trial};
use mcpack::mm::{Kind, StmtId};
use std::collections::HashMap;
use std::rc::Rc;

/// How a driven proof ended.
#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// No goal open, no unknown left and no rule broken.
    Finished,
    /// A step would pass a cap; `step` counts the steps made before it.
    Refused { cap: Cap, step: usize },
    /// The finish after step `step` would pass its cap of assigns.
    Search { step: usize },
    /// Only bare unknowns are open and the proof applies an assertion to one.
    Stuck { step: usize, goal: GoalId },
    /// Every goal is closed but the proof is not finished.
    Unfinished(Unfinished),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unfinished {
    /// Unknowns that no variable fits.
    Unknowns(usize),
    /// A step broke a distinct variable rule, or the finished proof does.
    Rule,
}

/// A theorem's own proof driven through a trial, the oracle for the calculator's engine.
pub struct Driven<'a> {
    /// The trial as the steps left it; its log is the steps taken.
    pub trial: Trial<'a>,
    /// The counts after each step of the log.
    pub counts: Vec<Counts>,
    /// The finish the last step ran.
    pub finish: Finish,
    pub end: End,
    /// Goals a step closed by itself where the library's proof closes them with the very
    /// hypothesis the trial used, and where it does not: another equal hypothesis, or an
    /// assertion.
    pub closed_by_hypothesis: usize,
    pub closed_otherwise: usize,
    /// The assertion or hypothesis of the step the driver stopped on, when `end` is a refusal of
    /// that step; none when the proof was driven to its end.
    pub attempt: Option<StmtId>,
}

/// Replays the proof the reference check accepts for `theorem` through a trial, taking the goals
/// in the order the screen offers them. A goal a step closed by itself is skipped.
pub fn drive<'a>(catalog: &Rc<Catalog<'a>>, theorem: StmtId) -> Result<Driven<'a>, Failure> {
    drive_with(catalog, theorem, |_, _| {})
}

/// Like `drive`, and `before` sees the trial and the goal on screen before each step. It must
/// leave the trial as it found it.
pub fn drive_with<'a>(
    catalog: &Rc<Catalog<'a>>,
    theorem: StmtId,
    mut before: impl FnMut(&mut Trial<'a>, GoalId),
) -> Result<Driven<'a>, Failure> {
    let db = catalog.db;
    let root = proof_tree(db, theorem).map_err(Failure::Original)?;
    let mut trial = Trial::start(catalog.clone(), theorem).map_err(Failure::Session)?;
    let mut todo: HashMap<GoalId, Rc<ProofNode>> = HashMap::from([(0, root)]);
    let mut counts = Vec::new();
    let mut end = End::Finished;
    let (mut closed_by_hypothesis, mut closed_otherwise) = (0, 0);
    let mut after = None;
    let mut attempt = None;
    while let Some(goal) = trial.following(after) {
        before(&mut trial, goal);
        let node = todo
            .remove(&goal)
            .ok_or(Failure::Session(Error::NoSuchGoal))?;
        let step = counts.len();
        let done = if db.stmt(node.label).kind == Kind::Essential {
            trial.close(goal, node.label).map(|()| 0..0)
        } else {
            trial.apply(goal, node.label)
        };
        let made = match done {
            Ok(made) => made,
            Err(Error::Cap(cap)) => {
                attempt = Some(node.label);
                end = End::Refused { cap, step };
                break;
            }
            Err(Error::Search) => {
                attempt = Some(node.label);
                end = End::Search { step };
                break;
            }
            Err(Error::BareUnknown) => {
                attempt = Some(node.label);
                end = End::Stuck { step, goal };
                break;
            }
            Err(Error::Distinct(_)) => {
                attempt = Some(node.label);
                end = End::Unfinished(Unfinished::Rule);
                break;
            }
            Err(e) => return Err(Failure::Session(e)),
        };
        for (child, sub) in made.zip(&node.children) {
            match trial.session().goal(child).map(|g| g.state) {
                Some(GoalState::Open) => {
                    todo.insert(child, sub.clone());
                }
                Some(GoalState::Closed { hyp }) if hyp == sub.label => closed_by_hypothesis += 1,
                _ => closed_otherwise += 1,
            }
        }
        counts.push(trial.counts());
        after = Some(goal);
    }
    if end == End::Finished && !trial.finished() {
        end = End::Unfinished(match trial.session().store().unbound().count() {
            0 => Unfinished::Rule,
            n => Unfinished::Unknowns(n),
        });
    }
    Ok(Driven {
        finish: trial.finish(),
        trial,
        counts,
        end,
        closed_by_hypothesis,
        closed_otherwise,
        attempt,
    })
}
