use crate::dv::Violation;
use crate::term::Clash;
use crate::trial::{Cap, Saved};
use mcpack::mm::SyntaxError;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The statement is not a theorem with a provable conclusion the grammar reads.
    NotATheorem,
    Syntax(SyntaxError),
    NoSuchGoal,
    GoalNotOpen,
    /// The statement is not an axiom or theorem of the provable typecode.
    NotAnAssertion,
    /// The assertion does not come before the theorem being proved.
    Forward,
    NotAHypothesis,
    Unify(Clash),
    NoSuchMeta,
    AlreadyBound,
    /// The variable is not declared for the metavariable's typecode.
    NotAVariable,
    /// The statement is not a syntax axiom of the metavariable's typecode.
    NotSyntax,
    NothingToUndo,
    /// The step would make a term larger or deeper than the editor allows.
    TooLarge,
    /// The proof is unfinished: goals still open, metavariables unresolved or conditions violated.
    Unfinished {
        open: usize,
        metas: usize,
        violations: usize,
    },
    /// The step would pass a limit of the calculator: its proof is too large.
    Cap(Cap),
    /// The finish after the step would try more assignments than its cap.
    Search,
    /// The step breaks a distinct variable rule.
    Distinct(Vec<Violation>),
    /// The goal is a bare unknown, which nothing can be applied to.
    BareUnknown,
    /// Auto needs a goal with no unknown in it.
    HasUnknowns,
    /// The assertion is one the caller bars.
    Barred,
    /// Saved log bytes that cannot be opened.
    Saved(Saved),
    /// Session state that breaks an invariant.
    Corrupt,
}

impl fmt::Display for Clash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Clash::Constructor => "the two sides do not have the same shape",
            Clash::Occurs => "an unknown would have to contain itself",
            Clash::Typecode => "an unknown would take a term of another typecode",
            Clash::Unknown => "a term or unknown the proof does not hold",
            Clash::Limit => "it passes the work the calculator allows for one step",
        })
    }
}

impl fmt::Display for Cap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (what, limit) = match self {
            Cap::Goals => ("goals", crate::MAX_GOALS),
            Cap::Unknowns => ("unknowns", crate::MAX_UNKNOWNS),
            Cap::Heap => ("bytes of terms", crate::MAX_HEAP),
            Cap::Conditions => ("distinct variable conditions", crate::MAX_CONDITIONS),
        };
        write!(f, "more than {limit} {what}")
    }
}

impl fmt::Display for Saved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Saved::Length => f.write_str("its length does not match the steps its header counts"),
            Saved::Magic => f.write_str("it does not start with MCTP"),
            Saved::Version => f.write_str("it was saved by another version of the app"),
            Saved::Library => f.write_str("it was made with another library"),
            Saved::Sum => f.write_str("its checksum is wrong, so it is damaged"),
            Saved::Theorem => f.write_str("it names a theorem that is not in this library"),
            Saved::Tag(i) => write!(
                f,
                "step {} has a type the saved form does not define, so it is damaged",
                i + 1
            ),
            Saved::GroupMark => {
                f.write_str("the first step does not start a group, so it is damaged")
            }
            Saved::Replay(i, why) => write!(f, "step {} does not replay: {why}", i + 1),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotATheorem => f.write_str("the statement is not a theorem of this library"),
            Error::Syntax(e) => write!(f, "its statement does not parse: {e}"),
            Error::NoSuchGoal => f.write_str("the step names a goal the proof does not have"),
            Error::GoalNotOpen => f.write_str("the goal it names is already closed"),
            Error::NotAnAssertion => f.write_str(
                "the step names something that is not an axiom or theorem of the library",
            ),
            Error::Forward => {
                f.write_str("the step uses a theorem that comes after the one proved")
            }
            Error::NotAHypothesis => {
                f.write_str("the step closes with a hypothesis the theorem does not have")
            }
            Error::Unify(clash) => write!(f, "it does not fit the goal: {clash}"),
            Error::NoSuchMeta => f.write_str("the step names an unknown that does not exist"),
            Error::AlreadyBound => f.write_str("the unknown already has a value"),
            Error::NotAVariable => f.write_str("the variable is not one of the unknown's typecode"),
            Error::NotSyntax => f.write_str("the statement is not a syntax axiom of that typecode"),
            Error::NothingToUndo => f.write_str("there is no step to undo"),
            Error::TooLarge => f.write_str("the step makes a term larger than the editor allows"),
            Error::Unfinished {
                open,
                metas,
                violations,
            } => write!(
                f,
                "unfinished: {open} open goals, {metas} metavariables, {violations} violations"
            ),
            Error::Cap(cap) => write!(f, "the proof is too large for the calculator: {cap}"),
            Error::Search => write!(
                f,
                "the finish needed more than {} tries to give the unknowns variables",
                crate::MAX_ASSIGNS
            ),
            Error::Distinct(v) => write!(f, "it breaks {} distinct variable rules", v.len()),
            Error::BareUnknown => f.write_str("the goal is an unknown, which nothing applies to"),
            Error::HasUnknowns => f.write_str("the goal still holds an unknown"),
            Error::Barred => f.write_str("the assertion is one this proof may not use"),
            Error::Saved(why) => write!(f, "the saved proof does not open: {why}"),
            Error::Corrupt => f.write_str("the proof's state is damaged"),
        }
    }
}

impl std::error::Error for Error {}
