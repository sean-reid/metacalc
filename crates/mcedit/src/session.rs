use crate::catalog::Catalog;
use crate::dv::{DvCond, Report, Violation};
use crate::error::Error;
use crate::term::{Head, Mark, MetaId, Peak, Store, TermId};
use crate::vars::Vars;
use mcpack::mm::{Database, Kind, ProofError, StmtId, Sym, Tree};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

pub type GoalId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoalState {
    Open,
    /// Closed by an assertion. Its mandatory floating hypotheses stand for the metavariables from `metas`
    /// on, and its essential hypotheses became the goals from `first` on.
    Applied {
        assertion: StmtId,
        metas: MetaId,
        first: GoalId,
    },
    Closed {
        hyp: StmtId,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub term: TermId,
    pub state: GoalState,
}

/// One user operation. A session is its list of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Apply { goal: GoalId, assertion: StmtId },
    Close { goal: GoalId, hyp: StmtId },
    Assign { meta: MetaId, var: Sym },
    Refine { meta: MetaId, syntax: StmtId },
}

/// What an operation changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub goals: Range<GoalId>,
    pub metas: Range<MetaId>,
    /// The violations of the conditions this operation left broken that were not broken before it.
    pub violations: Vec<Violation>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// Open goals in tree order.
    pub open: Vec<GoalId>,
    pub metas: Vec<MetaId>,
    pub violations: Vec<Violation>,
    /// Pairs the session added for dummy variables.
    pub added_dv: Vec<(Sym, Sym)>,
    /// The proof could not be walked for its disjoint pairs; the violations are incomplete.
    pub corrupt: bool,
}

impl Status {
    /// No violation and a proof that could be checked.
    pub fn clean(&self) -> bool {
        self.violations.is_empty() && !self.corrupt
    }
}

/// Sizes of the structures a session holds, in entries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    pub terms: Peak,
    pub goals: usize,
    pub conditions: usize,
    pub ops: usize,
}

/// A point a session can be taken back to, held by the caller for as long as it needs it. It
/// is only good for the session that gave it and while nothing before it is taken back.
#[derive(Clone, Copy, Debug)]
pub struct Checkpoint {
    pub(crate) mark: Mark,
    pub(crate) metas: MetaId,
    pub(crate) goals: u32,
    pub(crate) conditions: u32,
    pub(crate) done: usize,
    pub(crate) ops: usize,
}

pub struct Session<'a> {
    pub(crate) cat: Rc<Catalog<'a>>,
    pub(crate) theorem: StmtId,
    pub(crate) provable: Sym,
    pub(crate) open_dv: bool,
    pub(crate) check_bounds: bool,
    pub(crate) vars: Vars,
    pub(crate) store: Store<'a>,
    pub(crate) hyps: Vec<(StmtId, TermId)>,
    pub(crate) goals: Vec<Goal>,
    pub(crate) dvs: Vec<DvCond>,
    /// Which stored conditions a step found ground and held, and the order they were found in.
    pub(crate) done: Vec<bool>,
    pub(crate) done_trail: Vec<u32>,
    pub(crate) scope_dv: Vec<(Sym, Sym)>,
    pub(crate) ops: Vec<Op>,
    pub(crate) peak: Sizes,
    pub(crate) walks: Cell<usize>,
    pub(crate) visits: Cell<usize>,
    pub(crate) work: Cell<usize>,
}

impl<'a> Session<'a> {
    /// Starts a session that shares the parsed assertions of `catalog` with others.
    ///
    /// A theorem without a usable proof may get the pairs a dummy variable needs added; any other
    /// theorem keeps to the pairs it declares.
    pub fn start_in(catalog: Rc<Catalog<'a>>, theorem: StmtId) -> Result<Self, Error> {
        Self::start_with(catalog, theorem, true)
    }

    /// As `start_in`; with `check_bounds` false the term bounds of `in_bounds` are not checked,
    /// here or at any later operation, and the caller meters the store instead.
    pub(crate) fn start_with(
        catalog: Rc<Catalog<'a>>,
        theorem: StmtId,
        check_bounds: bool,
    ) -> Result<Self, Error> {
        let db = catalog.db;
        let stmt = db.stmts.get(theorem as usize).ok_or(Error::NotATheorem)?;
        if stmt.kind != Kind::Theorem {
            return Err(Error::NotATheorem);
        }
        let parsed = catalog.parsed(theorem).map_err(Error::Syntax)?;
        let open_dv = match &stmt.proof {
            Some(Ok(_)) => false,
            Some(Err(ProofError::NotATheorem)) | None => return Err(Error::NotATheorem),
            Some(Err(_)) => true,
        };
        let vars = Vars::new(db, theorem);
        let store = Store::new(db, vars.types());
        let mut session = Session {
            cat: catalog,
            theorem,
            provable: stmt.expr[0],
            open_dv,
            check_bounds,
            vars,
            store,
            hyps: Vec::new(),
            goals: Vec::new(),
            dvs: Vec::new(),
            done: Vec::new(),
            done_trail: Vec::new(),
            scope_dv: stmt.scope_dv.clone(),
            ops: Vec::new(),
            peak: Sizes::default(),
            walks: Cell::new(0),
            visits: Cell::new(0),
            work: Cell::new(0),
        };
        let essentials = stmt
            .frame
            .hyps
            .iter()
            .filter(|&&h| db.stmt(h).kind == Kind::Essential);
        for (&hyp, tree) in essentials.zip(&parsed.hyps) {
            let term = session.build(tree, &[]);
            session.hyps.push((hyp, term));
        }
        let term = session.build(&parsed.conclusion, &[]);
        session.goals.push(Goal {
            term,
            state: GoalState::Open,
        });
        if check_bounds
            && (!session.in_bounds() || !session.hyps.iter().all(|h| session.store.in_bounds(h.1)))
        {
            return Err(Error::TooLarge);
        }
        session.note_peak();
        Ok(session)
    }

    /// Lets the session add the disjoint pairs a dummy variable needs, or stops it.
    pub fn allow_new_disjoint(&mut self, allow: bool) {
        self.open_dv = allow;
    }

    pub fn db(&self) -> &'a Database {
        self.cat.db
    }

    pub fn theorem(&self) -> StmtId {
        self.theorem
    }

    /// The theorem's essential hypotheses with the terms they stand for.
    pub fn hypotheses(&self) -> &[(StmtId, TermId)] {
        &self.hyps
    }

    pub fn vars(&self) -> &Vars {
        &self.vars
    }

    pub fn store(&self) -> &Store<'a> {
        &self.store
    }

    pub fn goal(&self, goal: GoalId) -> Option<&Goal> {
        self.goals.get(goal as usize)
    }

    pub fn goal_count(&self) -> usize {
        self.goals.len()
    }

    /// The goals an applied goal produced, none for a goal that is not applied or does not exist.
    /// Goal ids are invalidated by `rollback`.
    pub fn children(&self, goal: GoalId) -> Range<GoalId> {
        match self.goals.get(goal as usize).map(|g| g.state) {
            Some(GoalState::Applied {
                assertion, first, ..
            }) => first..first + self.essential_count(assertion) as GoalId,
            _ => 0..0,
        }
    }

    pub fn show(&self, term: TermId) -> Option<String> {
        self.store.show(term)
    }

    /// The goal as a provable statement in Metamath notation.
    pub fn show_goal(&self, goal: GoalId) -> Option<String> {
        let name = &self.db().syms[self.provable as usize].name;
        let term = self.goals.get(goal as usize)?.term;
        Some(format!("{name} {}", self.store.show(term)?))
    }

    /// The operations in force, oldest first.
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    pub fn sizes(&self) -> Sizes {
        Sizes {
            terms: self.store.len(),
            goals: self.goals.len(),
            conditions: self.dvs.len(),
            ops: self.ops.len(),
        }
    }

    /// The high-water marks since the session started, rolled-back attempts included.
    pub fn peak(&self) -> Sizes {
        let mut peak = self.peak;
        peak.terms = self.store.peak();
        peak
    }

    /// How many times the proof was walked for syntax-axiom pairs, how many terms those walks
    /// visited, and the units of work they and the condition checks did.
    #[doc(hidden)]
    pub fn syntax_walk_stats(&self) -> (usize, usize, usize) {
        (self.walks.get(), self.visits.get(), self.work.get())
    }

    /// Points the first goal's metavariables outside the store, as damaged state would.
    #[doc(hidden)]
    pub fn corrupt_metas(&mut self) {
        if let Some(Goal {
            state: GoalState::Applied { metas, .. },
            ..
        }) = self.goals.first_mut()
        {
            *metas = u32::MAX / 2;
        }
    }

    /// The state of the proof. When the walk behind the report fails, the stored pairs alone
    /// stand in and `corrupt` is set, so the proof does not read as clean.
    pub fn status(&self) -> Status {
        match self.dv_report() {
            Ok(report) => self.status_of(&report),
            Err(_) => Status {
                corrupt: true,
                ..self.status_of(&self.stored_report())
            },
        }
    }

    pub(crate) fn status_of(&self, report: &Report) -> Status {
        let mut open = Vec::new();
        let mut pending = vec![0 as GoalId];
        while let Some(goal) = pending.pop() {
            match self.goals[goal as usize].state {
                GoalState::Open => open.push(goal),
                GoalState::Applied { .. } => pending.extend(self.children(goal).rev()),
                GoalState::Closed { .. } => {}
            }
        }
        Status {
            open,
            metas: self.store.unbound().collect(),
            violations: report.violations.clone(),
            added_dv: report.added.clone(),
            corrupt: false,
        }
    }

    pub(crate) fn essential_count(&self, assertion: StmtId) -> usize {
        essential_count(self.db(), assertion)
    }

    /// Builds a term from a syntax tree; a variable in `subst` becomes its term and any other stays a variable.
    pub(crate) fn build(&mut self, tree: &Tree, subst: &[(Sym, TermId)]) -> TermId {
        let stmt = self.db().stmt(tree.stmt);
        if stmt.kind == Kind::Float {
            let var = stmt.expr[1];
            return match subst.iter().find(|p| p.0 == var) {
                Some(&(_, term)) => term,
                None => self.store.var(var),
            };
        }
        let kids: Vec<TermId> = tree.children.iter().map(|c| self.build(c, subst)).collect();
        self.store.app(tree.stmt, &kids)
    }

    /// Whether every goal is within the term bounds.
    pub(crate) fn in_bounds(&self) -> bool {
        self.goals.iter().all(|g| self.store.in_bounds(g.term))
    }

    pub(crate) fn note_peak(&mut self) {
        self.peak.goals = self.peak.goals.max(self.goals.len());
        self.peak.conditions = self.peak.conditions.max(self.dvs.len());
        self.peak.ops = self.peak.ops.max(self.ops.len());
    }

    /// The state to come back to with `rollback`.
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            mark: self.store.mark(),
            metas: self.store.meta_count() as MetaId,
            goals: self.goals.len() as u32,
            conditions: self.dvs.len() as u32,
            done: self.done_trail.len(),
            ops: self.ops.len(),
        }
    }

    /// Back to `checkpoint`: the operations made since are dropped, their goals and
    /// metavariables with them, and the goals they closed are open again.
    pub fn rollback(&mut self, checkpoint: Checkpoint) {
        for op in self.ops.split_off(checkpoint.ops) {
            if let Op::Apply { goal, .. } | Op::Close { goal, .. } = op
                && goal < checkpoint.goals
            {
                self.goals[goal as usize].state = GoalState::Open;
            }
        }
        self.store.rollback(checkpoint.mark);
        self.goals.truncate(checkpoint.goals as usize);
        self.dvs.truncate(checkpoint.conditions as usize);
        for at in self.done_trail.drain(checkpoint.done..) {
            if let Some(flag) = self.done.get_mut(at as usize) {
                *flag = false;
            }
        }
        self.done.truncate(checkpoint.conditions as usize);
    }

    /// The goals in tree order with their depth.
    pub fn tree_order(&self) -> Vec<(GoalId, usize)> {
        let mut out = Vec::new();
        let mut stack = vec![(0 as GoalId, 0usize)];
        while let Some((goal, depth)) = stack.pop() {
            out.push((goal, depth));
            stack.extend(self.children(goal).rev().map(|k| (k, depth + 1)));
        }
        out
    }

    /// Which stored conditions a step has found ground and held, oldest first.
    #[doc(hidden)]
    pub fn conditions_done(&self) -> Vec<bool> {
        (0..self.dvs.len())
            .map(|at| self.done.get(at) == Some(&true))
            .collect()
    }

    /// The terms of each stored distinct variable condition, oldest first.
    #[doc(hidden)]
    pub fn condition_terms(&self) -> Vec<(TermId, TermId)> {
        self.dvs.iter().map(|c| (c.a, c.b)).collect()
    }

    pub fn is_open(&self, goal: GoalId) -> bool {
        self.goal(goal)
            .is_some_and(|g| matches!(g.state, GoalState::Open))
    }

    /// Whether the goal is a bare metavariable, which nothing can be applied to yet.
    pub fn is_bare(&self, goal: GoalId) -> bool {
        self.goal(goal)
            .is_some_and(|g| matches!(self.store.head(g.term), Some(Head::Meta(_))))
    }

    /// The open goal that follows `after` in tree order, wrapping at the end. A goal that is
    /// still a bare metavariable waits behind the others.
    pub fn following(&self, after: Option<GoalId>) -> Option<GoalId> {
        let order = self.tree_order();
        let at = after.and_then(|a| order.iter().position(|o| o.0 == a));
        let (tail, head) = match at {
            Some(at) => (&order[at + 1..], &order[..=at]),
            None => (&order[..], &order[..0]),
        };
        let open: Vec<GoalId> = tail
            .iter()
            .chain(head)
            .map(|o| o.0)
            .filter(|&g| self.is_open(g))
            .collect();
        open.iter()
            .copied()
            .find(|&g| !self.is_bare(g))
            .or(open.first().copied())
    }
}

fn essential_count(db: &Database, assertion: StmtId) -> usize {
    db.stmt(assertion)
        .frame
        .hyps
        .iter()
        .filter(|&&h| db.stmt(h).kind == Kind::Essential)
        .count()
}
