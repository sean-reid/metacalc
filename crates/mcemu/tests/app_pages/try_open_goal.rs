//! The goal byte of the frame an open draws first. A saved proof whose header says FEh (finished) names no goal to open on,
//! so the frame holds FFh, whether the steps close the proof or leave goals open; FEh in the byte would be rescued later by
//! the replay's own landing and could not be seen from the settled frame. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::kept;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::{FRAME_GOAL, number};
use mcui::Key;

/// Opens `theorem` with the saved steps and the header goal FEh, and reads the goal byte of every frame drawn to the settled
/// one. Returns the byte of the first frame and the settled frame's.
fn goal_bytes(real: bool, theorem: &str, steps: &[(u8, &str)]) -> (u8, u8) {
    let words: Vec<(u8, u16)> = steps
        .iter()
        .map(|&(goal, label)| (goal, number(label) as u16))
        .collect();
    let (mut w, _, _) = kept(real, theorem, 0xFE, &words);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    tap(&mut w.list, F4);
    let mut bytes = Vec::new();
    for _ in 0..40 {
        w.list.run.reach_blit();
        let live = live_frame_of(&mut w.list);
        if live[PHASE] == MARKED {
            w.list.run.shell.expect_idle_frame();
        }
        bytes.push(live[FRAME_GOAL]);
        w.list.run.pass_blit();
        if live[PHASE] == SETTLED {
            w.list.run.run(300_000);
            let settled = w.frame()[FRAME_GOAL];
            assert!(
                bytes[..bytes.len() - 1].iter().all(|&b| b == 0xFF),
                "{theorem}: the frames before the settled one hold FFh: {bytes:02X?}"
            );
            return (bytes[0], settled);
        }
    }
    panic!("{theorem}: never settled");
}

fn a_finished_header_opens_with_ff_in_the_goal_byte(real: bool) {
    let (first, settled) = goal_bytes(real, "nv", &[(0x80, "rule"), (0x81, "ax-id2")]);
    assert_eq!(first, 0xFF, "a closed proof: the first frame's goal byte");
    assert_eq!(settled, 0xFF, "a closed proof: no goal is open");
    let (first, settled) = goal_bytes(real, "two", &[(0x80, "ax-mp")]);
    assert_eq!(first, 0xFF, "open goals: the first frame's goal byte");
    assert_ne!(settled, 0xFF, "open goals: a goal is open");
    assert_ne!(settled, 0xFE, "open goals: the goal is a goal");
}

#[test]
fn goal_byte_stub() {
    a_finished_header_opens_with_ff_in_the_goal_byte(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn goal_byte_real() {
    a_finished_header_opens_with_ff_in_the_goal_byte(true);
}
