//! The Try screen's finish on a fixture that needs no library: the refusal's theorems with 12 variables, whose last step leaves
//! two unknowns that nothing fits and a search under the cap of 400 assigns, long enough to run in idle slices. It ends in
//! "Not valid yet". A pending finish to its end, CLEAR in it and the reopen of what CLEAR left run here by default.

use crate::built::{Built, around};
use crate::checkrig::WAIT;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::{FINISHING, finish_progress, grew, to_settled};
use crate::try_pending::*;
use crate::try_refused::{Step, before_the_last_in, label_in, log_of_steps_in, statements};
use crate::try_use::{FRAME_GOAL, appvar, log_name, same_log};
use crate::ui_support::same_frame;
use mcui::{Key, SavedProof};
use std::sync::OnceLock;

const V_FSTATE: usize = 23;

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-slow", &crate::fixture::custom(&statements(12))))
}

pub fn idle_call(w: &mut Walker) {
    w.list.run.run_to("try_idle_far", WAIT);
    w.list.run.m().resume(1);
}

pub fn log_of(w: &mut Walker, n: usize) -> Vec<u8> {
    appvar(w, &log_name(n)).expect("the log").1
}

/// Enter on the last step for the model, a tap for the app, the first blit passed: the title with the mark.
pub fn start_finish(w: &mut Walker, label: &str) -> Vec<u8> {
    let list = &mut w.list;
    follow_scan(list, "before the last step");
    list.ui.press(Key::Enter);
    list.log.push(Key::Enter);
    let want = list.shown();
    tap(list, ENTER);
    list.run.reach_blit();
    assert_eq!(
        live_frame_of(list)[PHASE],
        FINISHING,
        "the finish is pending"
    );
    let frame = list.run.pass_blit();
    same_frame("the pending frame", &frame, &pending_titled(label, true));
    want
}

fn the_pending_finish_ends_on_the_models_not_valid_yet(real: bool, step: Step) {
    let (mut w, n) = before_the_last_in(built(), real, step);
    let label = label_in(built(), n);
    let want = start_finish(&mut w, &label);
    for _ in 0..4 {
        idle_call(&mut w);
    }
    assert_eq!(
        live_frame_of(&mut w.list)[PHASE],
        FINISHING,
        "{step:?}: the finish outlasts 4 idle slices"
    );
    to_settled(&mut w.list, &want, &label, &format!("{step:?}"));
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "no goal: not valid yet");
    assert_eq!(log_of(&mut w, n)[11], 0xFF, "the header says unfinished");
    same_log(&mut w, n, "the finish ended");
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
fn slow_apply_stub() {
    the_pending_finish_ends_on_the_models_not_valid_yet(false, Step::Apply);
}

#[test]
fn slow_use_stub() {
    the_pending_finish_ends_on_the_models_not_valid_yet(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn slow_apply_real() {
    the_pending_finish_ends_on_the_models_not_valid_yet(true, Step::Apply);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn slow_use_real() {
    the_pending_finish_ends_on_the_models_not_valid_yet(true, Step::Use);
}

#[derive(Clone, Copy, Debug)]
enum Moment {
    First,
    Middle,
}

/// CLEAR in the pending finish leaves the proof as it was before the finish; its reopen replays and runs the finish in idle
/// slices to the model's frame.
fn clear_leaves_a_proof_whose_reopen_finishes(real: bool, step: Step, moment: Moment) {
    let (mut w, n) = before_the_last_in(built(), real, step);
    let label = label_in(built(), n);
    start_finish(&mut w, &label);
    if let Moment::Middle = moment {
        let started = finish_progress(&mut w);
        for _ in 0..3 {
            idle_call(&mut w);
        }
        grew(started, finish_progress(&mut w), "after 3 idle slices");
        let state = appvar(&mut w, "MCWORK").expect("the workspace").1[V_FSTATE];
        assert!(
            state == 1 || state == 2,
            "{moment:?}: in the search, V_FSTATE {state}"
        );
    }
    assert_eq!(
        live_frame_of(&mut w.list)[PHASE],
        FINISHING,
        "{moment:?}: still finishing"
    );
    tap(&mut w.list, CLEAR);
    for _ in 0..400 {
        if w.list.run.top_kind() == KIND_THEOREM {
            break;
        }
        w.list.run.run(50_000);
    }
    w.list.run.run(300_000);
    assert_eq!(
        w.list.run.top_kind(),
        KIND_THEOREM,
        "{moment:?}: CLEAR leaves"
    );
    assert!(appvar(&mut w, "MCWORK").is_none(), "the workspace is gone");
    let cut = log_of_steps_in(built(), step.theorem(), &step.steps());
    assert_eq!(
        log_of(&mut w, n)[..cut.len()],
        cut[..],
        "{moment:?}: the log left by CLEAR"
    );
    let depth = w.list.ui.depth();
    w.list.ui.press(Key::Clear);
    w.list.log.push(Key::Clear);
    if w.list.ui.depth() == depth {
        w.list.ui.press(Key::Clear);
        w.list.log.push(Key::Clear);
    }
    assert_eq!(w.list.ui.depth(), depth - 1, "the model leaves the proof");
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: cut,
        })
        .expect("the model takes the proof CLEAR left");
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    tap(&mut w.list, F4);
    let what = format!("{step:?} {moment:?}: the reopen");
    let phases = to_settled(&mut w.list, &want, &label, &what);
    println!("{what}: frames {phases:?}");
    assert!(
        phases.contains(&FINISHING),
        "{what}: the finish ran in idle slices: {phases:?}"
    );
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "{what}: not valid yet");
    same_log(&mut w, n, &what);
}

#[test]
fn slow_clear_first_stub() {
    clear_leaves_a_proof_whose_reopen_finishes(false, Step::Apply, Moment::First);
}

#[test]
fn slow_clear_middle_stub() {
    clear_leaves_a_proof_whose_reopen_finishes(false, Step::Apply, Moment::Middle);
}

#[test]
fn slow_clear_use_stub() {
    clear_leaves_a_proof_whose_reopen_finishes(false, Step::Use, Moment::Middle);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn slow_clear_first_real() {
    clear_leaves_a_proof_whose_reopen_finishes(true, Step::Apply, Moment::First);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn slow_clear_middle_real() {
    clear_leaves_a_proof_whose_reopen_finishes(true, Step::Apply, Moment::Middle);
}
