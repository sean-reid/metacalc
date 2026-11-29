//! Scrolls and page moves of the sections screen's partial draw that its first tests leave out: a
//! scroll whose entering title the reader refuses, a scroll with a cut or an indented title on the old
//! cursor row, and a page move straight after a move of either kind. Every frame goes through the rig's
//! checks (frame_rig.rs).

use crate::frame_rig::*;
use crate::sections_partial::{ROWS, STAGE, TITLES, at, opened, place, press, sent};
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::ui_support::same_frame;
use mcui::canvas::Call;
use mcui::{Key, Ui};

/// The frame with text row `row` as an empty row that holds the cursor: the inverted blank the draw
/// leaves for a title the reader refuses.
fn inverted_empty(mut frame: Vec<u8>, row: usize) -> Vec<u8> {
    for y in 8 * row..8 * (row + 1) {
        let ink = if y % 8 == 0 { 0x00 } else { 0xFF };
        frame[12 * y..12 * (y + 1)].fill(ink);
    }
    frame
}

fn key_of(down: bool) -> (u8, Key) {
    if down {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    }
}

/// The scroll `down` from (`cursor`, `top`), the entering title's read refused, with the rig's checks on
/// the way: the frame is the model's but for the entering row, which is an empty inverted row, and it is
/// the frame a forced full draw makes when that draw is refused the same row.
fn refused_scroll(down: bool, cursor: usize, top: usize) {
    let entering = if down { 6 } else { 1 };
    let mut walker = opened();
    let list = &mut walker.list;
    place(list, cursor, top);
    list.run.shell.finish_frame();
    list.fail_at(0, "far_lib_title", 1, 0x42);
    list.run.shell.expect_mask(Mask::Exact(0x7F));
    let (scan, key) = key_of(down);
    list.tap(scan);
    list.ui.press(key);
    list.log.push(key);
    let frame = list.run.next_blit();
    list.run.run(2_000);
    assert_eq!(
        list.fail_calls(0),
        1,
        "a scrolled draw reads the entering row's title and no other"
    );
    let want_top = if down { top + 1 } else { top - 1 };
    assert_eq!(
        at(list),
        (if down { cursor + 1 } else { cursor - 1 }, want_top)
    );
    let model = list.shown();
    let stated = inverted_empty(model.clone(), entering);
    assert_ne!(stated, model, "the model's entering row has text to lose");
    assert_eq!(
        rows_differing(&frame, &model),
        1 << entering,
        "the frame differs from the model's in the entering row alone"
    );
    same_frame("the refused entering row", &frame, &stated);

    // A full draw reads the entering row as its first title when it is the view's first row and as
    // its sixth when it is the last.
    list.run.shell.finish_frame();
    list.fail_at(0, "far_lib_title", if down { 6 } else { 1 }, 0x42);
    list.run
        .shell
        .forced_draw_equals("the full draw under the same refusal")
        .unwrap_or_else(|found| panic!("{}", found.0));
}

#[test]
fn a_scroll_whose_entering_title_the_reader_refuses_leaves_an_empty_inverted_row_in_either_direction()
 {
    refused_scroll(true, 20, 15);
    refused_scroll(false, 20, 20);
}

/// The model's sections screen with the cursor on `cursor` and the first title at `top`, a stage-5 list
/// opened and F5 pressed, reached with the keys that give that place.
fn model_at(cursor: usize, top: usize) -> Ui {
    let mut ui = crate::shellrig::model::ui(crate::sections_rig::rich(), &[]);
    for _ in 0..STAGE {
        ui.press(Key::Down);
    }
    ui.press_settled(Key::Enter);
    ui.press(Key::F5);
    for _ in 0..top + ROWS - 1 {
        ui.press(Key::Down);
    }
    for _ in cursor..top + ROWS - 1 {
        ui.press(Key::Up);
    }
    assert_eq!(place_of(&ui), (cursor, top));
    ui
}

fn place_of(ui: &Ui) -> (usize, usize) {
    crate::sections_rig::place(&ui.state()).expect("the model is on the sections screen")
}

/// A test of a row's text.
type Test = fn(&str) -> bool;

/// The text of the cursor's row as the model draws it.
fn cursor_row(ui: &Ui) -> String {
    let rows: Vec<String> = ui
        .frame_calls()
        .1
        .into_iter()
        .filter_map(|call| match call {
            Call::ListRow {
                left,
                selected: true,
                ..
            } => Some(left),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 1, "one selected row: {rows:?}");
    rows[0].clone()
}

#[test]
fn a_scroll_with_a_cut_or_an_indented_title_on_the_old_cursor_row_is_the_models() {
    let mut found: Vec<(&str, bool, usize, usize)> = Vec::new();
    let tests: [(&str, Test); 2] = [
        ("cut", |row| row.ends_with(mcglyph::ELLIPSIS)),
        ("indented", |row| row.starts_with(' ')),
    ];
    for (name, test) in tests {
        for down in [true, false] {
            let places: Vec<(usize, usize)> = if down {
                (0..=TITLES - ROWS - 1).map(|t| (t + ROWS - 1, t)).collect()
            } else {
                (1..=TITLES - ROWS).map(|t| (t, t)).collect()
            };
            let first = places
                .into_iter()
                .find(|&(cursor, top)| test(&cursor_row(&model_at(cursor, top))));
            let (cursor, top) = first.unwrap_or_else(|| panic!("no {name} old row to scroll from"));
            found.push((name, down, cursor, top));
        }
    }
    assert_eq!(found.len(), 4);
    let mut walker = opened();
    let list = &mut walker.list;
    for (name, down, cursor, top) in found {
        place(list, cursor, top);
        assert!(press(list, down), "{name}, down {down}");
        assert_eq!(
            sent(list),
            0x7F,
            "{name} on the old row, down {down}: a scroll"
        );
        let (now_cursor, now_top) = at(list);
        assert_eq!(now_top.abs_diff(top), 1, "{name}: the first title moved");
        assert_eq!(now_cursor.abs_diff(cursor), 1);
    }
}

#[test]
fn a_page_move_straight_after_a_scroll_or_a_move_in_view_is_full_and_the_next_arrow_partial_again()
{
    let starts = [
        (20, 15, true, "scroll down"),
        (20, 20, false, "scroll up"),
        (17, 15, true, "down in view"),
        (17, 15, false, "up in view"),
    ];
    let mut walker = opened();
    let list = &mut walker.list;
    let mut partial = 0;
    for (cursor, top, down, name) in starts {
        for (page, page_key) in [(LEFT, Key::Left), (RIGHT, Key::Right)] {
            for next_down in [false, true] {
                let at_name = format!("{name}, {page:02X}, then down {next_down}");
                place(list, cursor, top);
                assert!(press(list, down), "{at_name}: the first move");
                let first = sent(list);
                assert_eq!(first == 0x7F, name.starts_with("scroll"), "{at_name}");
                assert_ne!(first, 0xFF, "{at_name}: the first move is partial");
                assert!(
                    list.sections_key(page, page_key),
                    "{at_name}: the page move"
                );
                assert_eq!(sent(list), 0xFF, "{at_name}: a page move sends everything");
                let (was, case_was) = (at(list), list.run.shell.app.label("SX_CASE"));
                assert!(
                    was.0 >= 6 && was.0 + 6 < TITLES,
                    "{at_name}: room both ways"
                );
                assert!(press(list, next_down), "{at_name}: the arrow after it");
                let now = at(list);
                let Mask::Exact(rule) = mask_of(if next_down { DOWN } else { UP }, was, now) else {
                    panic!("{at_name}: an arrow that moves has a partial rule");
                };
                assert_eq!(sent(list), rule, "{at_name}: the rows the rule gives");
                assert_ne!(rule, 0xFF);
                let case = list.run.shell.peek(case_was, 1)[0];
                assert_eq!(
                    case,
                    match now.1.cmp(&was.1) {
                        std::cmp::Ordering::Equal => 0,
                        std::cmp::Ordering::Greater => 1,
                        std::cmp::Ordering::Less => 2,
                    },
                    "{at_name}: SX_CASE is the case the model's move was"
                );
                partial += 1;
            }
        }
    }
    assert_eq!(partial, 16, "every combination ran");
}
