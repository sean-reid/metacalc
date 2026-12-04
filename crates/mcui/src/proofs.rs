//! The proofs in progress the interface holds, each as the bytes of its logged session.

pub const MAX_KEPT: usize = 16;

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

    /// The goal the proving screen was on, none once nothing was open.
    pub fn goal(&self) -> Option<u32> {
        self.bytes
            .get(GOAL_AT)
            .filter(|&&g| g != NO_GOAL)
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

struct Held {
    proof: SavedProof,
    /// Whether the proofs count the status table gave already includes it.
    counted: bool,
}

/// The proofs in progress, and the count "My proofs" shows: the proofs the status table knew of
/// plus the ones begun here. No more than 16 are kept.
pub struct Proofs {
    known: usize,
    held: Vec<Held>,
    model: Model,
}

/// What the proving screen does beyond the calculator's present build, each part on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// The candidates are searched and drawn, and Apply acts.
    pub search: bool,
    /// A step that leaves no goal open gives the unknowns left a variable.
    pub finish: bool,
    /// The keys Auto and Tree are built.
    pub keys: bool,
    /// The candidates are listed in database order, not section order.
    pub database: bool,
    /// A screen starts every landing with its list still filling: no row found and no busy mark in
    /// the title yet, until the test that drives it says how far the scan has come.
    pub lagging: bool,
    /// The Candidates view draws its list but the cursor does not move in it and Apply gives the
    /// notice it gives when the candidates are not searched.
    pub passive: bool,
    /// The candidate list marks the unchecked and the failed; off for a calculator that holds no
    /// status table.
    pub marks: bool,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            search: true,
            finish: true,
            keys: true,
            database: false,
            lagging: false,
            passive: false,
            marks: true,
        }
    }
}

impl Proofs {
    pub fn new(known: usize) -> Proofs {
        Proofs {
            known,
            held: Vec::new(),
            model: Model::default(),
        }
    }

    /// Makes the proving screen behave as the calculator's does while it has no candidate
    /// search, Apply, Auto or Tree: the trial runs with the finish off, the candidates are not
    /// searched, and those keys give a notice. Off turns the search, the finish and the keys
    /// back on.
    pub fn set_listless(&mut self, on: bool) {
        self.model.search = !on;
        self.model.finish = !on;
        self.model.keys = !on;
    }

    pub fn set_search(&mut self, on: bool) {
        self.model.search = on;
    }

    pub fn set_finish(&mut self, on: bool) {
        self.model.finish = on;
    }

    pub fn set_keys(&mut self, on: bool) {
        self.model.keys = on;
    }

    pub fn set_database_order(&mut self, on: bool) {
        self.model.database = on;
    }

    pub fn set_passive(&mut self, on: bool) {
        self.model.passive = on;
    }

    pub fn set_marks(&mut self, on: bool) {
        self.model.marks = on;
    }

    pub fn set_lagging(&mut self, on: bool) {
        self.model.lagging = on;
    }

    pub fn model(&self) -> Model {
        self.model
    }

    /// The table's count, or the proofs restored against it if they are more, plus the proofs
    /// begun here: restoring never takes it past the number of proofs held.
    pub fn count(&self) -> usize {
        let counted = self.held.iter().filter(|h| h.counted).count();
        self.known.max(counted) + self.held.iter().filter(|h| !h.counted).count()
    }

    fn room(&self) -> bool {
        self.held.len() < MAX_KEPT && self.count() < MAX_KEPT
    }

    /// Whether a proof of `theorem` may be begun: one is already kept, or fewer than `MAX_KEPT`
    /// are.
    pub fn admits(&self, library: usize, theorem: usize) -> bool {
        self.find(library, theorem).is_some() || self.count() < MAX_KEPT
    }

    pub fn find(&self, library: usize, theorem: usize) -> Option<&SavedProof> {
        self.held
            .iter()
            .map(|h| &h.proof)
            .find(|p| p.library == library && p.theorem() == Some(theorem))
    }

    pub fn iter(&self) -> impl Iterator<Item = &SavedProof> {
        self.held.iter().map(|h| &h.proof)
    }

    fn position(&self, proof: &SavedProof) -> Option<usize> {
        self.held
            .iter()
            .position(|h| h.proof.library == proof.library && h.proof.theorem() == proof.theorem())
    }

    /// Keeps `proof` as the saved form of its theorem. One with no steps left is dropped unless
    /// the status table counted it.
    pub fn store(&mut self, proof: &SavedProof) {
        let at = self.position(proof);
        if at.is_some_and(|at| self.held[at].proof == *proof) {
            return;
        }
        match (at, proof.steps()) {
            (Some(at), _) if self.held[at].counted => self.held[at].proof.clone_from(proof),
            (Some(at), Some(0)) => {
                self.held.remove(at);
            }
            (Some(at), _) => self.held[at].proof.clone_from(proof),
            (None, Some(0) | None) => {}
            (None, _) if !self.room() => {}
            (None, _) => self.held.push(Held {
                proof: proof.clone(),
                counted: false,
            }),
        }
    }

    /// Takes back a proof the status table already counts. A 17th proof is refused.
    pub fn restore(&mut self, proof: SavedProof) -> Result<(), RestoreError> {
        let held = Held {
            proof,
            counted: true,
        };
        match self.position(&held.proof) {
            Some(at) => self.held[at] = held,
            None if self.held.len() >= MAX_KEPT => return Err(RestoreError::Full),
            None => self.held.push(held),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
