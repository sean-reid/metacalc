//! Rows of each shape entered by a scroll from either side: one pair, a full row, a row that ends on
//! column 94 and the same row a column wider, which wraps, and a row of 10 pairs of 1 column tokens, the
//! most the font allows. The row's shape is asserted from the model's layout before the scroll.

use crate::dist_more::*;
use crate::dist_real::DistRom;
use crate::dist_rig::*;
use crate::list_rig::within;
use crate::shellrig::*;
use mcui::Key;

/// The model's layout of `label` and the rows its shape asserts, each as (row, pairs on it).
fn shaped(label: &str) -> (Vec<Vec<usize>>, Vec<usize>) {
    let (_, rows) = layout_of(label);
    let pairs = |r: usize| rows[r].len();
    let tail = rows.len() - ABOVE;
    for (r, row) in rows.iter().enumerate() {
        if !(ABOVE..tail).contains(&r) {
            assert_eq!(row, &[86], "{label}: filler row {r} is one pair, 86 wide");
        }
    }
    let interest: Vec<usize> = match label {
        ONE_PAIR => {
            assert_eq!(rows.len(), 2 * ABOVE + 1);
            assert_eq!(pairs(ABOVE), 1);
            vec![ABOVE]
        }
        FULL_ROW => {
            assert_eq!(rows.len(), 2 * ABOVE + 1);
            assert!(pairs(ABOVE) >= 6, "{} pairs", pairs(ABOVE));
            let first = rows_for_next(label);
            assert!(
                line(&rows[ABOVE]) + 3 + first > 94,
                "the next pair of the pool does not fit"
            );
            vec![ABOVE]
        }
        EXACT => {
            assert_eq!(rows.len(), 2 * ABOVE + 1);
            assert!(pairs(ABOVE) >= 5);
            assert_eq!(line(&rows[ABOVE]), 94, "the last pair ends on column 94");
            vec![ABOVE]
        }
        OVER => {
            assert_eq!(rows.len(), 2 * ABOVE + 2);
            assert!(pairs(ABOVE) >= 4);
            assert_eq!(pairs(ABOVE + 1), 1, "the last pair wraps");
            assert_eq!(
                line(&rows[ABOVE]) + 3 + rows[ABOVE + 1][0],
                95,
                "line, gap and width are one over"
            );
            vec![ABOVE, ABOVE + 1]
        }
        TEN => {
            assert_eq!(rows.len(), 2 * ABOVE + 1);
            assert_eq!(pairs(ABOVE), 10);
            assert!(
                rows[ABOVE].iter().all(|&w| w == 6),
                "pairs of 1 column tokens"
            );
            let eleven = crate::dist_rig::wrap(&[6; 11]);
            assert_eq!(eleven.iter().map(Vec::len).collect::<Vec<_>>(), [10, 1]);
            vec![ABOVE]
        }
        _ => panic!("no shape {label}"),
    };
    (rows, interest)
}

/// The width of the first pair of the pool the shape's row stops before.
fn rows_for_next(label: &str) -> usize {
    let row = shape(label);
    let pool = pool();
    let next = pool[row.len()];
    crate::dist_lib::pair_width(next.0, next.1)
}

#[test]
fn a_row_of_each_shape_is_the_models_entered_by_down_and_by_up() {
    crate::frame_rig::reset_mask_counts();
    let built = built();
    let (mut partial, mut full, mut entered) = (0, 0, 0);
    for label in [ONE_PAIR, FULL_ROW, EXACT, OVER, TEN] {
        let (rows, interest) = shaped(label);
        for row in interest {
            for down in [true, false] {
                let before = if down { row - ABOVE } else { row + 1 };
                assert!(
                    before + ABOVE <= rows.len(),
                    "{label}: the scroll starts in range"
                );
                let mut walker = scrolled_to(built, label, before);
                let moved = if down {
                    press(&mut walker, DOWN, Key::Down)
                } else {
                    press(&mut walker, UP, Key::Up)
                };
                assert!(moved, "{label}: the key scrolls to enter row {row}");
                assert_eq!(
                    model_top(&walker),
                    if down { before + 1 } else { before - 1 }
                );
                let entering = if down {
                    model_top(&walker) + ABOVE - 1
                } else {
                    model_top(&walker)
                };
                assert_eq!(entering, row, "{label}: the entering row");
                leave(&mut walker);
                partial += before + 1;
                full += 1;
                entered += 1;
            }
        }
    }
    assert_eq!(entered, 12, "six rows, down and up");
    assert_walk("the shapes", partial, full);
}

const KEY_UP: u8 = 1;
const KEY_DOWN: u8 = 2;

/// The scroll that enters the row of 10 pairs of 1 column tokens, DOWN and UP, on the reference ROM: its
/// cost, more than the 186,062 to 189,085 a row of six pairs takes and under the 300,000 budget.
const TEN_DOWN_COST: u32 = 256_866;
const TEN_UP_COST: u32 = 256_804;
const SCROLL_CEILING: u32 = 300_000;

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_the_scroll_that_enters_the_row_of_ten_pairs_is_pinned() {
    let built = built();
    let (_, interest) = shaped(TEN);
    assert_eq!(interest, [ABOVE]);
    let (lib, _) = layout_of(TEN);
    let n = index_of(&lib, TEN);
    let mut dist = DistRom::new(built, 0);
    dist.open(n);
    let mut costs = Vec::new();
    for (name, code, from) in [("Down", KEY_DOWN, 0), ("Up", KEY_UP, ABOVE + 1)] {
        dist.show_row(from);
        dist.redraw();
        let (answer, cost) = dist.press(code);
        assert_eq!(answer, 1, "{name} scrolls");
        let total = cost.key + cost.draw + cost.blit;
        println!(
            "ROM, {name} entering the row of 10 pairs: {total} T-states ({:.1} ms), the key {}, the draw {}, the blit {}",
            f64::from(total) / 6000.0,
            cost.key,
            cost.draw,
            cost.blit
        );
        costs.push(total);
    }
    for (name, total, pinned) in [
        ("Down", costs[0], TEN_DOWN_COST),
        ("Up", costs[1], TEN_UP_COST),
    ] {
        assert!(total > 100_000, "{name}: the row is drawn: {total}");
        within(
            &format!("{name} entering the row of 10 pairs"),
            total,
            pinned,
        );
        assert!(
            total < SCROLL_CEILING,
            "{name}: {total} is under {SCROLL_CEILING}"
        );
    }
}
