//! The frames of a replay on the proving screen. The host model replays at the key and has no frame for the wait, so the
//! rig composes the pending frame here from the model's own canvas: the theorem's label as the title, an ellipsis at
//! its right once the busy mark is up, a blank body and blank keys. A replay is waited for on the phase byte of the
//! frame (byte 4: 2 replaying, 3 replaying with the mark, 1 settled), and every frame before the settled one must be
//! that composed frame for its phase, in the order 2, then 3 if the mark comes.

use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_use::built;
use crate::ui_support::{pack, same_frame};
use mcui::Key;
use mcui::canvas::Canvas;

pub const PHASE: usize = 4;
pub const REPLAYING: u8 = 2;
pub const MARKED: u8 = 3;
pub const SETTLED: u8 = 1;

/// The model's pending frame of `theorem`'s proving screen, with the busy mark or without.
pub fn pending_frame(theorem: usize, mark: bool) -> Vec<u8> {
    pending_titled(lib_of(built()).label(theorem), mark)
}

/// `pending_frame` of the theorem labelled `label`.
pub fn pending_titled(label: &str, mark: bool) -> Vec<u8> {
    let mut canvas = Canvas::default();
    canvas.title(label, if mark { "\u{2026}" } else { "" });
    canvas.soft_keys([""; 5]);
    pack(&canvas.into_bitmap())
}

/// The order the phases come in: the settled one is last.
fn rank(phase: u8) -> u8 {
    if phase == SETTLED { u8::MAX } else { phase }
}

/// The top frame, read from RAM page 1 without running the machine on to rest, whatever bank the OS has mapped.
pub fn live_frame(w: &mut Walker) -> Vec<u8> {
    live_frame_of(&mut w.list)
}

/// The top frame of a lister, as `live_frame` reads a walker's.
pub fn live_frame_of(list: &mut Lister) -> Vec<u8> {
    let (stack, count) = {
        let app = &list.run.shell.app;
        (app.label("SCR_STACK"), app.label("scr_count"))
    };
    let count = list.run.peek(count, 1)[0].max(1);
    list.run.peek(stack + 16 * u16::from(count - 1), 16)
}

/// The scan of the settled Try screen on top, as the frame's phase byte and the block in MCWORK say: the entries found,
/// whether it is done and whether the title shows the mark; none when the top screen is not a settled Try frame.
pub fn scan_state(list: &mut Lister) -> Option<(u8, bool, bool)> {
    let live = live_frame_of(list);
    if live[0] != crate::try_screen::KIND_TRY || live[PHASE] != SETTLED {
        return None;
    }
    let (_, work) = crate::try_use::appvar_in(list, "MCWORK")?;
    let block = list.run.shell.app.label("EG_SIZE") as usize;
    Some((work[block + 2], work[block + 3] != 0, work[block + 6] != 0))
}

/// The next blit of a Try screen, whose frame is the replay's busy mark when its phase says so, a patch of the title
/// row, declared as the idle frame it is.
pub fn next_try_blit(list: &mut Lister) -> Vec<u8> {
    list.run.reach_blit();
    let live = live_frame_of(list);
    if live[0] == crate::try_screen::KIND_TRY && live[PHASE] == MARKED {
        list.run.shell.expect_idle_frame();
    }
    list.run.pass_blit()
}

/// Lets the scan of a settled Try screen run to its end, each frame it draws declared as an idle frame and none compared.
#[track_caller]
pub fn drain_scan(list: &mut Lister, what: &str) {
    list.run.shell.forget_model();
    for n in 0.. {
        assert!(n < 3_000, "{what}: the scan does not end");
        if !matches!(scan_state(list), Some((_, false, _))) {
            break;
        }
        list.run.reach_blit();
        list.run.shell.expect_idle_frame();
        list.run.pass_blit();
    }
    list.run.run(300_000);
}

/// Whether the settled Try screen on top never scanned its goal: the term is one the engine refuses or the arities do not
/// pack, and the list area is blank where the model lists what fits. A bare unknown says "not known yet" and is compared.
pub fn unscanned(list: &mut Lister) -> bool {
    if scan_state(list).is_none() {
        return false;
    }
    let (_, work) = crate::try_use::appvar_in(list, "MCWORK").expect("the workspace");
    let block = list.run.shell.app.label("EG_SIZE") as usize;
    work[block + 3] == 2 && work[block + 7] == 0
}

/// The scan's done byte in MCWORK: 0 while it runs, 1 once it ended, 2 for a goal it never ran for.
pub fn done_byte(list: &mut Lister) -> u8 {
    let (_, work) = crate::try_use::appvar_in(list, "MCWORK").expect("the workspace");
    work[list.run.shell.app.label("EG_SIZE") as usize + 3]
}

thread_local! {
    static WINDOW_CALLS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    static LIST_UNCOMPARED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Notes the far calls to the engine counted so far as those of the window that has just ended, before the scan's slices that
/// run after it add theirs.
pub fn note_window_calls(list: &mut Lister) {
    let calls = list.run.far_calls();
    WINDOW_CALLS.with(|c| c.set(Some(calls)));
}

/// The far calls noted at the end of the last window, once.
pub fn take_window_calls() -> Option<u32> {
    WINDOW_CALLS.with(std::cell::Cell::take)
}

/// Says that the test on this thread plants a status table the model does not hold, so the marks of the candidate rows
/// differ between the two and the list area is left out of every comparison.
pub fn leave_the_list_uncompared(on: bool) {
    LIST_UNCOMPARED.with(|c| c.set(on));
}

/// `frame` with the list area blanked when the goal was never scanned or the test leaves the list uncompared, so that
/// it compares with the model's.
pub fn without_unscanned_list(list: &mut Lister, frame: &[u8]) -> Vec<u8> {
    let mut frame = frame.to_vec();
    if unscanned(list) || LIST_UNCOMPARED.with(std::cell::Cell::get) {
        let rows = usize::from(live_frame_of(list)[9]);
        frame[12 * 8 * (2 + rows)..12 * 56].fill(0);
    }
    frame
}

/// One frame the scan drew: the frame, the entries found when it was drawn and whether the title showed the mark.
pub struct ScanFrame {
    pub frame: Vec<u8>,
    pub found: u8,
    pub mark: bool,
}

/// Follows the scan of a settled Try screen to its end, every frame it draws on the way the model's for the state it was
/// drawn in, and the last the model's whole list; the model then draws the whole list until the next landing. A screen
/// that is not a settled Try, or whose scan is done, is left as it is.
#[track_caller]
pub fn follow_scan(list: &mut Lister, what: &str) -> Vec<ScanFrame> {
    let mut seen = Vec::new();
    let mut shown: Option<Vec<u8>> = None;
    list.run.shell.forget_model();
    for n in 0.. {
        assert!(n < 3_000, "{what}: the scan does not end");
        if !matches!(scan_state(list), Some((_, false, _))) {
            break;
        }
        list.run.reach_blit();
        let (found, done, mark) = scan_state(list).expect("a settled Try screen");
        list.ui
            .set_filling(if done { None } else { Some(usize::from(found)) });
        list.ui.set_filling_mark(mark);
        let want = list.shown();
        list.run.shell.expect_idle_frame();
        if let Some(before) = shown.take() {
            list.run.shell.expect_model(before, want.clone());
        }
        let frame = list.run.pass_blit();
        let (got, wanted) = (
            without_unscanned_list(list, &frame),
            without_unscanned_list(list, &want),
        );
        same_frame(&format!("{what}: scan frame {n}"), &got, &wanted);
        shown = Some(want.clone());
        seen.push(ScanFrame {
            frame,
            found,
            mark: mark && !done,
        });
    }
    if scan_state(list).is_some() {
        list.run.run(300_000);
        list.ui.set_filling(None);
        let whole = list.shown();
        let (got, whole) = (list.run.frame(), without_unscanned_list(list, &whole));
        let got = without_unscanned_list(list, &got);
        same_frame(what, &got, &whole);
    }
    seen
}

/// The blits after a tap until the settled phase, then the frame compared with `want`: the frames and the phase byte
/// each was drawn in. A frame before the last is the composed pending frame of its phase.
#[track_caller]
pub fn settled_phases(w: &mut Walker, want: &[u8], what: &str) -> (Vec<Vec<u8>>, Vec<u8>) {
    let lib = lib_of(built());
    settled_phases_of(w, want, what, &|n| lib.label(n).to_string())
}

/// `settled_phases` for a library whose theorem `n` is labelled `label(n)`.
#[track_caller]
pub fn settled_phases_of(
    w: &mut Walker,
    want: &[u8],
    what: &str,
    label: &dyn Fn(usize) -> String,
) -> (Vec<Vec<u8>>, Vec<u8>) {
    let (frames, phases, _) = settled_scan_of(w, want, what, label);
    (frames, phases)
}

#[track_caller]
pub fn settled_scan_of(
    w: &mut Walker,
    want: &[u8],
    what: &str,
    label: &dyn Fn(usize) -> String,
) -> (Vec<Vec<u8>>, Vec<u8>, Vec<ScanFrame>) {
    let (mut frames, mut phases) = (Vec::new(), Vec::new());
    for _ in 0..40 {
        w.list.run.reach_blit();
        let live = live_frame(w);
        let phase = live[PHASE];
        if phase == MARKED {
            w.list.run.shell.expect_idle_frame();
        }
        let frame = w.list.run.pass_blit();
        let n = usize::from(live[2]) | usize::from(live[3]) << 8;
        if phase != SETTLED {
            let mark = phase == MARKED;
            assert!(phase == REPLAYING || mark, "{what}: phase {phase}");
            same_frame(
                &format!("{what}: pending frame, phase {phase}"),
                &frame,
                &pending_titled(&label(n), mark),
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
    if matches!(scan_state(&mut w.list), Some((_, true, _))) {
        w.list.ui.set_filling(None);
        let (whole, got) = (w.list.shown(), frames.last().expect("a frame"));
        let (whole, got) = if unscanned(&mut w.list) || LIST_UNCOMPARED.with(std::cell::Cell::get) {
            (
                without_unscanned_list(&mut w.list, &whole),
                without_unscanned_list(&mut w.list, got),
            )
        } else {
            (whole, got.clone())
        };
        same_frame(what, &got, &whole);
    } else {
        same_frame(what, frames.last().expect("a frame"), want);
    }
    let scan = follow_scan(&mut w.list, what);
    assert_eq!(w.list.run.depth(), w.list.ui.depth(), "{what}: depth");
    (frames, phases, scan)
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

/// What a key to the settled frame cost on the reference OS at 6 MHz: the T-states from the tap's entry to scr_key to the
/// phase turning settled, to the blit counter of the settled frame, and the phases of the frames drawn on the way.
pub struct Replayed {
    pub settled: u32,
    pub total: u32,
    pub phases: Vec<u8>,
    /// The far calls counted to the settled phase and to the settled frame's blit, 0 unless the run counts them.
    pub calls: (u32, u32),
}

/// The polls, of 2,000 T-states, a replay that goes on into a pending finish is followed for, the finish being bounded by its own cap.
const FINISH_POLLS: usize = 200_000;

/// The model has pressed `key`; the wait is on the phase byte, polled every 2,000 T-states.
pub fn timed_replay(w: &mut Walker, scan: u8, key: Key) -> Replayed {
    follow_scan(&mut w.list, "before the key");
    let (before, mut blits) = (w.list.shown(), w.list.run.blits());
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want.clone());
    let entered = crate::theorem_rig::tap(&mut w.list, scan);
    let first = w.list.run.far_calls();
    let (mut phases, mut settled, mut replaying) = (Vec::new(), None, false);
    let mut settled_calls = 0;
    let (mut polls, mut limit) = (0, 8_000);
    while polls < limit {
        polls += 1;
        w.list.run.run(2_000);
        let live = live_frame(w);
        let phase = if live[0] == crate::try_screen::KIND_TRY {
            live[PHASE]
        } else {
            0
        };
        let now = w.list.run.blits();
        if phase == crate::try_finish::FINISHING {
            limit = FINISH_POLLS;
        }
        replaying |= phase == REPLAYING || phase == MARKED || phase == crate::try_finish::FINISHING;
        if phase == SETTLED && replaying && settled.is_none() {
            settled = Some(w.list.run.m().clock());
            settled_calls = w.list.run.far_calls() - first;
            blits = now;
        }
        if now > blits && phases.last() != Some(&phase) {
            phases.push(phase);
        }
        if settled.is_some() && now > blits {
            break;
        }
        if settled.is_none() {
            blits = now;
        }
    }
    let last = live_frame(w)[PHASE];
    let settled = settled.unwrap_or_else(|| {
        panic!("never settled: phase {last} after {polls} polls, phases {phases:?}")
    });
    let end = w.list.run.m().clock();
    let calls = (settled_calls, w.list.run.far_calls() - first);
    follow_scan(&mut w.list, "the settled frame");
    Replayed {
        settled: settled.wrapping_sub(entered.clock),
        total: end.wrapping_sub(entered.clock),
        phases,
        calls,
    }
}
