//! What the calculator holds of one assertion's statements.

use crate::expr::Expr;
use crate::fold::is_unknown;

/// Statements of an assertion: its essential hypotheses and its conclusion.
pub const MAX_STATEMENTS: usize = 32;
/// Tokens of all an assertion's statements together, each with its typecode.
pub const MAX_TOKENS: usize = 768;
/// Subexpressions of all an assertion's statements together.
pub const MAX_NODES: usize = 384;
/// Tokens of one statement, with its typecode; a library stores a statement's length in one byte.
pub const MAX_STATEMENT_TOKENS: usize = 255;
/// Subexpressions of one statement.
pub const MAX_STATEMENT_NODES: usize = 255;
/// Distinct goals of one theorem's proof tree, a goal a proof reuses counting once.
pub const MAX_GOALS: usize = 255;
/// Subgoals of one goal.
pub const MAX_SUBGOALS: usize = 31;
/// Subgoals of all the distinct goals together.
pub const MAX_LINKS: usize = 360;
/// Nodes of a proof tree, a goal counting once for each use.
pub const MAX_PROOF_NODES: u64 = 16_777_215;
/// Entries of a stored proof's reference list, dummy variables included.
pub const MAX_REFS: usize = 192;
/// Entries on the stack of a stored proof at once.
pub const MAX_STACK_ENTRIES: usize = 256;
/// Save markers of a stored proof the goal walk reads; the kernel checks up to 512.
pub const MAX_SAVED_STEPS: usize = 256;
/// Hypotheses of a theorem whose proof the goal walk reads, floats included.
pub const MAX_THEOREM_HYPOTHESES: usize = 112;

/// Bytes of a term the calculator's proving screen draws, as the engine writes it: a byte for each node, a variable of the
/// theorem included, and two for an unbound unknown.
pub const MAX_TERM_BYTES: usize = 192;

/// The bytes of `expr` as the engine writes its term.
pub fn term_bytes(expr: &Expr) -> usize {
    expr.len() + expr.tokens().into_iter().filter(|t| is_unknown(t)).count()
}

/// Whether the proving screen draws `expr` as a statement, and not as an ellipsis alone: it is inside the caps of one
/// statement and its term fits the engine's room.
pub fn drawable(expr: &Expr) -> bool {
    statement_within(expr) && term_bytes(expr) <= MAX_TERM_BYTES
}

/// Whether one statement is inside the per-statement caps.
pub fn statement_within(expr: &Expr) -> bool {
    expr.tokens().len() <= MAX_STATEMENT_TOKENS && expr.len() <= MAX_STATEMENT_NODES
}

/// Whether an assertion's statements, hypotheses first and the conclusion last, are inside every
/// cap.
pub fn within(statements: &[&Expr]) -> bool {
    let tokens: usize = statements.iter().map(|e| e.tokens().len()).sum();
    let nodes: usize = statements.iter().map(|e| e.len()).sum();
    statements.len() <= MAX_STATEMENTS
        && tokens <= MAX_TOKENS
        && nodes <= MAX_NODES
        && statements.iter().all(|e| statement_within(e))
}

/// How many of `subgoals`, in order, a view of `goal` takes: a subgoal is while the goal and the
/// subgoals taken before it are inside every cap. The first one that is not, and every one after
/// it, is left out, whatever its own size. A goal past the cap of one statement is not held, so the
/// subgoals are taken by the caps alone.
pub fn subgoals_within(goal: &Expr, subgoals: &[Expr]) -> usize {
    let mut taken = if statement_within(goal) {
        vec![goal]
    } else {
        Vec::new()
    };
    let held = taken.len();
    for subgoal in subgoals {
        taken.push(subgoal);
        if !within(&taken) {
            return taken.len() - held - 1;
        }
    }
    subgoals.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Shape;

    fn flat(tokens: usize) -> Expr {
        let tokens: Vec<String> = vec!["zz".to_string(); tokens - 1];
        Expr::flat(vec!["|-".to_string()], &tokens)
    }

    #[test]
    fn a_statement_is_inside_at_255_tokens_and_outside_at_256() {
        assert!(statement_within(&flat(255)));
        assert!(!statement_within(&flat(256)));
        assert!(within(&[&flat(255)]));
        assert!(!within(&[&flat(256)]));
    }

    /// A statement of `nodes` subexpressions: a root over pairs of one-token leaves, and `extra`
    /// more leaves when the count does not divide.
    fn nodal(nodes: usize) -> Expr {
        let pairs = (nodes - 1) / 3;
        let extra = (nodes - 1) % 3;
        let pair = Shape::node(vec![Shape::leaf("x"), Shape::leaf("y")]);
        let mut parts = vec![pair; pairs];
        parts.extend(vec![Shape::leaf("z"); extra]);
        Expr::build(vec!["|-".to_string()], &Shape::node(parts))
    }

    #[test]
    fn a_goal_of_255_tokens_is_held_and_one_of_256_is_not() {
        let subgoals = [flat(255), flat(255), flat(255)];
        assert_eq!(subgoals_within(&flat(255), &subgoals), 2);
        assert_eq!(subgoals_within(&flat(256), &subgoals), 3);
    }

    #[test]
    fn a_goal_of_255_nodes_is_held_and_one_of_256_is_not() {
        let (at, over) = (nodal(255), nodal(256));
        assert_eq!((at.len(), over.len()), (255, 256));
        assert!(statement_within(&at) && !statement_within(&over));
        let subgoals = [nodal(100), nodal(100), nodal(100), nodal(100)];
        assert_eq!(subgoals_within(&at, &subgoals), 1);
        assert_eq!(subgoals_within(&over, &subgoals), 3);
    }
}
