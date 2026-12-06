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
    run_counting_page(m, BASE, at, limit, handled)
}

/// `run_counting` for the instruction at `at` of flash page `page`.
pub fn run_counting_page(
    m: &mut Machine,
    page: u8,
    at: u16,
    limit: u32,
    handled: &mut Handled,
) -> bool {
    let start = m.clock();
    loop {
        let left = limit.saturating_sub(m.clock().wrapping_sub(start));
        if left == 0 {
            return false;
        }
        match m.run_to(page, at, left) {
            Reached::Target => return true,
            Reached::Limit => return false,
            Reached::Vector38 => {
                through_handler(m, handled);
                if m.pc() == at && m.in_port(6) == page {
                    return true;
                }
            }
        }
    }
}

/// Runs the handler of an interrupt that is pending at the next instruction's boundary, if there is one, and then one
/// instruction, counting the handler.
pub fn step_counting(m: &mut Machine, handled: &mut Handled) {
    loop {
        if m.run_to(BASE, 0x4000, 1) != Reached::Vector38 {
            return;
        }
        through_handler(m, handled);
    }
}

/// The same step taken with an interrupt pending and with port 3 masked: the pending one lands at 0038h and takes
/// `ACCEPTANCE` T-states more.
#[test]
#[ignore = "needs the reference ROM image"]
fn an_interrupt_costs_the_acceptance_the_accounts_take_out() {
    use crate::shellrig::F4;
    use crate::try_screen::opened;
    use crate::try_views::{views_built, walked};
    use mcui::Key;
    let built = views_built();
    let mut w = opened(built, true, walked(built)[2].n);
    assert!(w.key(F4, Key::F4));
    w.list.run.run(300_000);
    let m = w.list.run.m();
    let start = m.snapshot();
    let from = m.clock();
    assert_eq!(
        m.run_to(BASE, 0x4000, 300_000),
        Reached::Vector38,
        "an interrupt comes"
    );
    let until = m.clock().wrapping_sub(from);
    m.restore(&start);
    assert_eq!(m.run_to(BASE, 0x4000, until - 100), Reached::Limit);
    let mut taken = None;
    for _ in 0..1_000 {
        let before = m.snapshot();
        let (pc, clock) = (m.pc(), m.clock());
        if m.run_to(BASE, 0x4000, 1) == Reached::Vector38 {
            taken = Some((before, pc, m.clock().wrapping_sub(clock)));
            break;
        }
    }
    let (before, pc, pending) = taken.expect("the interrupt was taken at one of the steps");
    assert_eq!(m.pc(), 0x38, "the pending step lands at the vector");
    m.restore(&before);
    m.out_port(3, 0);
    let clock = m.clock();
    assert_ne!(
        m.run_to(BASE, 0x4000, 1),
        Reached::Vector38,
        "the masked step takes none"
    );
    let masked = m.clock().wrapping_sub(clock);
    println!(
        "the step at {pc:04X}: {pending} T-states with the interrupt pending, {masked} masked"
    );
    assert_eq!(pending - masked, ACCEPTANCE, "the acceptance");
}
