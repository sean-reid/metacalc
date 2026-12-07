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

/// `step_counting` that also reports whether `at` was reached with the stack pointer at `sp`: an interrupt accepted at
/// the end of the step that lands on `at` runs its handler and returns to `at`, which is then the next instruction and
/// not yet executed. The same address reached with a deeper stack is another call's and does not end the window.
pub fn step_counting_to(m: &mut Machine, at: u16, sp: u16, handled: &mut Handled) -> bool {
    loop {
        if m.run_to(BASE, 0x4000, 1) != Reached::Vector38 {
            return m.pc() == at && m.regs().sp == sp;
        }
        through_handler(m, handled);
        if m.pc() == at && m.regs().sp == sp {
            return true;
        }
    }
}

/// Runs the Try screen's list view up to the step that takes an interrupt: the walker, the machine as it was before that
/// step, the address of the instruction the step executes and the T-states it took with the acceptance. The machine stands
/// at 0038h.
fn the_step_that_takes_an_interrupt() -> (crate::theorem_rig::Walker, mcemu::Snapshot, u16, u32) {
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
    for _ in 0..1_000 {
        let before = m.snapshot();
        let (pc, clock) = (m.pc(), m.clock());
        if m.run_to(BASE, 0x4000, 1) == Reached::Vector38 {
            let cost = m.clock().wrapping_sub(clock);
            assert_eq!(m.pc(), 0x38, "the pending step lands at the vector");
            return (w, before, pc, cost);
        }
    }
    panic!("the interrupt was taken at one of the steps");
}

/// The same step taken with an interrupt pending and with port 3 masked: the pending one lands at 0038h and takes
/// `ACCEPTANCE` T-states more.
#[test]
#[ignore = "needs the reference ROM image"]
fn an_interrupt_costs_the_acceptance_the_accounts_take_out() {
    let (mut w, before, pc, pending) = the_step_that_takes_an_interrupt();
    let m = w.list.run.m();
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

/// An interrupt accepted at the end of the step that lands on `at` leaves `at` as the next instruction: `step_counting`
/// goes on and executes it, `step_counting_to` stops there.
#[test]
#[ignore = "needs the reference ROM image"]
fn a_step_that_lands_on_the_target_with_an_interrupt_pending_stops_there() {
    let (mut w, before, from, _) = the_step_that_takes_an_interrupt();
    let m = w.list.run.m();
    let sp = m.regs().sp;
    let pushed = crate::try_use::ram_pages(m, sp, 2);
    let lands = u16::from_le_bytes([pushed[0], pushed[1]]);
    assert_ne!(lands, from, "the step moved");
    m.restore(&before);
    let mut handled = Handled::default();
    assert!(
        step_counting_to(m, lands, sp + 2, &mut handled),
        "the target is reached"
    );
    assert_eq!(
        (m.pc(), handled.taken),
        (lands, 1),
        "at the target, handler run"
    );
    m.restore(&before);
    let mut handled = Handled::default();
    step_counting(m, &mut handled);
    assert_eq!(handled.taken, 1, "the same interrupt");
    assert_ne!(m.pc(), lands, "step_counting goes past the target");
}

/// The target address reached with the stack deeper than the one asked for, after a handler ran, does not end the window.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_target_reached_with_a_deeper_stack_does_not_end_the_window() {
    let (mut w, before, _, _) = the_step_that_takes_an_interrupt();
    let m = w.list.run.m();
    let sp = m.regs().sp;
    let pushed = crate::try_use::ram_pages(m, sp, 2);
    let lands = u16::from_le_bytes([pushed[0], pushed[1]]);
    m.restore(&before);
    let mut handled = Handled::default();
    assert!(
        !step_counting_to(m, lands, sp + 4, &mut handled),
        "the target at a deeper stack is not the return"
    );
    assert_eq!(handled.taken, 1, "the handler ran at the address");
    assert_ne!(m.pc(), lands, "the step went on past the address");
}
