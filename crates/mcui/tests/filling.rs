//! The candidate list as the calculator draws it while its scan is still running: the rows found
//! so far, the busy mark where the count of open goals is, and the cursor inside the rows found.

mod support;

use mcglyph::Bitmap;
use mcui::Key::*;
use mcui::{Ui, View};
use support::kit::{at, try_open};
use support::{LOGIC, bare_bytes, check_frame, press, proving_bytes, title_is, ui_over};

fn calc(bytes: Vec<u8>, label: &str) -> Ui {
    let mut ui = ui_over(bytes, &[], &[]);
    ui.set_finish(false);
    ui.set_keys(false);
    ui.set_database_order(true);
    try_open(&mut ui, label);
    ui
}

const LIST_FIRST_ROW: usize = 3;
const LIST_ROWS: usize = 4;

/// Whether the rows of `a` and `b` from pixel row `from` up to `to` are the same.
fn same_rows(a: &Bitmap, b: &Bitmap, from: usize, to: usize) -> bool {
    (from..to).all(|y| (0..96).all(|x| a.get(x, y) == b.get(x, y)))
}

fn blank_rows(frame: &Bitmap, from: usize, to: usize) -> bool {
    (from..to).all(|y| (0..96).all(|x| !frame.get(x, y)))
}

#[test]
fn a_list_still_filling_shows_the_rows_found_and_the_mark_in_the_title() {
    let mut ui = calc(proving_bytes(), "tmany");
    let full = ui.frame();
    assert!(title_is(&full, "tmany", "1 open"), "the settled title");
    let mut seen = Vec::new();
    for n in [0usize, 1, 3, 4, 12] {
        ui.set_filling(Some(n));
        let frame = ui.frame();
        assert!(title_is(&frame, "tmany", "\u{2026}"), "{n}: the mark");
        let (top, shown) = (8 * LIST_FIRST_ROW, n.min(LIST_ROWS));
        assert!(
            same_rows(&frame, &full, 8, top),
            "{n}: the goal and hyps rows"
        );
        assert!(
            same_rows(&frame, &full, top, top + 8 * shown),
            "{n}: the first {shown} rows are the full list's"
        );
        assert!(
            blank_rows(&frame, top + 8 * shown, top + 8 * LIST_ROWS),
            "{n}: nothing below the rows found"
        );
        assert!(same_rows(&frame, &full, 56, 64), "{n}: the keys");
        seen.push((n, shown));
        if n == 3 {
            check_frame(&frame, "proving-filling-three");
        }
        if n == 0 {
            check_frame(&frame, "proving-filling-none");
        }
    }
    assert_eq!(seen.len(), 5);
    ui.set_filling(None);
    assert_eq!(ui.frame(), full, "the whole list is the settled frame");
}

#[test]
fn the_cursor_and_the_candidate_act_inside_the_rows_found() {
    let mut ui = calc(proving_bytes(), "tmany");
    ui.set_filling(Some(2));
    assert_eq!(at(&ui).candidate.as_deref(), Some("ax-mp"));
    press(&mut ui, &[Down; 6]);
    assert_eq!(
        at(&ui).candidate.as_deref(),
        Some("a1i"),
        "Down stops at the last row found"
    );
    ui.set_filling(Some(0));
    assert_eq!(at(&ui).candidate, None, "no row found, no candidate");
    ui.set_filling(None);
    assert_eq!(at(&ui).candidate.as_deref(), Some("a1i"));
    assert_eq!(at(&ui).view, View::Candidates);
}

#[test]
fn a_goal_with_no_candidates_says_so_only_once_the_list_is_whole() {
    let mut ui = calc(bare_bytes(), "th");
    let whole = ui.frame();
    ui.set_filling(Some(0));
    let filling = ui.frame();
    assert!(title_is(&filling, "th", "\u{2026}"));
    assert!(
        blank_rows(
            &filling,
            8 * LIST_FIRST_ROW,
            8 * (LIST_FIRST_ROW + LIST_ROWS)
        ),
        "a list that is still filling says nothing"
    );
    assert!(
        !blank_rows(&whole, 8 * LIST_FIRST_ROW, 8 * (LIST_FIRST_ROW + LIST_ROWS)),
        "a whole empty list says no candidates"
    );
    let _ = LOGIC;
}
