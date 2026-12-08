//! What a saved proof's variable is, read from its length, its first 16 bytes and the libraries.

use crate::data::Lib;
use mcedit::Trial;

/// The bytes of the header, the most the state reads.
pub const HEAD: usize = 16;
pub const MAGIC: &[u8; 4] = b"MCTP";
const VERSION: u8 = 1;
const MOST_STEPS: usize = 96;

/// The state of a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarState {
    /// Written against the library of this index, and for the theorem the variable is named for.
    Sound(usize),
    /// Written against a library the model does not hold.
    Changed,
    /// A saved proof whose header or length is wrong.
    Damaged,
    /// Not a saved proof.
    Foreign,
}

/// The state of the variable named for theorem `number`, `len` bytes long, whose first `len` or
/// `HEAD` bytes, whichever is fewer, are `head`. The steps and the sum are not read.
pub fn state_of(number: u16, len: usize, head: &[u8], libs: &[Lib]) -> VarState {
    if len < HEAD || &head[..4] != MAGIC {
        return VarState::Foreign;
    }
    if head[4] != VERSION {
        return VarState::Damaged;
    }
    let sum = u32::from_le_bytes([head[5], head[6], head[7], head[8]]);
    let Some(library) = libs.iter().position(|l| l.crc() == sum) else {
        return VarState::Changed;
    };
    let word = |at: usize| usize::from(u16::from_le_bytes([head[at], head[at + 1]]));
    let steps = word(12);
    if steps > MOST_STEPS || !length_fits(len, head) {
        return VarState::Damaged;
    }
    let theorem = word(9);
    if theorem != usize::from(number) || theorem >= libs[library].len() {
        return VarState::Damaged;
    }
    if !libs[library].is_theorem(theorem) {
        return VarState::Damaged;
    }
    VarState::Sound(library)
}

/// Whether a variable `len` bytes long with this header is the counted steps, or those and the
/// room the calculator makes it at.
fn length_fits(len: usize, head: &[u8]) -> bool {
    let mut bytes = vec![0; len.min(Trial::saved_room() + 1)];
    bytes[..HEAD].copy_from_slice(&head[..HEAD]);
    let steps = Trial::saved_count(&bytes).unwrap_or(0);
    Trial::saved_steps(&bytes).len() == Trial::saved_size(steps)
}
