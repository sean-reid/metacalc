//! The Dist screen when the reader refuses a call: in the enter the error notice goes over the theorem
//! screen, in the draw what the refusal leaves out is left out and the rest is the model's.

use crate::dist_lib::{self, SEVEN};
use crate::dist_rig::*;
use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_return::error_frames;
use crate::theorem_rig::*;
use crate::ui_support::{pack, same_frame};
use mcui::Key;
use mcui::canvas::Canvas;

fn on_theorem() -> Walker {
    let built = dist_lib::built();
    let n = index_of(&lib_of(built), SEVEN);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker
}

/// The model's frame with its title bar taken from a title of `left` and `right`.
pub fn with_title(frame: &[u8], left: &str, right: &str) -> Vec<u8> {
    let mut canvas = Canvas::default();
    canvas.title(left, right);
    let bar = pack(&canvas.into_bitmap());
    let mut out = frame.to_vec();
    out[..8 * 12].copy_from_slice(&bar[..8 * 12]);
    out
}

/// The model's frame with the rows under the title blank.
pub fn without_rows(frame: &[u8]) -> Vec<u8> {
    let mut out = frame.to_vec();
    out[8 * 12..56 * 12].fill(0);
    out
}

#[test]
fn a_refusal_in_the_enter_pushes_the_error_notice_over_the_theorem_screen() {
    crate::frame_rig::reset_mask_counts();
    let built = dist_lib::built();
    let lib = lib_of(built);
    let pairs = lib.dist(index_of(&lib, SEVEN)).len();
    assert!(pairs > 32, "{pairs} pairs take more than two runs");
    let mut refused = 0;
    for (stub, call, status) in [
        ("far_lib_record", 1, 0x61),
        ("far_lib_read", 1, 0x62),
        ("far_lib_read", 2, 0x63),
        ("far_lib_glyph", 1, 0x64),
        ("far_lib_glyph", 2, 0x65),
        ("far_lib_glyph", 41, 0x66),
    ] {
        let at = format!("{stub} at call {call}");
        let mut walker = on_theorem();
        let before = walker.list.run.frames();
        walker.list.fail_at(0, stub, call, status);
        walker.tap(F2);
        error_frames(&mut walker, 4, status, &at);
        assert!(
            walker.list.fail_calls(0) >= u16::from(call),
            "{at}: the call ran"
        );
        assert_eq!(
            walker.list.run.frames()[..3],
            before[..3],
            "{at}: the screens below"
        );
        refused += 1;
        walker.tap(CLEAR);
        let frame = walker.list.run.next_blit();
        walker.list.run.run(300_000);
        walker.list.ui.press(Key::F2);
        walker.list.ui.press(Key::Clear);
        walker.list.log.extend([Key::F2, Key::Clear]);
        same_frame(&at, &frame, &walker.list.shown());
        assert_eq!(
            walker.list.run.top_kind(),
            KIND_THEOREM,
            "{at}: the theorem is back"
        );
        assert_eq!(walker.list.run.depth(), 3);
    }
    assert_eq!(refused, 6);
    // Two frames a case have no model pair: the error notice and the theorem screen after its CLEAR.
    crate::dist_more::assert_refused("a refused enter", (refused, 2 * refused), 0, 0);
}

/// The pairs a full draw at first row 1 walks: those of rows 1 to 6 and the first of the row after them.
fn walked_from_row_1(rows: &[Vec<usize>]) -> usize {
    let shown = rows.len().min(1 + mcui::canvas::CONTENT_ROWS);
    let pairs: usize = rows[1..shown].iter().map(Vec::len).sum();
    pairs + usize::from(rows.len() > shown)
}

#[test]
fn a_refusal_in_the_scroll_draws_everything_again_and_the_frame_is_the_models() {
    let built = dist_lib::built();
    let lib = lib_of(built);
    let n = index_of(&lib, SEVEN);
    let rows = rows_of(&lib, n);
    assert!(rows.len() > 6, "{} rows scroll", rows.len());
    let walked = walked_from_row_1(&rows);
    crate::frame_rig::reset_mask_counts();
    let mut seen = Vec::new();
    for (stub, refused_at, calls, full) in [
        ("far_lib_record", 1u8, 2, true),
        ("far_lib_label", 1, 0, false),
        ("far_lib_read", 1, 1 + walked.div_ceil(16) as u16, true),
        ("far_lib_glyph", 1, 1 + 2 * walked as u16, true),
        ("far_lib_glyph", 2, 2 + 2 * walked as u16, true),
    ] {
        let mut walker = on_theorem();
        open_dist(&mut walker);
        walker.list.fail_at(0, stub, refused_at, 0x67);
        let mask = if full { Mask::Full } else { Mask::Exact(0x7E) };
        walker.list.run.shell.expect_mask(mask);
        let blits = walker.list.run.blits();
        tap(&mut walker.list, DOWN);
        let frame = walker.list.run.next_blit();
        walker.list.run.run(300_000);
        assert_eq!(walker.list.run.blits(), blits + 1, "{stub}: one frame");
        assert_eq!(
            walker.list.fail_calls(0),
            calls,
            "{stub} {refused_at}: the calls the draw made, the refused one and a full draw's"
        );
        walker.list.ui.press(Key::Down);
        assert_eq!(model_top(&walker), 1);
        same_frame(stub, &frame, &walker.list.shown());
        assert_eq!(walker.list.run.top_kind(), KIND_DIST, "{stub}");
        seen.push(ui_sent(&mut walker) == 0xFF);
    }
    assert_eq!(
        seen,
        [true, false, true, true, true],
        "the blits sent every row but for the label's, which a partial draw never reaches"
    );
    let fell_back = seen.iter().filter(|&&full| full).count();
    crate::dist_more::assert_refused(
        "a refused scroll",
        (seen.len(), seen.len()),
        seen.len() - fell_back,
        seen.len() + fell_back,
    );
}
