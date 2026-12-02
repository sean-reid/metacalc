//! The frames of a replay on the proving screen. The host model replays at the key and has no frame for the wait, so the
//! rig composes the pending frame here from the model's own canvas: the theorem's label as the title, an ellipsis at
//! its right once the busy mark is up, a blank body and blank keys. A replay is waited for on the phase byte of the
//! frame (byte 4: 2 replaying, 3 replaying with the mark, 1 settled), and every frame before the settled one must be
//! that composed frame for its phase, in the order 2, then 3 if the mark comes.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_use::{built, number};
use crate::ui_support::{pack, same_frame};
use mcui::canvas::Canvas;
use mcui::Key;

pub const PHASE: usize = 4;
pub const REPLAYING: u8 = 2;
pub const MARKED: u8 = 3;
pub const SETTLED: u8 = 1;

/// The model's pending frame of `theorem`'s proving screen, with the busy mark or without.
pub fn pending_frame(theorem: usize, mark: bool) -> Vec<u8> {
    let lib = lib_of(built());
    let mut canvas = Canvas::default();
    canvas.title(lib.label(theorem), if mark { "\u{2026}" } else { "" });
    canvas.soft_keys([""; 5]);
    pack(&canvas.into_bitmap())
}

/// The order the phases come in: the settled one is last.
fn rank(phase: u8) -> u8 {
    if phase == SETTLED { u8::MAX } else { phase }
}

/// The top frame, read without running the machine on to rest.
pub fn live_frame(w: &mut Walker) -> Vec<u8> {
    let app = &mut w.list.run.shell.app;
    let stack = app.label("SCR_STACK");
    let count = app.peek(app.label("scr_count"), 1)[0];
    app.m.read_ram(stack + 16 * u16::from(count - 1), 16)
}

/// The blits after a tap until the settled phase, then the frame compared with `want`: the frames and the phase byte
/// each was drawn in. A frame before the last is the composed pending frame of its phase.
#[track_caller]
pub fn settled_phases(w: &mut Walker, want: &[u8], what: &str) -> (Vec<Vec<u8>>, Vec<u8>) {
    let (mut frames, mut phases) = (Vec::new(), Vec::new());
    for _ in 0..40 {
        let frame = w.list.run.next_blit();
        let live = live_frame(w);
        let phase = live[PHASE];
        let n = usize::from(live[2]) | usize::from(live[3]) << 8;
        if phase != SETTLED {
            let mark = phase == MARKED;
            assert!(phase == REPLAYING || mark, "{what}: phase {phase}");
            same_frame(
                &format!("{what}: pending frame, phase {phase}"),
                &frame,
                &pending_frame(n, mark),
            );
        }
        assert!(
            phases.last().is_none_or(|&last| rank(last) < rank(phase)),
            "{what}: phases {phases:?} then {phase}"
        );
        frames.push(frame);
        phases.push(phase);
        if phase == SETTLED {
            break;
        }
    }
    assert_eq!(phases.last(), Some(&SETTLED), "{what}: never settled");
    same_frame(what, frames.last().expect("a frame"), want);
    w.list.run.run(300_000);
    assert_eq!(w.list.run.depth(), w.list.ui.depth(), "{what}: depth");
    (frames, phases)
}

/// The blits after a tap until the settled frame equal to `want`, checked.
#[track_caller]
pub fn settled(w: &mut Walker, want: &[u8], what: &str) -> Vec<Vec<u8>> {
    settled_phases(w, want, what).0
}

/// Undo for the app and the model, waiting for the replay to settle: the phase byte of every frame drawn.
#[track_caller]
pub fn undo_phases(w: &mut Walker, what: &str) -> Vec<u8> {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    settled_phases(w, &want, what).1
}

/// Undo for the app and the model, which waits for the replay to settle. Returns how many frames the app drew.
#[track_caller]
pub fn undo_settled(w: &mut Walker, what: &str) -> usize {
    undo_phases(w, what).len()
}
