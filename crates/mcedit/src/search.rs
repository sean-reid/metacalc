use crate::session::Session;
use crate::term::{Head, Store, TermId};
use mcpack::mm::{Database, Kind, StmtId, Tree};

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

/// Whether `conclusion` could unify with `goal`, by shape alone. Both are read in preorder with
/// bound unknowns followed. Two syntax nodes must be the same syntax axiom and then their
/// children are compared in order; a variable of the assertion matches any subterm of the goal;
/// an unbound unknown of the goal matches any subtree of the assertion; a variable of the theorem
/// in the goal matches only a variable of the assertion. A repeated variable is not required to
/// get the same term, nothing is checked for occurrence, and typecodes are not compared.
pub fn fits(store: &Store, db: &Database, goal: TermId, conclusion: &Tree) -> bool {
    if db.stmt(conclusion.stmt).kind == Kind::Float {
        return store.head(goal).is_some();
    }
    match store.head(goal) {
        Some(Head::Meta(_)) => true,
        Some(Head::App(syntax)) => {
            syntax == conclusion.stmt
                && store.children(goal).len() == conclusion.children.len()
                && store
                    .children(goal)
                    .iter()
                    .zip(&conclusion.children)
                    .all(|(&kid, tree)| fits(store, db, kid, tree))
        }
        Some(Head::Var(_)) | None => false,
    }
}
