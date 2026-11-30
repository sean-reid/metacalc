use super::{Act, Step, Trial};
use crate::error::Error;
use crate::search::{AUTO_BUDGET, AUTO_DEPTH, Candidate, Candidates};
use crate::session::GoalId;
use crate::term::Head;
use mcpack::mm::StmtId;

/// How Auto walks the assertions: as candidates are listed, or in database order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoOrder {
    Candidates,
    Database,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutoOutcome {
    /// The steps that close the goal, for the caller to log as one group.
    Found(Vec<Step>),
    /// The search ended inside the budget.
    Nothing,
    /// The budget ran out, or the stop hook said so.
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoRun {
    pub outcome: AutoOutcome,
    /// Assertions that passed the top-symbol test, counted before they were unified.
    pub attempts: usize,
}

struct Search<'s> {
    attempts: usize,
    halted: bool,
    order: AutoOrder,
    stop: &'s mut dyn FnMut() -> bool,
}

impl Trial<'_> {
    /// The assertions before the theorem whose conclusion fits `goal`, as a list for the screen:
    /// the goal's run of the section, then the assertions that fit every goal, up to `limit`.
    /// Barred assertions are listed. A candidate's `new_goals` are the hypotheses the step would
    /// leave open once those equal to one of the theorem's are closed.
    pub fn candidates(&mut self, goal: GoalId, limit: usize) -> Result<Candidates, Error> {
        self.session.open_goal(goal)?;
        if self.session.is_bare(goal) {
            return Ok(Candidates::Unconstrained);
        }
        let target = self.session.goals[goal as usize].term;
        let mut found = Vec::new();
        for assertion in self.order_for(goal, AutoOrder::Candidates) {
            if found.len() >= limit {
                break;
            }
            let Ok(parsed) = self.session.usable(assertion) else {
                continue;
            };
            let mark = self.session.store.mark();
            let subst = self.session.rename(assertion);
            let conclusion = self.session.build(&parsed.conclusion, &subst);
            if self.session.store.unify(target, conclusion).is_ok() {
                let hyps = self.session.hyps.clone();
                let open = parsed
                    .hyps
                    .iter()
                    .filter(|tree| {
                        let term = self.session.build(tree, &subst);
                        !hyps.iter().any(|&(_, h)| self.session.store.same(term, h))
                    })
                    .count();
                found.push(Candidate {
                    assertion,
                    new_goals: open,
                });
            }
            self.session.store.rollback(mark);
        }
        Ok(Candidates::List(found))
    }

    /// The assertions to try on `goal`, before the theorem.
    fn order_for(&self, goal: GoalId, order: AutoOrder) -> Vec<StmtId> {
        let theorem = self.session.theorem();
        match order {
            AutoOrder::Database => (0..theorem).collect(),
            AutoOrder::Candidates => {
                let term = self.session.goals[goal as usize].term;
                let top = match self.session.store.head(term) {
                    Some(Head::App(syntax)) => Some(syntax),
                    _ => None,
                };
                let (run, bare) = self.session.cat.runs(top);
                run.iter()
                    .chain(bare)
                    .copied()
                    .filter(|&a| a < theorem)
                    .collect()
            }
        }
    }

    /// Searches for steps that close `goal`, which has no unknown in it, in candidate order.
    pub fn auto(&mut self, goal: GoalId, stop: impl FnMut() -> bool) -> Result<AutoRun, Error> {
        self.auto_ordered(goal, AutoOrder::Candidates, stop)
    }

    /// Like `auto`, with the assertions walked in the order given. Hypotheses come first, then
    /// assertions, depth `AUTO_DEPTH`, at most `AUTO_BUDGET` attempts. `stop` is asked before
    /// each attempt and ends the search when it returns true. The trial is left as it was.
    pub fn auto_ordered(
        &mut self,
        goal: GoalId,
        order: AutoOrder,
        mut stop: impl FnMut() -> bool,
    ) -> Result<AutoRun, Error> {
        self.session.open_goal(goal)?;
        if self.session.is_bare(goal) {
            return Err(Error::BareUnknown);
        }
        let term = self.session.goals[goal as usize].term;
        if !self.session.store.is_ground(term) {
            return Err(Error::HasUnknowns);
        }
        let mark = self.mark();
        let mut search = Search {
            attempts: 0,
            halted: false,
            order,
            stop: &mut stop,
        };
        let found = self.solve(goal, AUTO_DEPTH, &mut search);
        let steps: Vec<Step> = self.log[mark.log..].iter().map(|l| l.step).collect();
        self.rollback(mark);
        let outcome = match (found, search.halted) {
            (true, _) => AutoOutcome::Found(steps),
            (false, true) => AutoOutcome::Stopped,
            (false, false) => AutoOutcome::Nothing,
        };
        Ok(AutoRun {
            outcome,
            attempts: search.attempts,
        })
    }

    fn solve(&mut self, goal: GoalId, depth: usize, search: &mut Search) -> bool {
        let hyps: Vec<StmtId> = self.session.hyps.iter().map(|h| h.0).collect();
        for hyp in hyps {
            let step = Step {
                goal,
                act: Act::Close(hyp),
            };
            if self.step(step, false).is_ok() {
                return true;
            }
        }
        if depth == 0 {
            return false;
        }
        let mark = self.mark();
        for assertion in self.order_for(goal, search.order) {
            let Ok(parsed) = self.session.usable(assertion) else {
                continue;
            };
            let term = self.session.goals[goal as usize].term;
            if !self.session.may_fit(term, &parsed.conclusion) {
                continue;
            }
            if search.attempts == AUTO_BUDGET || (search.stop)() {
                search.halted = true;
                return false;
            }
            search.attempts += 1;
            let step = Step {
                goal,
                act: Act::Apply(assertion),
            };
            let Ok(made) = self
                .check_barred(step)
                .and_then(|()| self.step(step, false))
            else {
                continue;
            };
            let kids: Vec<GoalId> = made.filter(|&g| self.session.is_open(g)).collect();
            let ground = kids.iter().all(|&g| {
                self.session
                    .store
                    .is_ground(self.session.goals[g as usize].term)
            });
            if ground && kids.iter().all(|&g| self.solve(g, depth - 1, search)) {
                return true;
            }
            if search.halted {
                return false;
            }
            self.rollback(mark);
        }
        false
    }
}
