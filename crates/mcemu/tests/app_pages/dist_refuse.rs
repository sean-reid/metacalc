//! A refusal inside the draw's walk: the frame is the model's pairs up to the one the reader refused,
//! built here from the header's rule (the pairs before it whole and nothing of it), not from the Z80's
//! own output.

use crate::app::Built;
use crate::checkrig::WAIT;
use crate::dist_lib::{self, SCROLL};
use crate::dist_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::{pack, same_frame};
use mcglyph::{Bitmap, Font, Item, Pad, place};
use mcui::Key;
use mcui::canvas::{CONTENT_ROWS, Canvas, MARGIN, TEXT_WIDTH};
use mcui::data::Lib;

/// A pair's ink as the screen draws it: the first token, the comma one column after it, and the second token
/// one column after the comma.
fn pair_ink(a: &str, b: &str) -> Bitmap {
    let font = Font::builtin();
    let ink = |t: &str| font.token_bitmap(t).unwrap_or_else(|| font.text(t));
    let (a, b, comma) = (ink(a), ink(b), font.text(","));
    let mut out = Bitmap::new(a.width() + comma.width() + b.width() + 2, font.height());
    out.blit(&a, 0, 0);
    out.blit(&comma, a.width() + 1, 0);
    out.blit(&b, a.width() + comma.width() + 2, 0);
    out
}

/// The rows of assertion `n` as (row, pair) for every pair, by the model's place.
pub fn placed(lib: &Lib, n: usize) -> Vec<(usize, usize, usize)> {
    let pairs = lib.dist(n);
    let items: Vec<Item> = pairs
        .iter()
        .map(|(a, b)| Item {
            width: pair_ink(a, b).width(),
            pad: Pad {
                before: true,
                ..Pad::default()
            },
        })
        .collect();
    let mut out = Vec::new();
    for (r, line) in place(&items, TEXT_WIDTH).iter().enumerate() {
        for t in &line.tokens {
            out.push((r, t.index, t.x));
        }
    }
    out
}

/// The model's Dist frame at first row `top` when the walk stops at pair `q`: every pair before `q` in the
/// six rows from `top`, whole, and nothing of `q` or after it, whichever of its tokens was refused.
pub fn stopped_at(lib: &Lib, n: usize, top: usize, q: usize) -> Vec<u8> {
    let pairs = lib.dist(n);
    let mut canvas = Canvas::default();
    canvas.title(lib.label(n), &format!("dv {}", pairs.len()));
    for (r, p, x) in placed(lib, n) {
        if p >= q || r < top || r >= top + CONTENT_ROWS {
            continue;
        }
        let (a, b) = &pairs[p];
        canvas.blit(&pair_ink(a, b), MARGIN + x, 1 + r - top);
    }
    canvas.soft_keys(["", "", "", "", ""]);
    pack(&canvas.into_bitmap())
}

/// `stopped_at` for the pair `q` reached with `drawn` of its parts on the canvas: 0 for none, 1 for the first
/// token and the comma after it, as the header says a refused read of the second token leaves them.
pub fn stopped_inside(lib: &Lib, n: usize, top: usize, q: usize, drawn: usize) -> Vec<u8> {
    let pairs = lib.dist(n);
    let font = Font::builtin();
    let ink = |t: &str| font.token_bitmap(t).unwrap_or_else(|| font.text(t));
    let mut canvas = Canvas::default();
    canvas.title(lib.label(n), &format!("dv {}", pairs.len()));
    for (r, p, x) in placed(lib, n) {
        if p > q || r < top || r >= top + CONTENT_ROWS {
            continue;
        }
        let (a, b) = &pairs[p];
        let at = (MARGIN + x, 1 + r - top);
        if p < q {
            canvas.blit(&pair_ink(a, b), at.0, at.1);
        } else if drawn > 0 {
            let first = ink(a);
            canvas.blit(&first, at.0, at.1);
            canvas.blit(&font.text(","), at.0 + first.width() + 1, at.1);
        }
    }
    canvas.soft_keys(["", "", "", "", ""]);
    pack(&canvas.into_bitmap())
}

/// The index of the first pair of row `row`.
pub fn first_of_row(lib: &Lib, n: usize, row: usize) -> usize {
    placed(lib, n)
        .iter()
        .find(|(r, ..)| *r == row)
        .map(|(_, p, _)| *p)
        .expect("the row has a pair")
}

/// The pair `q`'s number in its row and the row's pairs.
pub fn row_position(lib: &Lib, n: usize, q: usize) -> (usize, usize) {
    let all = placed(lib, n);
    let (row, _, _) = all.iter().find(|(_, p, _)| *p == q).copied().unwrap();
    let first = all.iter().position(|(r, _, _)| *r == row).unwrap();
    (row, q - first)
}

/// Opens the Dist screen of SCROLL, scrolls it to first row `top`, takes an auto power down and brings the
/// screen back with a key it ignores, so that the draw is a full one, and refuses the `call`th far_lib_glyph or
/// far_lib_read that draw makes. Returns the frame that draw blits.
fn refused_draw(
    built: &'static Built,
    label: &str,
    (stub, call): (&str, u8),
    top: usize,
) -> Vec<u8> {
    let lib = lib_of(built);
    let n = index_of(&lib, label);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    open_dist(&mut walker);
    for _ in 0..top {
        assert!(press(&mut walker, DOWN, Key::Down));
    }
    walker.list.run.run(600_000);
    walker.list.run.shell.power_down();
    let blits = walker.list.run.blits();
    walker.tap(LETTER);
    let draw = walker.list.run.shell.app.label("dist_draw");
    walker.list.run.run_to_addr("dist_draw", draw, WAIT);
    assert_eq!(
        walker.var("scr_patch"),
        0,
        "{stub} {call}: the refresh's draw is a full one"
    );
    walker.list.fail_at(0, stub, call, 0x67);
    let frame = walker.list.run.next_blit();
    walker.list.run.run(300_000);
    assert_eq!(
        walker.list.run.blits(),
        blits + 1,
        "{stub} {call}: one frame"
    );
    assert_eq!(
        walker.list.fail_calls(0),
        u16::from(call),
        "{stub}: the refused call was the last the draw made"
    );
    walker.list.ui.press(Key::Letter('A'));
    walker.list.log.push(Key::Letter('A'));
    assert_eq!(model_top(&walker), top);
    assert_eq!(walker.list.run.top_kind(), KIND_DIST);
    frame
}

#[test]
fn a_refused_token_in_the_middle_of_a_row_stops_the_walk_with_the_pairs_before_it_drawn() {
    crate::frame_rig::reset_mask_counts();
    let built = dist_lib::built();
    let lib = lib_of(built);
    let n = index_of(&lib, SCROLL);
    let top = 1;
    let q = {
        let all = placed(&lib, n);
        all.iter()
            .find(|(r, p, _)| *r == 3 && row_position(&lib, n, *p).1 == 2)
            .map(|(_, p, _)| *p)
            .expect("the third pair of row 3")
    };
    let (row, at) = row_position(&lib, n, q);
    assert_eq!(
        (row, at),
        (3, 2),
        "the pair is in the middle of a row of six"
    );
    let first = first_of_row(&lib, n, top);
    assert!(first > 0, "pairs sit above the rows shown");
    let before = 2 * (q - first);
    assert_eq!(before, 2 * (6 + 6 + 2), "two glyph calls a pair from row 1");
    let want = stopped_at(&lib, n, top, q);
    let mut checked = 0;
    for (what, call) in [("first token", before + 1), ("second token", before + 2)] {
        let got = refused_draw(built, SCROLL, ("far_lib_glyph", call as u8), top);
        same_frame(what, &got, &want);
        checked += 1;
    }
    assert_eq!(checked, 2);
    crate::dist_more::assert_refused("a refused token", (checked, checked), checked, 2 * checked);
    assert_ne!(
        want,
        stopped_at(&lib, n, top, q + 1),
        "the refused pair is ink the frames tell apart"
    );
    assert_ne!(
        want,
        stopped_at(&lib, n, top, q - 1),
        "so is the pair before it"
    );
}

#[test]
fn a_refused_second_read_stops_the_walk_sixteen_pairs_after_the_first_row_shown() {
    crate::frame_rig::reset_mask_counts();
    let built = dist_lib::built();
    let lib = lib_of(built);
    let n = index_of(&lib, SCROLL);
    let top = 1;
    let pairs = lib.dist(n).len();
    assert!(pairs > 32, "{pairs} pairs take three reads");
    let first = first_of_row(&lib, n, top);
    let (row, _) = row_position(&lib, n, first + 16);
    assert!(
        (top..top + CONTENT_ROWS).contains(&row),
        "the second read is for a pair in row {row}, inside the rows drawn"
    );
    let got = refused_draw(built, SCROLL, ("far_lib_read", 2), top);
    let want = stopped_at(&lib, n, top, first + 16);
    same_frame("the second read", &got, &want);
    crate::dist_more::assert_refused("a refused read", (1, 1), 1, 2);
    assert_ne!(
        want,
        stopped_at(&lib, n, top, first + 32),
        "the pairs after the refusal are not drawn"
    );
}

#[test]
fn a_refused_read_of_a_long_pairs_second_token_leaves_its_first_token_and_the_comma_drawn() {
    use crate::dist_more::{self, LONG_FIRST_128, LONG_SECOND_128};
    crate::frame_rig::reset_mask_counts();
    let built = dist_more::built();
    let top = 1;
    let mut checked = 0;
    for label in [LONG_FIRST_128, LONG_SECOND_128] {
        let lib = lib_of(built);
        let n = index_of(&lib, label);
        let q = lib.dist(n).len() / 2;
        let (row, at) = row_position(&lib, n, q);
        assert_eq!(
            (row, at),
            (dist_more::ABOVE, 0),
            "{label}: the long pair is alone on its row"
        );
        assert!(
            row < top + CONTENT_ROWS,
            "{label}: its row is in the window"
        );
        let before = 2 * (q - first_of_row(&lib, n, top));
        assert_eq!(
            before,
            2 * (dist_more::ABOVE - top),
            "{label}: two glyph calls a pair before it"
        );
        let placing = before + 2;
        let nothing = stopped_inside(&lib, n, top, q, 0);
        let part = stopped_inside(&lib, n, top, q, 1);
        assert_ne!(
            nothing, part,
            "{label}: the first token and the comma are ink"
        );
        assert_ne!(
            nothing,
            stopped_at(&lib, n, top, q + 1),
            "{label}: so is the pair"
        );
        for (what, call, want) in [
            ("the first token read again", placing + 1, &nothing),
            ("the second token read again", placing + 2, &part),
        ] {
            let got = refused_draw(built, label, ("far_lib_glyph", call as u8), top);
            same_frame(&format!("{label}, {what}"), &got, want);
            checked += 1;
        }
    }
    assert_eq!(checked, 4);
    dist_more::assert_refused(
        "a refused re-read",
        (checked, checked),
        checked,
        2 * checked,
    );
}
