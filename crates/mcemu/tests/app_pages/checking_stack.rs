//! Where the stack of a check step goes: a far call is 4 bytes, and a step that stays is two of
//! them deeper than when the check job stood on the entry page, one for the screen's crossing to
//! the job and one for the job's crossing to the store.

use crate::app::*;
use crate::checking_depth::Class;
use crate::checking_idle::STUB;
use crate::checking_real_cost::ROM_DEPTHS;

/// The bytes a far call holds below its caller's return address: the saved page and the callee's
/// return address.
const CROSSING: u16 = 4;
/// What a step that stays wrote below scr_idle's call when the job stood on the entry page,
/// measured at 149c63df on the stub OS and on the reference OS.
const STEP_BEFORE: (u16, u16) = (28, 42);

#[test]
fn a_far_call_holds_4_bytes_below_its_callers_return_address() {
    let mut app = App::start(with_library());
    let bytes = app.far_stack_bytes("far_page0", "app_ret");
    assert_eq!(
        bytes,
        2 + CROSSING,
        "the caller's return address and the crossing"
    );
}

#[test]
fn a_step_that_stays_is_two_crossings_deeper_than_when_the_job_stood_on_the_entry_page() {
    let stub = STUB.iter().find(|c| c.0 == Class::StepStays).unwrap().1;
    let reference = ROM_DEPTHS
        .iter()
        .find(|c| c.0 == Class::StepStays)
        .unwrap()
        .1;
    assert_eq!(stub.0, stub.1, "one depth on the stub OS");
    assert_eq!(reference.0, reference.1, "one depth on the reference OS");
    assert_eq!(stub.0, STEP_BEFORE.0 + 2 * CROSSING, "stub OS");
    assert_eq!(reference.0, STEP_BEFORE.1 + 2 * CROSSING, "reference OS");
}
