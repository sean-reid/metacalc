//! A read of the Dist screen that crosses 10000h: the entering row's of a scroll down and up, and the first
//! reads of a full draw at a first row that is not 0. The record is moved by hand as dist_straddle.rs does,
//! so that the boundary falls between two pairs of row 6, or between the two bytes of one, and the
//! crossing is asserted from the record's address and the app's own row table.

use crate::app::*;
use crate::dist_lib::{all_pairs, variables};
use crate::dist_more::{assert_walk, scrolled_to};
use crate::dist_rig::*;
use crate::dist_straddle::{Crossing, crossing};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;
use std::sync::OnceLock;

const BOUNDARY: usize = 0x10000;
/// The row the boundary falls inside, which both scrolls enter.
const ROW: usize = 6;
/// Pairs of a row and pairs a read takes.
const PER_ROW: usize = 6;
const RUN: usize = 16;

/// Pairs before the boundary in the first case: three pairs into row 6.
const ALIGNED: usize = 2 * (ROW * PER_ROW + 3);
/// One byte further back: the boundary splits a pair's two ids.
const SPLIT: usize = ALIGNED + 1;

fn build(back: usize, name: &str) -> (Crossing, &'static Built) {
    let pairs = all_pairs(&variables()[..14]);
    assert_eq!(pairs.len(), 91);
    let c = crossing(back, pairs);
    let built = around(name, &c.library);
    (c, built)
}

fn aligned() -> &'static (Crossing, &'static Built) {
    static CELL: OnceLock<(Crossing, &'static Built)> = OnceLock::new();
    CELL.get_or_init(|| build(ALIGNED, "dist-rows-aligned"))
}

fn split() -> &'static (Crossing, &'static Built) {
    static CELL: OnceLock<(Crossing, &'static Built)> = OnceLock::new();
    CELL.get_or_init(|| build(SPLIT, "dist-rows-split"))
}

/// The app's row table after the enter: the first pair of each row and the pair count after the last.
fn table(walker: &mut Walker) -> Vec<usize> {
    let app = &walker.list.run.shell.app;
    let at = app.label("DV_TABLE");
    let bytes = walker.list.run.peek(at, 2 * 24);
    bytes
        .chunks(2)
        .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
        .collect()
}

/// Whether a read of `pairs` pairs from pair `first` of the list at `list` has bytes on both sides of 10000h.
fn crosses(list: usize, first: usize, pairs: usize) -> bool {
    let (from, to) = (list + 2 * first, list + 2 * (first + pairs));
    from < BOUNDARY && to > BOUNDARY
}

/// The first pair and the pair count of every read a full draw at first row `top` makes: runs of 16 from
/// the first row's first pair, as far as the walk reaches, which is the first pair of the row after the six.
fn reads_at(starts: &[usize], top: usize) -> Vec<(usize, usize)> {
    let first = starts[top];
    let stop = starts[top + 6] + 1;
    let mut out = Vec::new();
    let mut at = first;
    while at < stop {
        let take = RUN.min(starts[starts.len() - 1] - at);
        out.push((at, take));
        at += RUN;
    }
    out
}

/// What the model and the app agree on for the case: the library crosses, and the table's starts.
fn opened(case: &'static (Crossing, &'static Built), what: &str) -> (Vec<usize>, Walker) {
    let (c, built) = case;
    let lib = lib_of(built);
    assert_eq!(lib.label(c.n), "dvcarry");
    let rows = rows_of(&lib, c.n);
    assert_eq!(rows.len(), 16, "{what}: rows");
    assert!(rows[..15].iter().all(|r| r.len() == PER_ROW), "{what}");
    let mut walker = dist_of(built, "dvcarry");
    let starts = table(&mut walker);
    let model: Vec<usize> = (0..=rows.len())
        .map(|r| rows[..r].iter().map(Vec::len).sum())
        .collect();
    assert_eq!(
        starts[..model.len()],
        model[..],
        "{what}: the app's row table"
    );
    assert!(
        c.first < BOUNDARY && c.last >= BOUNDARY,
        "{what}: the list crosses"
    );
    (model, walker)
}

#[test]
fn the_entering_row_of_a_scroll_down_and_up_is_read_across_10000h_and_is_the_models() {
    crate::frame_rig::reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    for (case, what, back) in [
        (aligned(), "between two pairs", ALIGNED),
        (split(), "inside a pair", SPLIT),
    ] {
        let (c, built) = case;
        assert_eq!(BOUNDARY - c.first, back, "{what}: where the list starts");
        let (starts, mut walker) = opened(case, what);
        leave(&mut walker);
        full += 1;
        let reads: Vec<usize> = (0..16)
            .filter(|&r| crosses(c.first, starts[r], starts[r + 1] - starts[r]))
            .collect();
        assert_eq!(reads, [ROW], "{what}: the rows whose own read crosses");
        for (row, tag) in [(ROW, "across"), (ROW + 1, "after")] {
            for down in [true, false] {
                let before = if down { row - 5 - 1 } else { row + 1 };
                let mut walker = scrolled_to(built, "dvcarry", before);
                let moved = if down {
                    press(&mut walker, DOWN, Key::Down)
                } else {
                    press(&mut walker, UP, Key::Up)
                };
                assert!(moved, "{what}: the key scrolls");
                let top = model_top(&walker);
                assert_eq!(
                    if down { top + 5 } else { top },
                    row,
                    "{what}, {tag}: the entering row"
                );
                leave(&mut walker);
                partial += before + 1;
                full += 1;
            }
        }
    }
    assert_walk("the entering row across 10000h", partial, full);
}

#[test]
fn a_full_draw_at_a_first_row_above_0_reads_across_10000h_in_its_first_or_second_read() {
    crate::frame_rig::reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    for (case, what) in [(aligned(), "between two pairs"), (split(), "inside a pair")] {
        let (c, built) = case;
        let (starts, mut walker) = opened(case, what);
        leave(&mut walker);
        full += 1;
        for (top, crossing_read) in [(ROW, Some(0)), (3, Some(1)), (ROW + 1, None)] {
            let reads = reads_at(&starts, top);
            let across: Vec<usize> = reads
                .iter()
                .enumerate()
                .filter(|&(_, &(at, n))| crosses(c.first, at, n))
                .map(|(i, _)| i)
                .collect();
            assert_eq!(
                across,
                crossing_read.into_iter().collect::<Vec<_>>(),
                "{what} at {top}: the read that crosses, of {reads:?}"
            );
            let mut walker = scrolled_to(built, "dvcarry", top);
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
                "{what} at {top}: one frame"
            );
            walker.list.ui.press(Key::Letter('A'));
            walker.list.log.push(Key::Letter('A'));
            same_frame(&format!("{what} at {top}"), &frame, &walker.list.shown());
            assert_eq!(model_top(&walker), top);
            leave(&mut walker);
            partial += top;
            full += 2;
        }
    }
    assert_walk("a full draw across 10000h", partial, full);
}
