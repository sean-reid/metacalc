use crate::session::Session;
use crate::term::{Head, TermId};
use mcpack::mm::{Kind, StmtId, Tree};

/// Applications of assertions `auto` may nest.
pub const AUTO_DEPTH: usize = 2;
/// Assertions `auto` tries before it gives up.
pub const AUTO_BUDGET: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub assertion: StmtId,
    /// The goals applying it would leave.
    pub new_goals: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Candidates {
    /// The goal is a bare metavariable and every assertion fits it.
    Unconstrained,
    /// Assertions before the theorem whose conclusion unifies with the goal.
    List(Vec<Candidate>),
}

impl Session<'_> {
    pub(crate) fn may_fit(&self, goal: TermId, tree: &Tree) -> bool {
        if self.db().stmt(tree.stmt).kind == Kind::Float {
            return true;
        }
        match self.store.head(goal) {
            Some(Head::App(syntax)) => syntax == tree.stmt,
            Some(Head::Var(_)) => false,
            _ => true,
        }
    }
}
