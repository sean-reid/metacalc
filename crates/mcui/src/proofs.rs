//! The saved proofs the interface holds, as the variables the calculator keeps them in.

use crate::data::Lib;
use crate::edit::ARCHIVED;
use mcedit::Trial;

mod state;
pub use state::{HEAD, MAGIC, VarState, state_of};

pub const MAX_KEPT: usize = 16;
/// The most variables a count shows: the calculator counts in one byte and stops there.
pub const MAX_COUNTED: usize = 255;

/// One proof in progress: the library it is in and the bytes `mcedit::Trial::save` wrote.
///
/// The bytes say the theorem, the goal on screen and every step; restoring them reproduces the
/// proof, with the steps of each key press kept together so Undo still takes back a press at a
/// time, and the goal that was on screen. They do not reproduce the cursor or scroll of any
/// list, nor which list was open. A library other than the one they were saved against refuses
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedProof {
    pub library: usize,
    pub bytes: Vec<u8>,
}

const THEOREM_AT: usize = 9;
const GOAL_AT: usize = 11;
const STEPS_AT: usize = 12;
const NO_GOAL: u8 = 0xff;
const FINISHED: u8 = 0xfe;
const SUM_AT: usize = 14;

impl SavedProof {
    fn word(&self, at: usize) -> Option<usize> {
        let pair = self.bytes.get(at..at + 2)?;
        Some(usize::from(u16::from_le_bytes([pair[0], pair[1]])))
    }

    /// The theorem's number in its library; none when the bytes are too short to say.
    pub fn theorem(&self) -> Option<usize> {
        self.word(THEOREM_AT)
    }

    /// Steps in force; none when the bytes are too short to say.
    pub fn steps(&self) -> Option<usize> {
        self.word(STEPS_AT)
    }

    /// The goal the proving screen was on, none once nothing was open: FFh, or FEh for a proof
    /// saved as finished.
    pub fn goal(&self) -> Option<u32> {
        self.bytes
            .get(GOAL_AT)
            .filter(|&&g| g != NO_GOAL && g != FINISHED)
            .map(|&g| u32::from(g))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreError {
    NoSuchLibrary,
    NoSuchTheorem,
    /// The bytes are not a session of this version for that theorem.
    Unreadable(&'static str),
    /// Sixteen proofs are kept already.
    Full,
}

/// One variable the calculator holds: the AppVar named MP and four hex digits of a theorem's
/// number, its bytes, and whether it is archived. The library on the saved form is the one it was
/// begun against; no lookup reads it.
#[derive(Debug, Clone)]
pub struct Var {
    number: u16,
    proof: SavedProof,
    archived: bool,
}

impl Var {
    pub fn number(&self) -> u16 {
        self.number
    }

    pub(crate) fn saved(&self) -> &SavedProof {
        &self.proof
    }

    pub fn bytes(&self) -> &[u8] {
        &self.proof.bytes
    }

    pub fn archived(&self) -> bool {
        self.archived
    }

    /// Whether the proof is marked finished.
    pub fn done(&self) -> bool {
        Trial::saved_finished(&self.proof.bytes) == Some(true)
    }

    pub fn state(&self, libs: &[Lib]) -> VarState {
        state_of(self.number, self.proof.bytes.len(), self.head(), libs)
    }

    fn head(&self) -> &[u8] {
        &self.proof.bytes[..self.proof.bytes.len().min(HEAD)]
    }
}

/// A variable as the delete confirmation saw it: its number, its length and the sum word of its
/// header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confirmed {
    number: u16,
    len: usize,
    sum: [u8; 2],
}

impl Confirmed {
    /// What `var` is now, none when it is too short to have a header.
    pub fn of(var: &Var) -> Option<Confirmed> {
        let bytes = var.bytes();
        Some(Confirmed {
            number: var.number,
            len: bytes.len(),
            sum: bytes.get(SUM_AT..HEAD)?.try_into().ok()?,
        })
    }

    fn matches(&self, var: &Var) -> bool {
        !var.archived && Confirmed::of(var) == Some(*self) && var.bytes().starts_with(MAGIC)
    }
}

/// One row of the My proofs list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub number: u16,
    pub state: VarState,
    pub done: bool,
    /// The step count in the header, none when the bytes are too short to hold one.
    pub steps: Option<usize>,
    pub archived: bool,
}

/// The variables the calculator holds for saved proofs. `store`, `restore` and `admits` hold the
/// limit of `MAX_KEPT`; `plant` does not.
pub struct Proofs {
    held: Vec<Var>,
    model: Model,
}

/// What the proving screen does beyond the calculator's present build, each part on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// The candidates are searched and drawn, and Apply acts.
    pub search: bool,
    /// A step that leaves no goal open gives the unknowns left a variable.
    pub finish: bool,
    /// The Tree key is built.
    pub tree: bool,
    /// A screen starts every landing with its list still filling: no row found and no busy mark in
    /// the title yet, until the test that drives it says how far the scan has come.
    pub lagging: bool,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            search: true,
            finish: true,
            tree: true,
            lagging: false,
        }
    }
}

impl Proofs {
    pub fn new() -> Proofs {
        Proofs {
            held: Vec::new(),
            model: Model::default(),
        }
    }

    /// Makes the proving screen behave as the calculator's does while it has no candidate
    /// search or Apply: the trial runs with the finish off, the candidates are not
    /// searched, and Apply gives a notice. Off turns the search and the finish back on.
    pub fn set_listless(&mut self, on: bool) {
        self.model.search = !on;
        self.model.finish = !on;
    }

    pub fn set_search(&mut self, on: bool) {
        self.model.search = on;
    }

    pub fn set_finish(&mut self, on: bool) {
        self.model.finish = on;
    }

    pub fn set_tree(&mut self, on: bool) {
        self.model.tree = on;
    }

    pub fn set_lagging(&mut self, on: bool) {
        self.model.lagging = on;
    }

    pub fn model(&self) -> Model {
        self.model
    }

    /// The variables held, in any state, at most `MAX_COUNTED`.
    pub fn count(&self) -> usize {
        self.held.len().min(MAX_COUNTED)
    }

    /// Whether a proof of theorem `number` may be begun: a variable of that number exists, or
    /// fewer than `MAX_KEPT` are held.
    pub fn admits(&self, number: u16) -> bool {
        self.find(number).is_some() || self.held.len() < MAX_KEPT
    }

    /// The variable of theorem `number`, whatever its bytes say.
    pub fn find(&self, number: u16) -> Option<&Var> {
        self.held.iter().find(|v| v.number == number)
    }

    pub fn iter(&self) -> impl Iterator<Item = &SavedProof> {
        self.held.iter().map(|v| &v.proof)
    }

    pub fn vars(&self) -> impl Iterator<Item = &Var> {
        self.held.iter()
    }

    /// Puts `bytes` under `number` with no check and no limit, replacing the variable of that
    /// number.
    pub fn plant(&mut self, number: u16, bytes: Vec<u8>, archived: bool) {
        let var = Var {
            number,
            proof: SavedProof { library: 0, bytes },
            archived,
        };
        match self.held.iter().position(|v| v.number == number) {
            Some(at) => self.held[at] = var,
            None => self.held.push(var),
        }
    }

    pub fn remove(&mut self, number: u16) {
        self.held.retain(|v| v.number != number);
    }

    /// Deletes the variable `seen` describes, unless it is gone or is not what it was: archived,
    /// of another length, without the magic, or with another sum word. Whether it was deleted.
    pub fn remove_confirmed(&mut self, seen: &Confirmed) -> bool {
        let Some(at) = self
            .held
            .iter()
            .position(|v| v.number == seen.number && seen.matches(v))
        else {
            return false;
        };
        self.held.remove(at);
        true
    }

    /// The variables in the order My proofs lists them: the sound ones by number, then every
    /// other by number.
    pub fn listing(&self, libs: &[Lib]) -> Vec<Listed> {
        let mut rows: Vec<Listed> = self
            .held
            .iter()
            .map(|v| Listed {
                number: v.number,
                state: v.state(libs),
                done: v.done(),
                steps: Trial::saved_count(&v.proof.bytes),
                archived: v.archived,
            })
            .collect();
        rows.sort_by_key(|r| (!matches!(r.state, VarState::Sound(_)), r.number));
        rows
    }

    /// Keeps `proof` as the variable of its theorem. One with no step left is dropped, and a new
    /// one is not kept while 16 variables are held. An archived variable is never touched.
    pub fn store(&mut self, proof: &SavedProof) {
        let Some(number) = proof.theorem().and_then(|n| u16::try_from(n).ok()) else {
            return;
        };
        let at = self.held.iter().position(|v| v.number == number);
        match (at, proof.steps()) {
            (Some(at), _) if self.held[at].archived => {}
            (Some(at), Some(0)) => {
                self.held.remove(at);
            }
            (Some(at), _) if self.held[at].proof == *proof => {}
            (Some(at), _) => self.held[at].proof.clone_from(proof),
            (None, Some(0) | None) => {}
            (None, _) if self.held.len() >= MAX_KEPT => {}
            (None, _) => self.held.push(Var {
                number,
                proof: proof.clone(),
                archived: false,
            }),
        }
    }

    /// Takes back a saved proof as the variable of its theorem, in RAM. A 17th is refused, and so
    /// is a theorem whose variable is archived.
    pub fn restore(&mut self, proof: SavedProof) -> Result<(), RestoreError> {
        let number = proof
            .theorem()
            .and_then(|n| u16::try_from(n).ok())
            .ok_or(RestoreError::NoSuchTheorem)?;
        match self.find(number) {
            Some(var) if var.archived => return Err(RestoreError::Unreadable(ARCHIVED)),
            None if self.held.len() >= MAX_KEPT => return Err(RestoreError::Full),
            _ => {}
        }
        let var = Var {
            number,
            proof,
            archived: false,
        };
        match self.held.iter().position(|v| v.number == number) {
            Some(at) => self.held[at] = var,
            None => self.held.push(var),
        }
        Ok(())
    }
}

impl Default for Proofs {
    fn default() -> Proofs {
        Proofs::new()
    }
}

#[cfg(test)]
mod tests;
