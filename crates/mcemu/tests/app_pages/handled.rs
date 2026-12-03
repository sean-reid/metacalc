//! Counting the interrupts a measured stretch of the reference OS took, and the T-states their handlers ran.

use crate::realos::BASE;
use mcemu::{Machine, Reached};

/// T-states the emulator takes to accept one interrupt.
pub const ACCEPTANCE: u32 = 15;

/// The interrupts taken in a stretch of a run and the T-states their handlers ran, from the entry at 0038h to
/// the return. The acceptance of each interrupt, `ACCEPTANCE` T-states on the emulator (the step that took it against the
/// same step with port 3 masked), is not in `tstates`: a window less its handlers still holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handled {
    pub taken: u32,
    pub tstates: u32,
}

/// With 0038h the next instruction, runs the handler to its return, one instruction at a time.
fn through_handler(m: &mut Machine, handled: &mut Handled) {
    let start = m.clock();
    let entered = m.regs().sp;
    for _ in 0..100_000 {
        m.run_to(BASE, 0x4000, 1);
        if m.regs().sp >= entered + 2 {
            break;
        }
    }
    assert_eq!(m.regs().sp, entered + 2, "the handler returned");
    handled.taken += 1;
    handled.tstates += m.clock().wrapping_sub(start);
}

/// Runs on until the instruction at `at` is next, which an interrupt taken at that instruction's boundary may be, or `limit` T-states have passed, which is false, with every
/// interrupt taken on the way counted in `handled`.
pub fn run_counting(m: &mut Machine, at: u16, limit: u32, handled: &mut Handled) -> bool {
    let start = m.clock();
    loop {
        let left = limit.saturating_sub(m.clock().wrapping_sub(start));
        if left == 0 {
            return false;
        }
        match m.run_to(BASE, at, left) {
            Reached::Target => return true,
            Reached::Limit => return false,
            Reached::Vector38 => {
                through_handler(m, handled);
                if m.pc() == at && m.in_port(6) == BASE {
                    return true;
                }
            }
        }
    }
}
