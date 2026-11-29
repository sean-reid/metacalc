//! A refusal in the partial draw of a scroll, down and up, at the record, at the entering row's read and at
//! each token fetch of the entering row's first and last pair. The refused call is the partial draw's, so
//! the full draw it falls back on is not refused and leaves the model's whole frame, sent with FFh, with
//! scr_patch 0. The calls made are the refused one's number and the full draw's.

use crate::dist_lib::{self, SCROLL};
use crate::dist_more::scrolled_to;
use crate::dist_rig::*;
use crate::frame_rig::{Mask, mask_counts_of, reset_mask_counts, thread_counts};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

const READ: u16 = 16;
const STATUS: u8 = 0x67;
const DIST_DOWN: u8 = 1;
const DIST_UP: u8 = 2;

/// The pairs a full draw at first row `top` walks: those of the six rows from it and the first of the row
/// after them, when there is one.
fn walked(rows: &[Vec<usize>], top: usize) -> usize {
    let shown = rows.len().min(top + mcui::canvas::CONTENT_ROWS);
    let pairs: usize = rows[top..shown].iter().map(Vec::len).sum();
    pairs + usize::from(rows.len() > shown)
}

/// The calls a full draw makes to `stub`: the record once, a read for each 16 pairs and two glyphs a pair.
fn full_calls(stub: &str, walked: usize) -> u16 {
    match stub {
        "far_lib_record" => 1,
        "far_lib_read" => walked.div_ceil(usize::from(READ)) as u16,
        "far_lib_glyph" => 2 * walked as u16,
        _ => panic!("{stub}"),
    }
}

#[test]
fn a_refusal_in_the_partial_draw_leaves_a_full_draw_with_scr_patch_clear_in_both_directions() {
    reset_mask_counts();
    let built = dist_lib::built();
    let lib = lib_of(built);
    let rows = rows_of(&lib, index_of(&lib, SCROLL));
    let (mut cases, mut partial) = (0, 0);
    for down in [true, false] {
        let (before, after, entering) = if down { (1, 2, 2 + 5) } else { (2, 1, 1) };
        let pairs = rows[entering].len();
        assert!(
            pairs >= 3,
            "the entering row has a first and a last pair apart: {pairs}"
        );
        let w = walked(&rows, after);
        let (scan, key, back_scan, back_key, back_flag) = if down {
            (DOWN, Key::Down, UP, Key::Up, DIST_UP)
        } else {
            (UP, Key::Up, DOWN, Key::Down, DIST_DOWN)
        };
        let last = 2 * pairs as u8;
        for (stub, call) in [
            ("far_lib_record", 1u8),
            ("far_lib_read", 1),
            ("far_lib_glyph", 1),
            ("far_lib_glyph", 2),
            ("far_lib_glyph", last - 1),
            ("far_lib_glyph", last),
        ] {
            let at = format!("{stub} {call}, down {down}");
            let mut walker = scrolled_to(built, SCROLL, before);
            walker.list.fail_at(0, stub, call, STATUS);
            walker.list.run.shell.expect_mask(Mask::Full);
            let blits = walker.list.run.blits();
            tap(&mut walker.list, scan);
            let frame = walker.list.run.next_blit();
            let flag = walker.var("scr_patch");
            walker.list.run.run(300_000);
            assert_eq!(walker.list.run.blits(), blits + 1, "{at}: one frame");
            assert_eq!(
                walker.list.fail_calls(0),
                u16::from(call) + full_calls(stub, w),
                "{at}: the refused call and the full draw's"
            );
            walker.list.ui.press(key);
            walker.list.log.push(key);
            assert_eq!(model_top(&walker), after, "{at}");
            same_frame(&at, &frame, &walker.list.shown());
            assert_eq!(flag, 0, "{at}: the fallback cleared the flag");
            assert_eq!(ui_sent(&mut walker), 0xFF, "{at}: every row was sent");
            assert_eq!(walker.list.run.top_kind(), KIND_DIST, "{at}");
            walker.list.run.shell.clear_refusals();
            assert!(
                press(&mut walker, back_scan, back_key),
                "{at}: the key back"
            );
            assert_eq!(
                walker.var("scr_patch"),
                back_flag,
                "{at}: a partial draw again"
            );
            assert_eq!(ui_sent(&mut walker), 0x7E, "{at}: and a partial blit");
            assert_eq!(model_top(&walker), before);
            assert!(
                walker.list.fail_calls(0) < 255,
                "{at}: the hook never refuses again"
            );
            leave(&mut walker);
            cases += 1;
            partial += before + 1;
        }
    }
    assert_eq!(cases, 12);
    assert_eq!(
        mask_counts_of(KIND_DIST),
        crate::dist_more::dist_masks(partial, 2 * cases),
        "the Dist frames by mask: the opens and the refused frames are full"
    );
    let all = thread_counts();
    println!("refusals in the partial draw: {all:?}");
    assert_eq!(
        all.frames - all.forced,
        cases,
        "the forced draw is off for the frame each refusal decided and no other"
    );
    assert_eq!(
        all.frames - all.bounded,
        cases,
        "so is the model pair, which a refused frame is declared without"
    );
}
