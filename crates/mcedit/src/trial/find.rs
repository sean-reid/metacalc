use super::{Act, Counts, Step, Trial};
use crate::error::Error;
use crate::search::{AUTO_BUDGET, AUTO_DEPTH, Candidate, Candidates, fits};
use crate::session::GoalId;
use crate::term::{Head, TermId};
use mcpack::mm::{Parsed, StmtId, Sym};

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
    /// The assertions before the theorem that the calculator would list for `goal`, up to
    /// `limit`, in section order or in database order as `set_candidate_order` says. Each is
    /// tried by a dry apply that makes the checks of `attempt` in its order, except the distinct
    /// variable rules, and rolls everything back. An assertion whose apply would pass a cap is
    /// listed when its conclusion passes `fits`, with a `new_goals` of every hypothesis; one
    /// whose unification, or equality tests against the theorem's hypotheses, pass the visits or
    /// frames cap is not listed; any other is listed when its conclusion unifies, with the
    /// hypotheses left once those equal to one of the theorem's are closed. Barred assertions
    /// are listed.
    pub fn candidates(&mut self, goal: GoalId, limit: usize) -> Result<Candidates, Error> {
        self.listing(goal, limit, true)
    }

    /// The list `candidates` gave before the dry step: every assertion whose conclusion unifies,
    /// whatever the caps say.
    #[doc(hidden)]
    pub fn unifying_candidates(&mut self, goal: GoalId, limit: usize) -> Result<Candidates, Error> {
        self.listing(goal, limit, false)
    }

    /// Lists candidates in database order instead of section order.
    #[doc(hidden)]
    pub fn set_candidate_order(&mut self, order: AutoOrder) {
        self.candidate_order = order;
    }

    fn listing(&mut self, goal: GoalId, limit: usize, dry: bool) -> Result<Candidates, Error> {
        self.session.open_goal(goal)?;
        if self.session.is_bare(goal) {
            return Ok(Candidates::Unconstrained);
        }
        let target = self.session.goals[goal as usize].term;
        let mut found = Vec::new();
        for assertion in self.order_for(goal, self.candidate_order) {
            if found.len() >= limit {
                break;
            }
            let Ok(parsed) = self.session.usable(assertion) else {
                continue;
            };
            if let Some(new_goals) = self.probe(target, assertion, &parsed, dry) {
                found.push(Candidate {
                    assertion,
                    new_goals,
                });
            }
        }
        Ok(Candidates::List(found))
    }

    /// The goals `assertion` would leave open on `target`, none when it is not a candidate. The
    /// session is as it was after.
    fn probe(
        &mut self,
        target: TermId,
        assertion: StmtId,
        parsed: &Parsed,
        dry: bool,
    ) -> Option<usize> {
        if dry {
            let cost = Counts::apply(self.session.db(), assertion, parsed);
            if self.counts.charge(cost).is_err() {
                let store = &self.session.store;
                return fits(store, self.session.db(), target, &parsed.conclusion)
                    .then_some(parsed.hyps.len());
            }
            self.session.store.meter();
        }
        let mark = self.session.store.mark();
        let subst = self.session.rename(assertion);
        let conclusion = self.session.build(&parsed.conclusion, &subst);
        let open = self
            .session
            .store
            .unify(target, conclusion)
            .is_ok()
            .then(|| self.open_hyps(parsed, &subst));
        if dry {
            self.session.store.unmeter();
        }
        let over = dry && self.session.store.over();
        self.session.store.rollback(mark);
        open.filter(|_| !over)
    }

    /// The essential hypotheses of an assertion renamed by `subst` that equal none of the
    /// theorem's.
    fn open_hyps(&mut self, parsed: &Parsed, subst: &[(Sym, TermId)]) -> usize {
        let hyps = self.session.hyps.clone();
        parsed
            .hyps
            .iter()
            .filter(|tree| {
                let term = self.session.build(tree, subst);
                !hyps.iter().any(|&(_, h)| self.session.store.same(term, h))
            })
            .count()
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
