//! Pairs with a token of 127 or 128 glyph codes: the model sets such a pair alone on a row wider than the
//! 94 pixels the screen has, the frame is the model's in a full draw and entered by a scroll, and the
//! copy of the first token at FM_SCRATCH + 128 is written as the header says, from the label file.

use crate::dist_more::*;
use crate::dist_rig::*;
use crate::dist_watch::raw_writes;
use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcemu::Write;
use mcui::Key;

const LABELS: [&str; 4] = [
    LONG_FIRST_127,
    LONG_FIRST_128,
    LONG_SECOND_127,
    LONG_SECOND_128,
];
/// The row of the long pair and the width of the screen's rows.
const ROW: usize = ABOVE;
const WIDTH: usize = 94;
const COPY: u16 = 128;

fn codes(token: &str) -> usize {
    let font = mcglyph::Font::builtin();
    font.token_glyphs(token)
        .map_or(token.chars().count(), <[String]>::len)
}

/// The codes of the long pair's two tokens, from the model, and the width of its row.
fn long_pair_shape(label: &str) -> (usize, usize, usize) {
    let (lib, rows) = layout_of(label);
    let n = index_of(&lib, label);
    let (a, b) = long_pair(label);
    assert_eq!(rows.len(), 2 * ABOVE + 1, "{label}: rows");
    assert_eq!(
        rows[ROW].len(),
        1,
        "{label}: the long pair is alone on its row"
    );
    assert!(
        rows[ROW][0] > WIDTH,
        "{label}: wider than the row: {}",
        rows[ROW][0]
    );
    let pairs: usize = rows[..ROW].iter().map(Vec::len).sum();
    assert_eq!(
        lib.dist(n)[pairs],
        (a.to_string(), b.to_string()),
        "{label}"
    );
    (codes(a), codes(b), rows[ROW][0])
}

/// Whether text row `row` of `frame` has any ink.
fn inked(frame: &[u8], row: usize) -> bool {
    frame[8 * row * 12..8 * (row + 1) * 12]
        .iter()
        .any(|&b| b != 0)
}

#[test]
fn a_pair_with_a_long_token_is_alone_on_its_row_and_each_assertion_has_the_codes_it_names() {
    let mut seen = Vec::new();
    for (label, want) in LABELS
        .into_iter()
        .zip([(127, 1), (128, 1), (1, 127), (1, 128)])
    {
        let (a, b, width) = long_pair_shape(label);
        assert_eq!((a, b), want, "{label}: the glyph codes of the two tokens");
        println!("{label}: {a} and {b} codes, the pair is {width} pixels wide on a row of {WIDTH}");
        seen.push(a.max(b));
    }
    assert_eq!(seen, [127, 128, 127, 128]);
    let mut walker = dist_of(built(), LONG_FIRST_127);
    let at = labels().ldir;
    let bytes =
        walker
            .list
            .run
            .shell
            .app
            .m
            .read_flash(crate::realos::BASE, usize::from(at - 0x4000), 2);
    assert_eq!(
        bytes,
        [0xED, 0xB0],
        "the copy is the ldir before dsw_second"
    );
    leave(&mut walker);
}

#[test]
fn a_long_pair_is_the_models_in_a_full_draw_and_entered_by_a_scroll_down_and_up() {
    crate::frame_rig::reset_mask_counts();
    let built = built();
    let (mut partial, mut full) = (0, 0);
    for label in LABELS {
        long_pair_shape(label);
        for top in [1, ROW] {
            let mut walker = scrolled_to(built, label, top);
            walker.list.run.run(600_000);
            walker.list.run.shell.power_down();
            let blits = walker.list.run.blits();
            let shown = walker.list.shown();
            walker.list.run.shell.expect_model(shown.clone(), shown);
            walker.tap(LETTER);
            let frame = walker.list.run.next_blit();
            walker.list.run.run(2_000);
            assert_eq!(
                walker.list.run.blits(),
                blits + 1,
                "{label} {top}: one frame"
            );
            walker.list.ui.press(Key::Letter('A'));
            walker.list.log.push(Key::Letter('A'));
            same_frame(
                &format!("{label} full at {top}"),
                &frame,
                &walker.list.shown(),
            );
            assert_eq!(model_top(&walker), top);
            assert!(
                inked(&frame, 1 + ROW - top),
                "{label} {top}: the pair is drawn on text row {}",
                1 + ROW - top
            );
            partial += top;
            full += 2;
        }
        for down in [true, false] {
            let before = if down { ROW - ABOVE } else { ROW + 1 };
            let mut walker = scrolled_to(built, label, before);
            let moved = if down {
                press(&mut walker, DOWN, Key::Down)
            } else {
                press(&mut walker, UP, Key::Up)
            };
            assert!(moved, "{label}: the key scrolls");
            let at = model_top(&walker);
            let entering = if down { at + ABOVE - 1 } else { at };
            assert_eq!(entering, ROW, "{label}: the long pair's row enters");
            let text = 1 + ROW - at;
            assert!(inked(&walker.list.run.frame(), text), "{label}: row drawn");
            partial += before + 1;
            full += 1;
        }
    }
    assert_walk("long tokens", partial, full);
}

/// What a draw wrote and how many far_lib_glyph calls it and the enter before it made.
struct Drawn {
    writes: Vec<Write>,
    glyphs: u16,
}

fn arm_glyph_counter(walker: &mut Walker) {
    walker.list.fail_at(0, "far_lib_glyph", 255, 0x67);
}

/// The key `down` on the Dist screen of `label`, entering the long pair's row, with the draw watched.
fn scrolled_watched(label: &str, down: bool) -> Drawn {
    let before = if down { ROW - ABOVE } else { ROW + 1 };
    let mut walker = scrolled_to(built(), label, before);
    arm_glyph_counter(&mut walker);
    let (scan, key) = if down {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    };
    walker.list.run.press(scan);
    raw_writes(&mut walker, "dist_key");
    let (writes, ..) = raw_writes(&mut walker, "dist_draw");
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(key);
    walker.list.log.push(key);
    let want = walker.list.shown();
    walker
        .list
        .run
        .shell
        .check_frame(label, Some(&want), Mask::Exact(0x7E));
    assert_eq!(walker.list.run.top_kind(), KIND_DIST);
    Drawn {
        glyphs: walker.list.fail_calls(0),
        writes,
    }
}

/// The refresh after an auto power down at first row `top`, a full draw, with the draw watched; the glyph
/// calls are the draw's and the enter's before it.
fn refreshed_watched(label: &str, top: usize) -> Drawn {
    let mut walker = scrolled_to(built(), label, top);
    walker.list.run.run(600_000);
    walker.list.run.shell.power_down();
    arm_glyph_counter(&mut walker);
    walker.list.run.press(LETTER);
    let (writes, ..) = raw_writes(&mut walker, "dist_draw");
    walker.list.run.release(LETTER);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::Letter('A'));
    walker.list.log.push(Key::Letter('A'));
    let want = walker.list.shown();
    walker
        .list
        .run
        .shell
        .check_frame(label, Some(&want), Mask::Full);
    Drawn {
        glyphs: walker.list.fail_calls(0),
        writes,
    }
}

/// The glyph codes of each pair's two tokens, by the model, for `count` pairs from the first pair of row
/// `first`.
fn walked(label: &str, first: usize, count: usize) -> Vec<(usize, usize)> {
    let (lib, rows) = layout_of(label);
    let n = index_of(&lib, label);
    let start: usize = rows[..first].iter().map(Vec::len).sum();
    lib.dist(n)[start..start + count]
        .iter()
        .map(|(a, b)| (codes(a), codes(b)))
        .collect()
}

/// The pairs of the assertion `label` by the model: every one is read by the enter and, but for the long
/// pair's, two glyphs each.
fn pairs_of(label: &str) -> usize {
    let (lib, _) = layout_of(label);
    lib.dist(index_of(&lib, label)).len()
}

struct Fm {
    base: u16,
    copy: u16,
    ldir: u16,
    token: u16,
    ink: u16,
    counts: u16,
}

fn labels() -> Fm {
    let app = built();
    let fm = Fm {
        base: app.label("FM_SCRATCH"),
        copy: app.label("DV_COPY"),
        ldir: app.label("dsw_second") - 2,
        token: app.label("dist_token"),
        ink: app.label("dist_ink"),
        counts: app.label("APP_COUNTS"),
    };
    assert_eq!(fm.copy, fm.base + COPY);
    assert_eq!(
        fm.counts,
        fm.base + 256,
        "the room after FM_SCRATCH is APP_COUNTS"
    );
    fm
}

/// The copy's writes in `writes` for the pairs walked: how many, and the lowest and highest address.
fn check_copy(label: &str, what: &str, d: &Drawn, pairs: &[(usize, usize)]) -> Vec<u16> {
    let fm = labels();
    let copy: Vec<u16> = d
        .writes
        .iter()
        .filter(|w| w.pc == fm.ldir)
        .map(|w| w.addr)
        .collect();
    let want: usize = pairs.iter().filter(|p| p.0 < 128).map(|p| p.0 + 1).sum();
    assert_eq!(copy.len(), want, "{label} {what}: bytes the copy wrote");
    assert!(
        copy.iter().all(|&a| (fm.copy..fm.copy + 128).contains(&a)),
        "{label} {what}: the copy stays inside FM_SCRATCH + 128 to + 255: {copy:04X?}"
    );
    assert!(
        d.writes
            .iter()
            .all(|w| !(fm.counts..fm.counts + 8).contains(&w.addr)),
        "{label} {what}: nothing is written past FM_SCRATCH"
    );
    copy
}

#[test]
fn the_copy_of_a_first_token_of_127_codes_runs_through_plus_255_and_no_further() {
    for down in [true, false] {
        let d = scrolled_watched(LONG_FIRST_127, down);
        let pairs = walked(LONG_FIRST_127, ROW, 1);
        assert_eq!(pairs, [(127, 1)]);
        let copy = check_copy(LONG_FIRST_127, "scroll", &d, &pairs);
        let fm = labels();
        assert_eq!(copy.len(), 128, "127 codes and the 0");
        assert_eq!(copy.iter().min(), Some(&fm.copy));
        assert_eq!(
            copy.iter().max(),
            Some(&(fm.base + 255)),
            "written through +255"
        );
        assert_eq!(
            d.glyphs, 2,
            "down {down}: two far_lib_glyph calls for a pair copied aside"
        );
    }
    let d = refreshed_watched(LONG_FIRST_127, 1);
    let pairs = walked(LONG_FIRST_127, 1, 7);
    let copy = check_copy(LONG_FIRST_127, "full draw", &d, &pairs);
    assert_eq!(copy.iter().max(), Some(&(labels().base + 255)));
    assert_eq!(
        d.glyphs as usize,
        2 * pairs_of(LONG_FIRST_127) + 2 * pairs.len(),
        "the enter's and the draw's"
    );
}

#[test]
fn a_first_token_of_128_codes_is_not_copied_and_both_tokens_are_fetched_twice() {
    for down in [true, false] {
        let d = scrolled_watched(LONG_FIRST_128, down);
        let pairs = walked(LONG_FIRST_128, ROW, 1);
        assert_eq!(pairs, [(128, 1)]);
        let copy = check_copy(LONG_FIRST_128, "scroll", &d, &pairs);
        assert!(copy.is_empty(), "down {down}: the copy wrote {copy:04X?}");
        assert_eq!(d.glyphs, 4, "down {down}: both tokens are fetched twice");
        let fm = labels();
        let at: Vec<&Write> = d
            .writes
            .iter()
            .filter(|w| (fm.copy..fm.counts).contains(&w.addr))
            .collect();
        assert!(
            !at.is_empty(),
            "the 0 ending the 128 codes is written at + 128"
        );
        assert!(
            at.iter()
                .all(|w| w.addr == fm.copy && (fm.token..fm.ink).contains(&w.pc)),
            "down {down}: the only byte at + 128 or up is the token's own 0"
        );
    }
    let d = refreshed_watched(LONG_FIRST_128, 1);
    let pairs = walked(LONG_FIRST_128, 1, 7);
    check_copy(LONG_FIRST_128, "full draw", &d, &pairs);
    assert_eq!(
        d.glyphs as usize,
        2 * pairs_of(LONG_FIRST_128) + 2 * pairs.len() + 2,
        "the long pair is read twice"
    );
}

#[test]
fn a_second_token_of_127_codes_leaves_the_copy_alone_and_one_of_128_clobbers_it_but_is_drawn_again()
{
    for (label, codes_b, glyphs) in [(LONG_SECOND_127, 127, 2), (LONG_SECOND_128, 128, 4)] {
        for down in [true, false] {
            let d = scrolled_watched(label, down);
            let pairs = walked(label, ROW, 1);
            assert_eq!(pairs, [(1, codes_b)]);
            let copy = check_copy(label, "scroll", &d, &pairs);
            let fm = labels();
            let at: Vec<&Write> = d
                .writes
                .iter()
                .filter(|w| (fm.copy..fm.counts).contains(&w.addr))
                .collect();
            let by_token = at
                .iter()
                .filter(|w| (fm.token..fm.ink).contains(&w.pc))
                .count();
            if codes_b == 127 {
                assert_eq!(copy.len(), 2, "the copy is the code of a and its 0");
                assert_eq!(
                    by_token, 0,
                    "{label}: no write at + 128 or up but the copy's"
                );
                assert_eq!(
                    d.writes
                        .iter()
                        .filter(|w| w.addr == fm.base + 127)
                        .map(|w| w.pc)
                        .filter(|pc| (fm.token..fm.ink).contains(pc))
                        .count(),
                    1,
                    "the 0 ending the second token is at + 127"
                );
            } else {
                assert_eq!(
                    copy.len(),
                    2,
                    "the copy is written before the second token is read"
                );
                assert!(
                    at.iter()
                        .any(|w| w.addr == fm.copy && (fm.token..fm.ink).contains(&w.pc)),
                    "{label}: the second token's 0 lands on the copy's first byte"
                );
                let last_copy = at.iter().rposition(|w| w.pc == fm.ldir).unwrap();
                let clobber = at
                    .iter()
                    .position(|w| w.addr == fm.copy && (fm.token..fm.ink).contains(&w.pc))
                    .unwrap();
                assert!(
                    clobber > last_copy,
                    "the second token's read comes after the copy"
                );
            }
            assert_eq!(d.glyphs, glyphs, "{label} down {down}");
        }
        let d = refreshed_watched(label, 1);
        let pairs = walked(label, 1, 7);
        check_copy(label, "full draw", &d, &pairs);
        assert_eq!(
            d.glyphs as usize,
            2 * pairs_of(label) + 2 * pairs.len() + if codes_b == 128 { 2 } else { 0 },
            "{label}: the enter's, the draw's and the long pair read again"
        );
    }
}
