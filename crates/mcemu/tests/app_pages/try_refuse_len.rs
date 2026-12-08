//! A finish whose reader refuses, met from a settled key frame and from a replay's frame. Frame bytes 10 and 11 are the
//! Tree view's in a settled frame (byte 11 is 1 while the key row shows Go, and CLEAR leaves it) and the log's length in a
//! replay's, so the proof the refusal leaves is the log as it was with its last step only if the screen reads the length
//! where the frame has it. The refusal is made by patching the first bytes of eg_finish to `ld a, status / ret` once the
//! call is entered: the replay or the step before it ran on the engine as shipped. Each body runs on the stub OS and,
//! ignored, on the reference OS.

use crate::app::KERNEL_PAGE;
use crate::checkrig::WAIT;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::{VIEW, frame_at, open_tree};
use crate::try_finish::{FINISHING, to_settled};
use crate::try_open::plant;
use crate::try_pending::*;
use crate::try_refused::{Step, before_the_last_in, label_in, log_of_steps_in, number_in};
use crate::try_screen::*;
use crate::try_slow::built;
use crate::try_use::{FRAME_GOAL, appvar, log_name, model_bytes, same_log};
use mcui::{Key, SavedProof};

const LEN: usize = 10;
const GO: usize = 11;
const NOTICE: u8 = 4;
const REPLAY: u8 = 2;
const MARK: u8 = 3;
/// A status of the reader, and EG_LIBRARY.
const STATUSES: [u8; 2] = [2, 96];
const CHAIN: usize = 10;
/// The calls of eg_finish a frame spends in the key or the replay's last slice before it is pending.
const LATER: usize = 3;
/// Byte 10 of a frame that left the Tree view with rows still to draw.
const ROWS_LEFT: u8 = 3;

/// Arms the refusal at the entry of eg_finish that follows `calls` others, the key's call or a replay's first among them: the
/// bytes it replaces, to put back.
fn refuse_finish(w: &mut Walker, status: u8, calls: usize) -> Vec<u8> {
    for _ in 0..calls {
        w.list.run.run_to_on(KERNEL_PAGE, "eg_finish", WAIT);
        w.list.run.m().resume(1);
    }
    w.list.run.run_to_on(KERNEL_PAGE, "eg_finish", WAIT);
    let at = usize::from(w.list.run.shell.app.label("eg_finish") - 0x4000);
    let m = w.list.run.m();
    let was = m.read_flash(KERNEL_PAGE, at, 3);
    m.load_flash(KERNEL_PAGE, at, &[0x3E, status, 0xC9]);
    was
}

fn restore_finish(w: &mut Walker, was: &[u8]) {
    let at = usize::from(w.list.run.shell.app.label("eg_finish") - 0x4000);
    w.list.run.m().load_flash(KERNEL_PAGE, at, was);
}

/// The blit after the refusal is the notice "the saved proof is damaged" drawn by the screen itself.
#[track_caller]
fn damaged_notice(w: &mut Walker, what: &str) {
    w.list.run.reach_blit();
    let live = live_frame_of(&mut w.list);
    assert_eq!(live[PHASE], NOTICE, "{what}: the frame is the notice");
    w.list.run.pass_blit();
    w.list.run.run(300_000);
}

/// CLEAR on the notice leaves the proof; the model leaves it too and takes `cut` back.
fn leave_and_reopen(w: &mut Walker, n: usize, cut: &[u8], what: &str) {
    tap(&mut w.list, CLEAR);
    for _ in 0..400 {
        if w.list.run.top_kind() == KIND_THEOREM {
            break;
        }
        w.list.run.run(50_000);
    }
    w.list.run.run(300_000);
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}: CLEAR leaves");
    assert!(
        appvar(w, "MCWORK").is_none(),
        "{what}: the workspace is gone"
    );
    let (_, log) = appvar(w, &log_name(n)).expect("the log");
    assert_eq!(log, cut, "{what}: the log is the proof as it was");
    let depth = w.list.ui.depth();
    w.list.ui.press(Key::Clear);
    w.list.log.push(Key::Clear);
    if w.list.ui.depth() == depth {
        w.list.ui.press(Key::Clear);
        w.list.log.push(Key::Clear);
    }
    assert_eq!(w.list.ui.depth(), depth - 1, "{what}: the model leaves");
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: cut.to_vec(),
        })
        .expect("the model takes the proof");
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    tap(&mut w.list, F4);
    let label = label_in(built(), n);
    let what = format!("{what}: the reopen");
    let phases = to_settled(&mut w.list, &want, &label, &what);
    println!("{what}: frames {phases:?}");
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "{what}: not valid yet");
    same_log(w, n, &what);
}

/// The last step's key meets a finish the reader refuses, from a frame whose bytes 10 and 11 the key must zero. With `visit`
/// the frame is the one a Tree visit with the cursor on an open goal and back leaves, byte 11 at 1. Without it the frame is
/// fresh, byte 11 at 0, and byte 10 is written by hand to the rows a Tree window left to draw (3): a key cannot be tapped
/// between two formulas of the fill without the model's own fill state, so the settled frame is made to hold what leaving the
/// view mid-fill leaves.
fn a_refusal_keeps_the_proof(real: bool, step: Step, status: u8, calls: usize, visit: bool) {
    let (mut w, n) = before_the_last_in(built(), real, step);
    let what = format!("{step:?}, status {status}, after {calls} calls, visit {visit}");
    if visit {
        open_tree(&mut w, &what);
        let live = live_frame_of(&mut w.list);
        assert_eq!((live[VIEW], live[GO]), (2, 1), "{what}: Go on the key row");
        assert!(w.key(CLEAR, Key::Clear), "{what}: back");
        if matches!(step, Step::Use) {
            assert!(w.key(F2, Key::F2), "{what}: the Hyps view");
        }
    }
    if !visit {
        follow_scan(&mut w.list, &what);
        let at = frame_at(&mut w);
        w.list.run.shell.at_rest();
        w.list.run.shell.app.poke(at + LEN as u16, &[ROWS_LEFT]);
    }
    let live = live_frame_of(&mut w.list);
    assert_eq!(live[VIEW], u8::from(matches!(step, Step::Use)));
    let before = if visit { [0, 1] } else { [ROWS_LEFT, 0] };
    assert_eq!(
        live[LEN..LEN + 2],
        before,
        "{what}: bytes 10 and 11 before the key"
    );
    follow_scan(&mut w.list, &what);
    let cut = log_of_steps_in(built(), step.theorem(), &step.steps());
    w.list.ui.press(Key::Enter);
    w.list.log.push(Key::Enter);
    let want_log = model_bytes(&w).expect("the model keeps the proof");
    assert_eq!(want_log, cut, "{what}: the model's log");
    tap(&mut w.list, ENTER);
    let was = refuse_finish(&mut w, status, calls);
    let live = live_frame_of(&mut w.list);
    let phase = if calls < LATER { 1 } else { FINISHING };
    assert_eq!(live[PHASE], phase, "{what}: the frame the refusal meets");
    {
        assert_eq!(live[LEN..LEN + 2], [0, 0], "{what}: bytes 10 and 11");
    }
    damaged_notice(&mut w, &what);
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(
        log.len(),
        16 + 3 * step.steps().len(),
        "{what}: the log's length"
    );
    assert_eq!(log, cut, "{what}: the log, its count and its sum");
    restore_finish(&mut w, &was);
    leave_and_reopen(&mut w, n, &cut, &what);
}

#[test]
fn rows_left_apply_stub() {
    a_refusal_keeps_the_proof(false, Step::Apply, STATUSES[0], 0, false);
}

#[test]
fn rows_left_use_stub() {
    a_refusal_keeps_the_proof(false, Step::Use, STATUSES[1], 0, false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn rows_left_apply_real() {
    a_refusal_keeps_the_proof(true, Step::Apply, STATUSES[1], 0, false);
}

#[test]
fn tree_apply_stub() {
    a_refusal_keeps_the_proof(false, Step::Apply, STATUSES[0], 0, true);
}

#[test]
fn tree_use_stub() {
    a_refusal_keeps_the_proof(false, Step::Use, STATUSES[1], 0, true);
}

#[test]
fn tree_slice_stub() {
    a_refusal_keeps_the_proof(false, Step::Apply, STATUSES[1], LATER, true);
}

#[test]
fn tree_second_stub() {
    a_refusal_keeps_the_proof(false, Step::Use, STATUSES[0], 1, true);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn tree_slice_real() {
    a_refusal_keeps_the_proof(true, Step::Use, STATUSES[0], LATER, true);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn tree_apply_real() {
    a_refusal_keeps_the_proof(true, Step::Apply, STATUSES[1], 0, true);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn tree_use_real() {
    a_refusal_keeps_the_proof(true, Step::Use, STATUSES[0], 0, true);
}

/// A saved proof opened again whose finish is refused at the end of its replay: the frame's bytes 10 and 11 are the log's
/// length and the log is cut back to it. `long` makes the replay long enough to show the mark.
fn a_refusal_after_a_replay_cuts_the_log_to_its_length(
    real: bool,
    long: bool,
    status: u8,
    calls: usize,
) {
    let (theorem, steps): (&str, Vec<(u8, &str)>) = if long {
        let mut s: Vec<(u8, &str)> = (0..CHAIN).map(|i| (i as u8, "ru")).collect();
        s.push((CHAIN as u8, "ax"));
        s.push((CHAIN as u8 + 1, "axv"));
        ("tl", s)
    } else {
        (Step::Apply.theorem(), Step::Apply.steps())
    };
    let what = format!("replay, long {long}, status {status}, after {calls} calls");
    let n = number_in(built(), theorem);
    let bytes = log_of_steps_in(built(), theorem, &steps);
    let mut w = opened(built(), real, n);
    plant(&mut w, &log_name(n), &bytes);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: bytes.clone(),
        })
        .expect("the model takes the saved proof");
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    tap(&mut w.list, F4);
    let was = refuse_finish(&mut w, status, calls);
    let live = live_frame_of(&mut w.list);
    let phase = match (calls, long) {
        (c, false) if c < LATER => REPLAY,
        (c, true) if c < LATER => MARK,
        _ => FINISHING,
    };
    assert_eq!(live[PHASE], phase, "{what}: the frame");
    assert_eq!(
        u16::from_le_bytes([live[LEN], live[GO]]),
        bytes.len() as u16,
        "{what}: bytes 10 and 11 are the log's length"
    );
    damaged_notice(&mut w, &what);
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(log, bytes, "{what}: the log cut back to its length");
    restore_finish(&mut w, &was);
    leave_and_reopen(&mut w, n, &bytes, &what);
}

#[test]
fn replay_short_stub() {
    a_refusal_after_a_replay_cuts_the_log_to_its_length(false, false, STATUSES[0], 0);
}

#[test]
fn replay_long_stub() {
    a_refusal_after_a_replay_cuts_the_log_to_its_length(false, true, STATUSES[1], 0);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn replay_short_real() {
    a_refusal_after_a_replay_cuts_the_log_to_its_length(true, false, STATUSES[1], 0);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn replay_long_real() {
    a_refusal_after_a_replay_cuts_the_log_to_its_length(true, true, STATUSES[0], 0);
}

#[test]
fn replay_slice_stub() {
    a_refusal_after_a_replay_cuts_the_log_to_its_length(false, false, STATUSES[0], LATER);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn replay_slice_real() {
    a_refusal_after_a_replay_cuts_the_log_to_its_length(true, true, STATUSES[1], LATER);
}
