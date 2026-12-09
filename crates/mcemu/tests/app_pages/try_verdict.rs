//! The verdict of a finish, V_FIN, which tyi_done and try_facts read: a finish that binds every unknown but whose verdict is
//! 0 is not valid, in the header's byte 11 (FFh) and on screen, whatever B says. Each body runs on the stub OS and, ignored,
//! on the reference OS.

use crate::app::KERNEL_PAGE;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::{power_wipe, stuck_not_valid};
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::{FRAME_GOAL, appvar, built, log_name, number};
use crate::ui_support::same_frame;
use mcui::Key;

const V_STATE: usize = 16;
const V_FIN: usize = 94;
const EG_LIVE: u8 = 0xA5;
const TITLE: usize = 12 * 8;

/// `got` and `want` equal below the title row.
#[track_caller]
fn same_body(what: &str, got: &[u8], want: &[u8]) {
    let (mut got, mut want) = (got.to_vec(), want.to_vec());
    got[..TITLE].fill(0);
    want[..TITLE].fill(0);
    same_frame(what, &got, &want);
}

/// The finished proof of `nv` on screen: the walker and its frame.
fn finished_nv(real: bool) -> (Walker, usize) {
    let n = number("nv");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::aply(&mut w, n, "ax-id2");
    (w, n)
}

fn a_zero_verdict_redraws_as_not_valid(real: bool) {
    let (_stuck, not_valid) = stuck_not_valid(real);
    let (mut w, n) = finished_nv(real);
    let finished = w.list.run.frame();
    let (at, work) = appvar(&mut w, "MCWORK").expect("the workspace");
    assert_eq!(work[V_STATE], EG_LIVE, "the session is live");
    assert_eq!(work[V_FIN], 1, "the finish's verdict is clean");
    w.list.run.shell.at_rest();
    w.list.run.shell.app.poke(at + 2 + V_FIN as u16, &[0]);
    power_wipe(&mut w);
    w.tap(LETTER);
    w.list.run.reach_blit();
    let frame = w.list.run.pass_blit();
    w.list.run.run(300_000);
    assert_ne!(frame[TITLE..], finished[TITLE..], "not the finished frame");
    same_body("the body of Not valid yet", &frame, &not_valid);
    let log = appvar(&mut w, &log_name(n)).expect("the log").1;
    assert_eq!(
        log[11], 0xFE,
        "the saved header is the finish's, not redrawn"
    );
}

#[test]
fn zero_verdict_stub() {
    a_zero_verdict_redraws_as_not_valid(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn zero_verdict_real() {
    a_zero_verdict_redraws_as_not_valid(true);
}

fn a_finish_whose_clean_verdict_is_0_leaves_ff_and_the_not_valid_frame(real: bool) {
    let (_stuck, not_valid) = stuck_not_valid(real);
    let n = number("nv");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::cursor_to(&mut w, "ax-id2");
    follow_scan(&mut w.list, "before the last step");
    let at = usize::from(w.list.run.shell.app.label("fr_clean") - 0x4000);
    let m = w.list.run.m();
    assert_eq!(
        m.read_flash(KERNEL_PAGE, at, 4),
        [0xDD, 0x36, V_FIN as u8, 1],
        "fr_clean's ld (ix+V_FIN),1"
    );
    m.load_flash(KERNEL_PAGE, at + 3, &[0]);
    tap(&mut w.list, ENTER);
    w.list.run.reach_blit();
    assert_eq!(live_frame_of(&mut w.list)[PHASE], SETTLED, "a short finish");
    let frame = w.list.run.pass_blit();
    w.list.run.run(300_000);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "no goal");
    let log = appvar(&mut w, &log_name(n)).expect("the log").1;
    assert_eq!(log[11], 0xFF, "the header says unfinished");
    same_body("the body of Not valid yet", &frame, &not_valid);
}

#[test]
fn clean_verdict_zero_stub() {
    a_finish_whose_clean_verdict_is_0_leaves_ff_and_the_not_valid_frame(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn clean_verdict_zero_real() {
    a_finish_whose_clean_verdict_is_0_leaves_ff_and_the_not_valid_frame(true);
}
