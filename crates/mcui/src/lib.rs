//! A host model of the metacalc screens: key events in, exact 96 by 64 frames out.
//!
//! [`Ui`] is a pure state machine. It reads packed libraries and a status table, takes [`Key`]s
//! and draws [`mcglyph::Bitmap`] frames with no I/O and no clock, so a test can compare the
//! calculator's screens with these frames pixel for pixel.

pub mod canvas;
pub mod caps;
pub mod data;
mod edit;
pub mod expr;
pub mod fold;
mod key;
mod proofs;
mod screens;
mod status;
mod ui;

pub use data::{Installed, LoadError, Stage, Statuses};
#[doc(hidden)]
pub use edit::{Standing, outline};
pub use key::Key;
pub use mcpack::library::Title;
pub use proofs::{Listed, RestoreError, SavedProof, Var, VarState};
pub use screens::{
    Kind, State, View, goal_layout, notice_frame, subgoal_layouts, unavailable_frame,
};
pub use status::{Counts, Mark, Status};
pub use ui::{CheckStep, MAX_DEPTH, Ui};
