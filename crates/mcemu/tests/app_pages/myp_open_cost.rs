//! What Open costs through the shell on the reference OS at 6 MHz: the T-states from the first instruction of scr_key to the
//! first instruction of the blit of Try's first frame, less the interrupt handlers and the acceptance of each, for the key on
//! the My proofs list and for the same proof opened from the theorem screen, and CLEAR from Try back to the list's frame.
//! The figures are printed and each is pinned within 2%.

use crate::handled::{ACCEPTANCE, run_counting};
use crate::myp_open::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::plant;
use crate::try_pending::follow_scan;
use crate::try_screen::opened;
use crate::try_use::{log_name, number};
use crate::ui_support::same_frame;
use mcui::Key;

const OPEN_FROM_THE_LIST: u32 = 323_722;
const OPEN_FROM_THE_THEOREM: u32 = 205_553;
const CLEAR_TO_THE_LIST: u32 = 152_364;

/// The T-states from the entry of scr_key for `scan` to the first instruction of the blit, and the interrupts taken.
fn to_the_blit(w: &mut Walker, scan: u8) -> (u32, u32) {
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    let entered = tap_counting(&mut w.list, scan);
    let at = w.list.run.shell.app.label("far_ui_blit");
    let mut handled = entered.handled;
    let m = w.list.run.m();
    assert!(
        run_counting(m, at, 3_000_000, &mut handled),
        "the key drew a frame"
    );
    let end = m.clock();
    let cost = end.wrapping_sub(entered.clock) - handled.tstates - ACCEPTANCE * handled.taken;
    (cost, handled.taken)
}

fn pinned(what: &str, got: u32, want: u32, taken: u32) {
    println!("{what}: {got} T-states, {taken} interrupts taken and left out");
    assert!(
        u64::from(got.abs_diff(want)) * 50 <= u64::from(want),
        "{what}: {got} T-states against {want}, past 2%"
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_cost_to_trys_first_frame() {
    let var = one_step();
    let mut w = on_proofs(true, std::slice::from_ref(&var));
    let (list, taken) = to_the_blit(&mut w, ENTER);
    assert_eq!(
        w.list.run.top_kind(),
        crate::myp_open::KIND_TRY,
        "Try is on top"
    );
    pinned("Open from the list", list, OPEN_FROM_THE_LIST, taken);

    let n = number("two");
    let mut w = opened(crate::try_use::built(), true, n);
    plant(&mut w, &log_name(n), &var.1);
    w.list.ui.plant_proof(n as u16, var.1.clone(), false);
    follow_scan(&mut w.list, "before the key");
    let (theorem, taken) = to_the_blit(&mut w, F4);
    assert_eq!(
        w.list.run.top_kind(),
        crate::myp_open::KIND_TRY,
        "Try is on top"
    );
    pinned(
        "Try from the theorem screen",
        theorem,
        OPEN_FROM_THE_THEOREM,
        taken,
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_clear_cost_back_to_the_list() {
    let var = one_step();
    let mut w = on_proofs(true, std::slice::from_ref(&var));
    open_settled(&mut w, ENTER, Key::Enter, "Open");
    follow_scan(&mut w.list, "before CLEAR");
    w.list.ui.press(Key::Clear);
    w.list.log.push(Key::Clear);
    let want = w.list.shown();
    let (cost, taken) = to_the_blit(&mut w, CLEAR);
    assert_eq!(
        w.list.run.top_kind(),
        crate::myp_open::KIND_MYPROOFS,
        "the list is on top"
    );
    w.list.run.run(300_000);
    same_frame("CLEAR", &w.list.run.frame(), &want);
    pinned("CLEAR from Try to the list", cost, CLEAR_TO_THE_LIST, taken);
}
