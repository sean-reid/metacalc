//! The key's direct run of the finish: eg_finish is called again at once, up to 3 calls in all, while the estimate is under the
//! line, and a finish that ends within them draws the finished frame with no pending frame before it. The calls are the
//! entries of eg_finish counted from the key's tap to the first blit. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::app::KERNEL_PAGE;
use crate::built::{Built, around};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::{FINISHING, finish_key};
use crate::try_pending::*;
use crate::try_refused::{Step, before_the_last_in, label_in, statements};
use mcemu::Reached;
use mcui::Key;
use std::sync::OnceLock;

/// The variables of the fixtures whose last step's finish ends in the key's call 2 and in its call 3.
const SIZES: [usize; 2] = [1, 2];

fn built_of(at: usize) -> &'static Built {
    static BUILT: [OnceLock<&'static Built>; 2] = [OnceLock::new(), OnceLock::new()];
    BUILT[at].get_or_init(|| {
        around(
            &format!("try-direct-{}", SIZES[at]),
            &crate::fixture::custom(&statements(SIZES[at])),
        )
    })
}

/// The entries of eg_finish from the tap of the last step's key to the first blit, and the phase of the frame on top then.
pub fn calls_to_the_first_blit(w: &mut Walker) -> (usize, u8) {
    let list = &mut w.list;
    let at = list.run.shell.app.label("eg_finish");
    let blits = list.run.blits();
    tap(list, ENTER);
    let mut calls = 0;
    for _ in 0..1_000 {
        match list.run.m().run_to(KERNEL_PAGE, at, 3_000_000) {
            Reached::Target => {
                if list.run.blits() != blits {
                    break;
                }
                calls += 1;
                list.run.m().resume(1);
            }
            Reached::Vector38 => {}
            Reached::Limit => break,
        }
    }
    let phase = live_frame_of(list)[PHASE];
    list.run.run(300_000);
    (calls, phase)
}

fn the_finish_ends_in_the_direct_run(real: bool, at: usize, calls: usize) {
    let what = format!("{} variables", SIZES[at]);
    let (mut w, n) = before_the_last_in(built_of(at), real, Step::Apply);
    let label = label_in(built_of(at), n);
    let (found, phase) = calls_to_the_first_blit(&mut w);
    assert_eq!(found, calls, "{what}: the calls the key makes");
    assert_eq!(phase, SETTLED, "{what}: the first frame is the settled one");
    let (mut w, _) = before_the_last_in(built_of(at), real, Step::Apply);
    let phases = finish_key(&mut w, ENTER, Key::Enter, &label, &what);
    assert_eq!(phases, [SETTLED], "{what}: no pending frame between");
}

#[test]
fn ends_at_call_2_stub() {
    the_finish_ends_in_the_direct_run(false, 0, 2);
}

#[test]
fn ends_at_call_3_stub() {
    the_finish_ends_in_the_direct_run(false, 1, 3);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn ends_at_call_2_real() {
    the_finish_ends_in_the_direct_run(true, 0, 2);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn ends_at_call_3_real() {
    the_finish_ends_in_the_direct_run(true, 1, 3);
}

/// A finish the direct run does not end goes pending with its limit of 3 calls spent: the first blit is the pending frame.
fn the_limit_of_the_direct_run_is_spent(real: bool, step: Step) {
    let (mut w, _) = before_the_last_in(crate::try_slow::built(), real, step);
    let (found, phase) = calls_to_the_first_blit(&mut w);
    assert_eq!(found, 3, "{step:?}: the calls before the pending frame");
    assert_eq!(
        phase, FINISHING,
        "{step:?}: the first frame is the pending one"
    );
}

#[test]
fn limit_apply_stub() {
    the_limit_of_the_direct_run_is_spent(false, Step::Apply);
}

#[test]
fn limit_use_stub() {
    the_limit_of_the_direct_run_is_spent(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn limit_apply_real() {
    the_limit_of_the_direct_run_is_spent(true, Step::Apply);
}
