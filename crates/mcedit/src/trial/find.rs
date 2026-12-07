use super::{Counts, Trial};
use crate::error::Error;
use crate::search::{Candidate, Candidates, fits};
use crate::session::GoalId;
use crate::term::{Head, TermId};
use mcpack::mm::{Parsed, StmtId, Sym};

impl Trial<'_> {
    /// The assertions before the theorem that the calculator would list for `goal`, up to
    /// `limit`, in section order. Each is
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

    fn listing(&mut self, goal: GoalId, limit: usize, dry: bool) -> Result<Candidates, Error> {
        self.session.open_goal(goal)?;
        if self.session.is_bare(goal) {
            return Ok(Candidates::Unconstrained);
        }
        let target = self.session.goals[goal as usize].term;
        let mut found = Vec::new();
        for assertion in self.order_for(goal) {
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
    fn order_for(&self, goal: GoalId) -> Vec<StmtId> {
        let theorem = self.session.theorem();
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
