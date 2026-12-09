//! The refusal arriving in the idle slice a key is pressed during: the app pushes the notice and the key, read in the same pass of
//! the loop, reaches the notice and nothing of the session.

use crate::app::TRY_PAGE;
use crate::checkrig::WAIT;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::FINISHING;
use crate::try_pending::*;
use crate::try_refused::{
    Step, before_the_last, closed_and_back, label_of, the_notice_is, to_notice,
};
use crate::try_screen::KIND_TRY;
use crate::try_use::{FRAME_GOAL, appvar, log_name, model_bytes, same_log};
use crate::ui_support::same_frame;
use mcui::Key;

fn a_key_in_the_refusing_slice_reaches_only_the_notice(real: bool, step: Step) {
    let (mut w, n) = before_the_last(real, step);
    let label = label_of(n);
    let before_bytes = model_bytes(&w).expect("the model keeps the proof");
    let goal_before = w.frame()[FRAME_GOAL];
    let list = &mut w.list;
    list.ui.press(Key::Enter);
    list.log.push(Key::Enter);
    list.ui.press(Key::F4);
    list.log.push(Key::F4);
    let want = list.shown();
    tap(list, ENTER);
    list.run.reach_blit();
    assert_eq!(
        live_frame_of(list)[PHASE],
        FINISHING,
        "the finish is pending"
    );
    let frame = list.run.pass_blit();
    same_frame("the pending frame", &frame, &pending_titled(&label, true));
    list.run.run_to_on(TRY_PAGE, "tyi_over", WAIT);
    assert_eq!(
        list.run.top_kind(),
        KIND_TRY,
        "the refusal has not pushed yet"
    );
    let keys = list.run.scr_keys();
    list.run.press(F4);
    let phases = to_notice(list, &want, &label, &format!("{step:?} with a key"), true);
    assert!(
        phases.is_empty(),
        "{step:?}: the notice is the next frame: {phases:?}"
    );
    assert_eq!(
        list.run.scr_keys(),
        keys + 1,
        "{step:?}: F4 reached scr_key"
    );
    list.run.release(F4);
    list.run.run(300_000);
    assert_eq!(
        list.run.top_kind(),
        KIND_NOTICE,
        "{step:?}: the notice stays"
    );
    the_notice_is(
        &mut w,
        step.title(),
        22 + u8::from(matches!(step, Step::Apply)),
    );
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(log[11], goal_before, "the header names the goal again");
    same_log(&mut w, n, "under the notice");
    closed_and_back(
        &mut w,
        goal_before,
        &format!("{step:?} key"),
        true,
        false,
        false,
        &label,
    );
    assert_eq!(
        model_bytes(&w).expect("kept"),
        before_bytes,
        "the model's bytes"
    );
    same_log(&mut w, n, "after the notice");
}

#[test]
fn poll_apply_stub() {
    a_key_in_the_refusing_slice_reaches_only_the_notice(false, Step::Apply);
}

#[test]
fn poll_use_stub() {
    a_key_in_the_refusing_slice_reaches_only_the_notice(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn poll_apply_real() {
    a_key_in_the_refusing_slice_reaches_only_the_notice(true, Step::Apply);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn poll_use_real() {
    a_key_in_the_refusing_slice_reaches_only_the_notice(true, Step::Use);
}
