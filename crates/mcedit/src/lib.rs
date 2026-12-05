//! The logic of a proof editor: a backward goal tree over a Metamath database, built from
//! unification, with the disjoint-variable rules that make a finished tree a proof.

mod catalog;
mod dv;
mod error;
mod export;
mod ops;
pub mod oracle;
mod order;
mod search;
mod session;
mod term;
mod trial;
mod vars;

pub use catalog::Catalog;
pub use dv::{Violation, ViolationKind};
pub use error::Error;
pub use export::{Dummy, Finished, Label};
pub use search::{AUTO_BUDGET, AUTO_DEPTH, Candidate, Candidates, fits};
pub use session::{Checkpoint, Goal, GoalId, GoalState, Op, Outcome, Session, Sizes, Status};
pub use term::{
    Clash, Head, MAX_FRAMES, MAX_TERM_DEPTH, MAX_TERM_NODES, MAX_VISITS, MetaId, Peak, Piece,
    Store, TermId,
};
pub use trial::{
    Act, AutoOrder, AutoOutcome, AutoRun, Cap, Counts, Finish, Logged, MAX_ASSIGNS, MAX_CONDITIONS,
    MAX_GOALS, MAX_HEAP, MAX_UNKNOWNS, Saved, Step, Trial, TrialMark,
};
pub use vars::Vars;
