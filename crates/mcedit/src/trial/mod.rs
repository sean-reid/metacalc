//! A logged editing session: the steps the user chose are the whole state, and everything else
//! is what replaying them gives. The caps are the calculator's.

mod caps;
mod find;
mod finish;
mod log;

use crate::catalog::Catalog;
use crate::error::Error;
use crate::export::Finished;
use crate::session::{Checkpoint, GoalId, Session};
use mcpack::mm::StmtId;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

pub use caps::{Cap, Counts, MAX_ASSIGNS, MAX_CONDITIONS, MAX_GOALS, MAX_HEAP, MAX_UNKNOWNS};
pub use find::{AutoOrder, AutoOutcome, AutoRun};
pub use finish::Finish;
pub use log::Saved;

/// What a step does to a goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Apply an assertion.
    Apply(StmtId),
    /// Close with one of the theorem's essential hypotheses.
    Close(StmtId),
}

/// One thing the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub goal: GoalId,
    pub act: Act,
}

/// A step as the log holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Logged {
    pub step: Step,
    /// The first step of a group, the steps of one key press.
    pub first: bool,
}

/// A point to come back to with `Trial::rollback`, held by the caller for the length of an
/// attempt.
#[derive(Clone, Copy, Debug)]
pub struct TrialMark {
    session: Checkpoint,
    log: usize,
    counts: Counts,
    finish: Finish,
}

pub struct Trial<'a> {
    session: Session<'a>,
    log: Vec<Logged>,
    counts: Counts,
    finish: Finish,
    finish_cap: usize,
    finish_on: bool,
    candidate_order: AutoOrder,
    work: usize,
    frames: usize,
    barred: HashSet<StmtId>,
}

impl<'a> Trial<'a> {
    /// Starts on `theorem`. A theorem whose own statement passes a cap is refused.
    pub fn start(catalog: Rc<Catalog<'a>>, theorem: StmtId) -> Result<Self, Error> {
        let number = catalog.number(theorem).ok_or(Error::NotATheorem)?;
        if number > usize::from(u16::MAX) {
            return Err(Error::TooLarge);
        }
        let parsed = catalog.parsed(theorem).map_err(Error::Syntax)?;
        let counts = Counts::default()
            .charge(Counts::start(&parsed))
            .map_err(Error::Cap)?;
        let session = Session::start_with(catalog, theorem, false)?;
        Ok(Trial {
            session,
            log: Vec::new(),
            counts,
            finish: Finish::default(),
            finish_cap: MAX_ASSIGNS,
            finish_on: true,
            candidate_order: AutoOrder::Candidates,
            work: 0,
            frames: 0,
            barred: HashSet::new(),
        })
    }

    /// Names the assertions no apply may use and Auto does not use. Candidates still list them.
    pub fn bar(&mut self, assertions: impl IntoIterator<Item = StmtId>) {
        self.barred = assertions.into_iter().collect();
    }

    pub fn session(&self) -> &Session<'a> {
        &self.session
    }

    pub fn catalog(&self) -> &Rc<Catalog<'a>> {
        &self.session.cat
    }

    pub fn log(&self) -> &[Logged] {
        &self.log
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// The visits the last step made before its finish, counted as `MAX_VISITS` defines them. A
    /// refused step leaves the count it had when it was refused.
    pub fn work(&self) -> usize {
        self.work
    }

    /// The most term frames the last step held at once, counted as `MAX_FRAMES` defines them.
    pub fn frames(&self) -> usize {
        self.frames
    }

    /// The goal after `after` that the screen moves to.
    pub fn following(&self, after: Option<GoalId>) -> Option<GoalId> {
        self.session.following(after)
    }

    /// No goal open, no unknown left and no distinct variable rule broken.
    pub fn finished(&self) -> bool {
        self.no_goal_open()
            && self.session.store().unbound().next().is_none()
            && self.session.status().clean()
    }

    /// Points the first goal's unknowns outside the store, as damaged state would.
    #[doc(hidden)]
    pub fn corrupt_metas(&mut self) {
        self.session.corrupt_metas();
    }

    pub fn export(&self) -> Result<Finished, Error> {
        self.session.export()
    }

    pub fn mark(&self) -> TrialMark {
        TrialMark {
            session: self.session.checkpoint(),
            log: self.log.len(),
            counts: self.counts,
            finish: self.finish,
        }
    }

    /// Back to `mark`: the steps made since are gone from the log, the session and the counts.
    pub fn rollback(&mut self, mark: TrialMark) {
        self.session.rollback(mark.session);
        self.log.truncate(mark.log);
        self.counts = mark.counts;
        self.finish = mark.finish;
    }

    fn no_goal_open(&self) -> bool {
        (0..self.session.goal_count() as GoalId).all(|g| !self.session.is_open(g))
    }

    /// Whether a step ends in the finish, which gives the unknowns left a variable when no goal
    /// is open. On by default.
    #[doc(hidden)]
    pub fn set_finish(&mut self, on: bool) {
        self.finish_on = on;
    }

    /// Applies `assertion` to `goal` as a group of one step and gives the goals it made. The order
    /// in which refusals are checked is the one `attempt` states.
    pub fn apply(&mut self, goal: GoalId, assertion: StmtId) -> Result<Range<GoalId>, Error> {
        let step = Step {
            goal,
            act: Act::Apply(assertion),
        };
        self.check_barred(step)?;
        self.step(step, true)
    }

    /// Closes `goal` with the hypothesis `hyp` as a group of one step.
    pub fn close(&mut self, goal: GoalId, hyp: StmtId) -> Result<(), Error> {
        let step = Step {
            goal,
            act: Act::Close(hyp),
        };
        self.step(step, true).map(drop)
    }

    /// Does `steps` as one group, as Auto's found steps are done. If one is refused, none is made.
    pub fn group(&mut self, steps: &[Step]) -> Result<(), Error> {
        let mark = self.mark();
        for (i, &step) in steps.iter().enumerate() {
            let done = self
                .check_barred(step)
                .and_then(|()| self.step(step, i == 0));
            if let Err(e) = done {
                self.rollback(mark);
                return Err(e);
            }
        }
        Ok(())
    }

    /// Drops the last group and replays the rest on a fresh session. Gives the goal the group
    /// started on.
    pub fn undo(&mut self) -> Result<GoalId, Error> {
        let at = self
            .log
            .iter()
            .rposition(|l| l.first)
            .ok_or(Error::NothingToUndo)?;
        let goal = self.log[at].step.goal;
        let mut fresh = Trial::start(self.session.cat.clone(), self.session.theorem())?;
        fresh.barred.clone_from(&self.barred);
        fresh.finish_cap = self.finish_cap;
        fresh.finish_on = self.finish_on;
        fresh.candidate_order = self.candidate_order;
        fresh.replay(&self.log[..at]).map_err(|(_, e)| e)?;
        *self = fresh;
        Ok(goal)
    }

    fn check_barred(&self, step: Step) -> Result<(), Error> {
        match step.act {
            Act::Apply(a) if self.barred.contains(&a) => Err(Error::Barred),
            _ => Ok(()),
        }
    }

    /// Replays `log` through `step`; the error carries the position of the step refused.
    pub(crate) fn replay(&mut self, log: &[Logged]) -> Result<(), (usize, Error)> {
        for (i, l) in log.iter().enumerate() {
            self.step(l.step, l.first).map_err(|e| (i, e))?;
        }
        Ok(())
    }

    /// The one function that does a step, for the user, for Auto and for replay. A refused step
    /// changes nothing.
    fn step(&mut self, step: Step, first: bool) -> Result<Range<GoalId>, Error> {
        let mark = self.mark();
        match self.attempt(step) {
            Ok(made) => {
                self.log.push(Logged { step, first });
                Ok(made)
            }
            Err(e) => {
                self.rollback(mark);
                Err(e)
            }
        }
    }

    /// Decides a step. When it breaks several rules the first of these answers, in this order:
    /// an assertion the caller barred (`apply` and `group`, and Auto, check it before they get
    /// here; a replay does not), a goal that does not exist, a goal that is not open, an
    /// assertion that is not usable here (not an assertion of the provable typecode, not before
    /// the theorem, its syntax unread), a number past 3FFFh, a goal that is a bare unknown, the
    /// caps (goals, then unknowns, then heap, then stored conditions), unification with the
    /// goal, a distinct variable rule, and last, when no goal is left open, the finish passing
    /// its cap of assigns. The two work caps, 32 frames and `MAX_VISITS` visits, are met in
    /// whichever of unification, the condition check or the closing of goals equal to a
    /// hypothesis reaches them first, and refuse with `TooLarge`. Closing a goal is checked as
    /// goal, hypothesis, unification, distinct variable rule: it has no caps and may close a bare
    /// unknown.
    fn attempt(&mut self, step: Step) -> Result<Range<GoalId>, Error> {
        self.session.store.meter();
        let made = self.decide(step);
        self.session.store.unmeter();
        self.work = self.session.store.visits();
        self.frames = self.session.store.frames();
        let made = made?;
        self.finish = Finish::default();
        if self.finish_on && self.no_goal_open() {
            self.bind_unknowns()?;
        }
        Ok(made)
    }

    fn decide(&mut self, step: Step) -> Result<Range<GoalId>, Error> {
        let Step { goal, act } = step;
        self.session.open_goal(goal)?;
        let made = match act {
            Act::Apply(assertion) => {
                let parsed = self.session.usable(assertion)?;
                let number = self
                    .session
                    .cat
                    .number(assertion)
                    .ok_or(Error::NotAnAssertion)?;
                if number > 0x3fff {
                    return Err(Error::TooLarge);
                }
                if self.session.is_bare(goal) {
                    return Err(Error::BareUnknown);
                }
                let cost = Counts::apply(self.session.db(), assertion, &parsed);
                let counts = self.counts.charge(cost).map_err(Error::Cap)?;
                let outcome = self.session.apply(goal, assertion)?;
                if !outcome.violations.is_empty() {
                    return Err(Error::Distinct(outcome.violations));
                }
                self.close_equal(outcome.goals.clone());
                if self.session.store.over() {
                    return Err(Error::TooLarge);
                }
                self.counts = counts;
                outcome.goals
            }
            Act::Close(hyp) => {
                let outcome = self.session.close(goal, hyp)?;
                if !outcome.violations.is_empty() {
                    return Err(Error::Distinct(outcome.violations));
                }
                0..0
            }
        };
        Ok(made)
    }

    /// Closes each goal of `made` that equals a hypothesis of the theorem, the first in the
    /// theorem's order. A goal that still holds an unknown is left open.
    fn close_equal(&mut self, made: Range<GoalId>) {
        let hyps = self.session.hyps.clone();
        for goal in made {
            let term = self.session.goals[goal as usize].term;
            let same = hyps
                .iter()
                .find(|&&(_, hyp)| self.session.store.same(term, hyp));
            if let Some(&(hyp, _)) = same {
                self.session.close_same(goal, hyp);
            }
        }
    }
}
