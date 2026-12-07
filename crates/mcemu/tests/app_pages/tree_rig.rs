//! The Tree view of the proving screen in parts. The model draws the view at the key; the app draws the key's frame (the
//! title with the busy mark, every shown row's mark, the cursor's row inverted, the keys, the formulas blank) and then one
//! formula a frame, each in an idle call. The rig composes each of those frames from the model's settled canvas and the
//! outline's depths, and the last is the model's own. The arrows' frames are composed from the same settled frame with the rows
//! already drawn kept (tree_arrows.rs).

use crate::frame_rig::{Mask, set_forced_draw};
use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_pending::{live_frame_of, pending_titled, scan_state};
use crate::try_screen::KIND_TRY;
use crate::ui_support::same_frame;
use mcui::{Key, Standing, State};

pub const VIEW: usize = 6;
pub const BITS: usize = 10;
pub const AT: usize = 14;
pub const TOP: usize = 15;
pub const TREE: u8 = 2;
/// The patch of the idle call that draws row 0 of the window, and what the last row adds for the title: values no other
/// view's patch holds (1 to 10 and the scroll form from 80h).
pub const PATCH: u8 = 0x10;
pub const PATCH_TITLE: u8 = 0x20;
/// The rows of the window.
pub const WINDOW: usize = 6;

/// What the model holds of the Tree view on screen: its rows' depths and standings, the cursor and the first row shown.
pub struct Outline {
    pub rows: Vec<(usize, Standing)>,
    pub at: usize,
    pub top: usize,
}

impl Outline {
    /// The model's outline with the first row shown `top`.
    pub fn of(ui: &mcui::Ui, top: usize) -> Outline {
        let State::Proving { view, selected, .. } = ui.state() else {
            panic!("the model is on the proving screen");
        };
        assert_eq!(format!("{view:?}"), "Tree", "the model is in the Tree view");
        Outline {
            rows: ui.tree_rows(),
            at: selected,
            top,
        }
    }

    /// The first row the app opens a window with when the cursor is on `at`: the model's `Cursor::to(at, 6)`.
    pub fn opening_top(at: usize) -> usize {
        at.saturating_sub(WINDOW - 1)
    }

    /// How many rows the window shows.
    pub fn shown(&self) -> usize {
        self.rows.len().saturating_sub(self.top).min(WINDOW)
    }
}

/// `settled` with the formulas of the window rows from `filled` on cleared (the cursor's row inverted over its blank) and,
/// while any is, the title with the busy mark: the frame the app has drawn when `filled` formulas are in.
pub fn composed(label: &str, outline: &Outline, settled: &[u8], filled: usize) -> Vec<u8> {
    composed_mask(label, outline, settled, ((1u16 << filled) - 1) as u8)
}

/// `settled` with the formulas of the window rows not in `drawn` (bit i for row i) cleared, the cursor's row inverted over
/// its blank, and the title with the busy mark while a row is not in.
pub fn composed_mask(label: &str, outline: &Outline, settled: &[u8], drawn: u8) -> Vec<u8> {
    let mut frame = settled.to_vec();
    let mut waiting = false;
    for i in 0..outline.shown() {
        if drawn >> i & 1 == 1 {
            continue;
        }
        waiting = true;
        let (depth, _) = outline.rows[outline.top + i];
        let from = 1 + 3 * depth.min(8) + 7;
        let cursor = outline.top + i == outline.at;
        for scan in 0..8 {
            let y = 8 * (1 + i) + scan;
            for x in from..96 {
                let bit = 0x80 >> (x % 8);
                let byte = &mut frame[y * 12 + x / 8];
                if cursor && scan >= 1 {
                    *byte |= bit;
                } else {
                    *byte &= !bit;
                }
            }
        }
    }
    if waiting {
        frame[..96].copy_from_slice(&pending_titled(label, true)[..96]);
    }
    frame
}

/// The frames the app drew from the key to the settled Tree view, and how many were partial.
pub struct Fill {
    pub frames: Vec<Vec<u8>>,
    pub outline: Outline,
    /// The scan's entries found, whether it is done and whether its mark is up, when the key's frame was drawn and when the last
    /// formula was in.
    pub scan: Option<(u8, bool, bool)>,
    pub scan_first: Option<(u8, bool, bool)>,
}

impl Fill {
    /// The frames before the settled one: the key's and every formula but the last.
    pub fn partial(&self) -> usize {
        self.frames.len() - 1
    }
}

pub fn label_of(w: &mut Walker) -> String {
    let frame = live_frame_of(&mut w.list);
    let n = usize::from(frame[2]) | usize::from(frame[3]) << 8;
    lib_of(w.built).label(n).to_string()
}

/// Follows the app from the tap that drew the key's frame to the settled frame, each frame against the one composed from
/// `want`, the model's settled frame, and the mask of the rows it wrote; then the scan to its end.
#[track_caller]
pub fn follow_fill(w: &mut Walker, want: &[u8], what: &str) -> Fill {
    follow_fill_from(w, want, what, false)
}

/// `follow_fill` for a run that has already reached the entry of the key's frame's blit when `reached`.
#[track_caller]
pub fn follow_fill_from(w: &mut Walker, want: &[u8], what: &str, reached: bool) -> Fill {
    follow_fill_part(w, want, what, reached, usize::MAX)
}

/// `follow_fill_from` that leaves the app after the key's frame and `stop` formulas when the fill is longer, the rows left still
/// waiting; the frames so far are the result and the scan is not followed.
#[track_caller]
pub fn follow_fill_part(
    w: &mut Walker,
    want: &[u8],
    what: &str,
    reached: bool,
    stop: usize,
) -> Fill {
    fill_core(w, want, what, reached, stop, true)
}

/// `follow_fill` that leaves the app at the settled frame with the candidate scan still going when it was: the scan is not run on.
#[track_caller]
pub fn follow_fill_open(w: &mut Walker, want: &[u8], what: &str) -> Fill {
    fill_core(w, want, what, false, usize::MAX, false)
}

#[track_caller]
fn fill_core(
    w: &mut Walker,
    want: &[u8],
    what: &str,
    mut reached: bool,
    stop: usize,
    finish: bool,
) -> Fill {
    let _plain = set_forced_draw(false);
    if !std::mem::take(&mut reached) {
        w.list.run.reach_blit();
    }
    reached = true;
    let top = usize::from(live_frame_of(&mut w.list)[TOP]);
    let outline = Outline::of(&w.list.ui, top);
    let label = label_of(w);
    let shown = outline.shown();
    assert!(shown > 0, "{what}: the tree shows a row");
    let mut frames = Vec::new();
    let mut scan_first = None;
    for n in 0.. {
        assert!(n <= shown, "{what}: the fill does not end");
        if !std::mem::take(&mut reached) {
            w.list.run.reach_blit();
        }
        let live = live_frame_of(&mut w.list);
        assert_eq!((live[0], live[VIEW]), (KIND_TRY, TREE), "{what}: the frame");
        let left = live[BITS].count_ones() as usize;
        assert!(live[BITS] < 1 << shown, "{what}: bits past the window");
        assert_eq!(shown - left, n, "{what}: frame {n} has {n} formulas in");
        let mask = match n {
            0 => Mask::Full,
            _ => Mask::Exact(1 << n | u8::from(left == 0)),
        };
        if n == 0 {
            scan_first = scan_state(&mut w.list);
        }
        let patch = {
            let at = w.list.run.shell.app.label("scr_patch");
            w.list.run.peek(at, 1)[0]
        };
        let want_patch = match n {
            0 => 0,
            _ => PATCH + (n - 1) as u8 + if left == 0 { PATCH_TITLE } else { 0 },
        };
        assert_eq!(patch, want_patch, "{what}: the patch of frame {n}");
        w.list.run.shell.expect_mask(mask);
        let frame = w.list.run.pass_blit();
        same_frame(
            &format!("{what}: frame {n}"),
            &frame,
            &composed(&label, &outline, want, n),
        );
        frames.push(frame);
        if left == 0 {
            break;
        }
        if n == stop {
            let scan = scan_state(&mut w.list);
            return Fill {
                frames,
                outline,
                scan,
                scan_first,
            };
        }
    }
    let frame = frames.last().expect("a frame");
    same_frame(&format!("{what}: settled"), frame, want);
    assert_eq!(
        (
            live_frame_of(&mut w.list)[AT],
            live_frame_of(&mut w.list)[TOP]
        ),
        (outline.at as u8, outline.top as u8),
        "{what}: the cursor and the first row"
    );
    assert!(
        outline.top <= outline.at && outline.at < outline.top + WINDOW,
        "{what}: the cursor is in the window"
    );
    let scan = scan_state(&mut w.list);
    if finish {
        w.list.run.run(300_000);
        tree_scan(&mut w.list, what);
    }
    Fill {
        frames,
        outline,
        scan,
        scan_first,
    }
}

/// Lets the candidate scan run on under the Tree view, every frame it draws the model's for the state it was drawn in, and the
/// last the model's with the list whole.
#[track_caller]
pub fn tree_scan(list: &mut Lister, what: &str) {
    let _plain = set_forced_draw(false);
    if !matches!(scan_state(list), Some((_, false, _))) {
        return;
    }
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
        let frame = list.run.pass_blit();
        same_frame(&format!("{what}: scan frame {n}"), &frame, &want);
    }
    list.run.run(300_000);
    list.ui.set_filling(None);
    let (got, want) = (list.run.frame(), list.shown());
    same_frame(&format!("{what}: the scan's end"), &got, &want);
}

/// F5 on the app and the model from the screen the walker is on: the frames to the settled Tree view.
#[track_caller]
pub fn open_tree(w: &mut Walker, what: &str) -> Fill {
    key_to_tree(w, F5, Key::F5, what)
}

/// `key`, which the model takes as it takes F5, taps `scan` and follows the fill.
#[track_caller]
pub fn key_to_tree(w: &mut Walker, scan: u8, key: Key, what: &str) -> Fill {
    crate::try_pending::follow_scan(&mut w.list, what);
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    pause(w);
    tap(&mut w.list, scan);
    let fill = follow_fill(w, &want, what);
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}");
    assert_eq!(w.list.run.depth(), w.list.ui.depth(), "{what}: depth");
    fill
}

/// The first row shown after the cursor moves to `at`, as the model's window moves it.
pub fn reveal(top: usize, at: usize) -> usize {
    if at < top {
        at
    } else if at >= top + WINDOW {
        at + 1 - WINDOW
    } else {
        top
    }
}

/// The address of the top frame of the screen stack.
pub fn frame_at(w: &mut Walker) -> u16 {
    let (stack, count) = {
        let app = &w.list.run.shell.app;
        (app.label("SCR_STACK"), app.label("scr_count"))
    };
    let count = w.list.run.peek(count, 1)[0].max(1);
    stack + 16 * u16::from(count - 1)
}

/// The pause the reference OS needs before a key is seen again: the walker's gap, none on the stub OS.
pub fn pause(w: &mut Walker) {
    if w.gap > 0 {
        w.list.run.run(w.gap);
    }
}

/// An auto power down and a key that wakes the screen: the frame is drawn again from the key's frame and filled again.
#[track_caller]
pub fn wake(w: &mut Walker, what: &str) -> Fill {
    tree_scan(&mut w.list, what);
    w.list.run.run(600_000);
    w.list.run.shell.power_down();
    w.list.ui.press(Key::Letter('A'));
    w.list.log.push(Key::Letter('A'));
    let want = w.list.shown();
    pause(w);
    tap(&mut w.list, LETTER);
    follow_fill(w, &want, what)
}

/// The cursor of the Tree view on `row` in the model, by its arrows, and in the app by writing the frame's cursor and first row
/// shown as the model's window has them and waking the screen to draw them, which puts the window anywhere at once; the app's own
/// arrows are tree_arrows.rs's.
#[track_caller]
pub fn cursor_on(w: &mut Walker, row: usize, what: &str) -> Fill {
    tree_scan(&mut w.list, what);
    let live = live_frame_of(&mut w.list);
    assert_eq!(live[VIEW], TREE, "{what}: the Tree view");
    let (mut at, mut top) = (usize::from(live[AT]), usize::from(live[TOP]));
    while at != row {
        let key = if at < row { Key::Down } else { Key::Up };
        w.list.ui.press(key);
        w.list.log.push(key);
        at = if at < row { at + 1 } else { at - 1 };
        top = reveal(top, at);
    }
    let State::Proving { selected, .. } = w.list.ui.state() else {
        panic!("{what}: the proving screen");
    };
    assert_eq!(selected, row, "{what}: the model's cursor");
    let at_frame = frame_at(w);
    w.list.run.shell.at_rest();
    w.list
        .run
        .shell
        .app
        .poke(at_frame + AT as u16, &[row as u8, top as u8]);
    wake(w, what)
}
