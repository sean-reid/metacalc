//! The sections screen's partial draw: the mask each move sends, constructed with its preconditions, and
//! what the draw leaves behind after the other ways onto the screen. Every frame goes through the rig's
//! checks (frame_rig.rs): the model's frame, the LCD's memory, the mask the rule gives, every row the
//! model changed, and a forced full draw.

use crate::app::UI_FRAME;
use crate::frame_rig::*;
use crate::list_rig::*;
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::{Walker, lib_of};
use mcui::Key;

/// `rich`'s last stage, with all 49 titles.
pub const STAGE: usize = 5;
pub const TITLES: usize = 49;
pub const ROWS: usize = 6;
/// The byte of the flag's seed and the frame's untouched rows.
const SEED: u8 = 0xEE;

pub fn opened() -> Walker {
    let mut walker = Walker::on_list(rich(), None, STAGE);
    let at = walker.list.open_sections();
    assert_eq!((at.cursor, at.top, at.len), (0, 0, TITLES));
    walker
}

/// The mask the last blit sent.
pub fn sent(list: &mut Lister) -> u8 {
    list.run.shell.finish_frame();
    let at = list.run.shell.app.label("ui_sent");
    list.run.shell.peek(at, 1)[0]
}

pub fn patch(list: &mut Lister) -> u8 {
    let at = list.run.shell.app.label("scr_patch");
    list.run.shell.peek(at, 1)[0]
}

/// The cursor and the first title shown the model has.
pub fn at(list: &Lister) -> (usize, usize) {
    let at = list.sections();
    (at.cursor, at.top)
}

/// The sections screen put at `cursor` with the first title at `top`, which the model must agree
/// holds the cursor in view, by keys that draw: down to the bottom row of the view, then up.
pub fn place(list: &mut Lister, cursor: usize, top: usize) {
    assert!(top <= cursor && cursor < top + ROWS && top + ROWS <= TITLES);
    list.goto_title(0);
    list.goto_title(top + ROWS - 1);
    for _ in cursor..top + ROWS - 1 {
        assert!(list.sections_key(UP, Key::Up));
    }
    assert_eq!(
        at(list),
        (cursor, top),
        "the screen is where the test put it"
    );
}

pub fn press(list: &mut Lister, down: bool) -> bool {
    if down {
        list.sections_key(DOWN, Key::Down)
    } else {
        list.sections_key(UP, Key::Up)
    }
}

/// The masks of a move in view from view row 0 to 4 downwards and from view row 1 to 5 upwards: rows 0,
/// the row left and the row entered.
const IN_VIEW: [u8; 5] = [0x07, 0x0D, 0x19, 0x31, 0x61];

#[test]
fn a_move_in_view_sends_the_title_row_and_the_two_rows_whose_inversion_changes() {
    reset_mask_counts();
    let mut walker = opened();
    let list = &mut walker.list;
    for top in [0, 7, TITLES - ROWS] {
        for (row, mask) in IN_VIEW.into_iter().enumerate() {
            for down in [true, false] {
                let from = if down { row } else { row + 1 };
                place(list, top + from, top);
                assert!(press(list, down), "the cursor moves");
                let to = if down { row + 1 } else { row };
                assert_eq!(at(list), (top + to, top), "in view: first title kept");
                assert_eq!(
                    sent(list),
                    mask,
                    "top {top}, view row {from}, {}",
                    if down { "DOWN" } else { "UP" }
                );
            }
        }
    }
    let counts = mask_counts();
    for mask in IN_VIEW {
        assert!(counts.get(&mask).copied().unwrap_or(0) >= 6, "{counts:?}");
    }
}

#[test]
fn a_move_that_scrolls_by_one_sends_rows_0_to_6_and_a_page_move_sends_all_eight() {
    let mut walker = opened();
    let list = &mut walker.list;
    for top in [0, 7, TITLES - ROWS - 1] {
        place(list, top + ROWS - 1, top);
        assert!(press(list, true));
        assert_eq!(at(list), (top + ROWS, top + 1), "DOWN from the bottom row");
        assert_eq!(sent(list), 0x7F, "scroll down from top {top}");
    }
    for top in [1, 8, TITLES - ROWS] {
        place(list, top, top);
        assert!(press(list, false));
        assert_eq!(at(list), (top - 1, top - 1), "UP from the top row");
        assert_eq!(sent(list), 0x7F, "scroll up from top {top}");
    }
    place(list, 20, 17);
    assert!(list.sections_key(RIGHT, Key::Right));
    assert_eq!(sent(list), 0xFF, "a page move sends everything");
    assert!(press(list, false), "the move after it");
    assert_eq!(
        sent(list),
        0x61,
        "UP from the bottom row of the view the page move left"
    );
}

#[test]
fn the_first_and_the_last_title_have_no_move_left_and_leave_scr_patch_clear() {
    let mut walker = opened();
    let list = &mut walker.list;
    for (down, cursor, top) in [(false, 0, 0), (true, TITLES - 1, TITLES - ROWS)] {
        place(list, cursor, top);
        let blits = list.run.blits();
        let shell = &mut list.run.shell;
        shell.at_rest();
        let flag = shell.app.label("scr_patch");
        shell.app.poke(flag, &[SEED]);
        assert!(!press(list, down), "no frame");
        assert_eq!(list.run.blits(), blits, "nothing was blitted");
        assert_eq!(patch(list), 0, "the key cleared the flag and set nothing");
        assert_eq!(at(list), (cursor, top));
    }
}

#[test]
fn stages_with_fewer_titles_than_rows_move_in_view_only_and_the_seventh_title_scrolls() {
    for (stage, len) in [(1, 3), (2, 6), (3, 7)] {
        reset_mask_counts();
        let mut walker = Walker::on_list(rich(), None, stage);
        let list = &mut walker.list;
        assert_eq!(list.open_sections().len, len);
        reset_mask_counts();
        for _ in 1..len {
            assert!(press(list, true));
        }
        for _ in 1..len {
            assert!(press(list, false));
        }
        let counts = mask_counts();
        let scrolled = counts.get(&0x7F).copied().unwrap_or(0);
        let partial: usize = counts
            .iter()
            .filter(|(m, _)| **m != 0xFF)
            .map(|(_, n)| n)
            .sum();
        println!("stage {stage}, {len} titles: {counts:?}");
        assert_eq!(partial, 2 * (len - 1), "every move of the walk was partial");
        assert_eq!(scrolled, if len == 7 { 2 } else { 0 }, "{counts:?}");
    }
}

/// What the row of title `n` shows: its depth less one in spaces, at most three, and its first 48
/// characters. The row is cut, with an ellipsis, when that is wider than the 94 pixels it has.
fn is_cut(built: &crate::app::Built, n: usize) -> bool {
    let lib = lib_of(built);
    let t = &lib.titles()[n];
    let indent = usize::from(t.depth.saturating_sub(1)).min(3);
    let text: String = t.text.chars().take(48).collect();
    mcui::canvas::text_width(&format!("{}{text}", " ".repeat(indent))) > 94
}

fn is_indented(built: &crate::app::Built, n: usize) -> bool {
    lib_of(built).titles()[n].depth > 1
}

#[test]
fn rows_that_are_cut_or_indented_on_the_old_row_the_new_row_and_the_entering_row_move_as_the_model_does()
 {
    let built = rich();
    assert_eq!(lib_of(built).titles().len(), TITLES);
    let mut walker = opened();
    let list = &mut walker.list;
    // (name, test of a title, cursor, top, down) over every place a move can start from.
    let mut found: Vec<(String, usize, usize, bool)> = Vec::new();
    type Test = fn(&crate::app::Built, usize) -> bool;
    let tests: [(&str, Test); 2] = [("cut", is_cut), ("indented", is_indented)];
    for (name, test) in tests {
        let mut seen = [false; 3];
        for top in 0..=TITLES - ROWS {
            for cursor in top..top + ROWS {
                for down in [true, false] {
                    let to = if down {
                        cursor + 1
                    } else {
                        cursor.wrapping_sub(1)
                    };
                    if to >= TITLES {
                        continue;
                    }
                    let scrolls = to < top || to >= top + ROWS;
                    let kind = match () {
                        () if scrolls && test(built, to) => Some(2),
                        () if !scrolls && test(built, cursor) => Some(0),
                        () if !scrolls && test(built, to) => Some(1),
                        () => None,
                    };
                    if let Some(k) = kind.filter(|&k| !seen[k]) {
                        seen[k] = true;
                        let label = ["old row", "new row", "entering row"][k];
                        found.push((format!("{name} on the {label}"), cursor, top, down));
                    }
                }
            }
        }
        assert!(
            seen.iter().all(|&s| s),
            "{name}: a place for each of the three rows: {seen:?}"
        );
    }
    assert_eq!(found.len(), 6);
    for (name, cursor, top, down) in found {
        place(list, cursor, top);
        assert!(press(list, down), "{name}");
        let after = at(list);
        let scrolled = after.1 != top;
        assert_eq!(sent(list) == 0x7F, scrolled, "{name}: {after:?}");
    }
}

#[test]
fn a_move_straight_after_each_other_way_onto_the_screen_is_partial_with_the_rows_the_rule_gives() {
    // A page move.
    let mut walker = opened();
    let list = &mut walker.list;
    assert!(list.sections_key(RIGHT, Key::Right));
    assert_eq!(sent(list), 0xFF);
    assert!(press(list, true));
    assert_ne!(sent(list), 0xFF, "after a page move");

    // The enter: the first frame is full, the next move partial.
    let mut walker = opened();
    let list = &mut walker.list;
    assert_eq!(sent(list), 0xFF, "the frame the enter draws");
    assert!(press(list, true));
    assert_eq!(sent(list), 0x07, "straight after the enter");

    // An auto power down's refresh: that frame is full and the next move partial.
    place(list, 3, 0);
    list.run.shell.power_down();
    assert!(press(list, true));
    assert_eq!(sent(list), 0xFF, "the frame after a power down");
    assert!(press(list, true));
    assert_eq!(sent(list), 0x61, "the next move");
    assert!(press(list, false));
    assert_eq!(sent(list), 0x61, "and the one after");
}

#[test]
fn a_move_after_the_error_notice_over_the_screen_is_popped_is_partial() {
    let _forced = crate::frame_rig::expect_forced_at_least(16);
    let mut walker = Walker::on_list(rich(), None, 5);
    walker.goto(30);
    let list = &mut walker.list;
    list.open_sections();
    list.goto_title(20);
    list.fail_at(0, "far_lib_title", 1, 0x41);
    list.tap(ENTER);
    list.run.next_blit();
    list.run.run(300_000);
    list.tap(CLEAR);
    list.run.next_blit();
    list.run.run(300_000);
    assert_eq!(list.run.top_kind(), KIND_SECTIONS);
    assert_eq!(sent(list), 0xFF, "the frame after the pop");
    list.run.shell.clear_refusals();
    let (was, down) = (at(list), at(list).0 == at(list).1);
    assert!(press(list, down));
    let Mask::Exact(want) = mask_of(if down { DOWN } else { UP }, was, at(list)) else {
        panic!("the model's rule gives a partial mask for a move in view");
    };
    assert_eq!(sent(list), want, "the move after the pop");
}

#[test]
fn the_sections_land_slot_is_a_return_and_enter_from_the_screen_lands_the_list_with_a_full_frame() {
    let mut walker = opened();
    let list = &mut walker.list;
    let kinds = list.run.frames();
    let table = list.run.shell.app.label("screen_kinds");
    let ret = list.run.shell.app.label("screen_ret");
    let row = list.run.shell.app.m.read_flash(
        crate::realos::BASE,
        usize::from(table - 0x4000) + 10 * (usize::from(KIND_SECTIONS) - 1),
        10,
    );
    assert_eq!(
        u16::from_le_bytes([row[6], row[7]]),
        ret,
        "land is a return"
    );
    assert_eq!(kinds.last().unwrap()[0], KIND_SECTIONS);
    assert!(press(list, true));
    assert_eq!(patch(list), 1, "the move asked for a partial draw");
    assert_ne!(sent(list), 0xFF, "and sent some rows");
    list.leave(ENTER, Key::Enter);
    assert_eq!(list.run.top_kind(), KIND_LIST, "the jump landed the list");
    assert_eq!(sent(list), 0xFF, "the frame after the jump is full");
    assert_eq!(patch(list), 0, "the jump left no flag");
}

#[test]
fn up_then_down_in_view_returns_the_frame_byte_for_byte_and_across_a_scroll_gives_the_models_view()
{
    let mut walker = opened();
    let list = &mut walker.list;
    place(list, 9, 7);
    let frame = list.run.frame();
    for down in [true, false] {
        assert!(press(list, down));
        assert!(press(list, !down));
        assert_eq!(
            list.run.frame(),
            frame,
            "in view, first {}",
            if down { "DOWN" } else { "UP" }
        );
    }
    // Across a scroll the view differs from the one before by the model's rule, so the frame is
    // compared with the model's, and with the view a walk reaches.
    place(list, 12, 7);
    let before = list.run.frame();
    assert!(press(list, true));
    assert!(press(list, false));
    assert_eq!(at(list), (12, 8));
    let scrolled = list.run.frame();
    assert_ne!(
        scrolled, before,
        "the view is not the one before the scroll"
    );
    assert_eq!(scrolled, list.shown(), "the model's view at (12, 8)");
    place(list, 12, 8);
    assert_eq!(list.run.frame(), scrolled, "the view a walk reaches");
    place(list, 8, 8);
    let before = list.run.frame();
    assert!(press(list, false));
    assert!(press(list, true));
    assert_eq!(at(list), (8, 7));
    let up = list.run.frame();
    assert_ne!(up, before, "the view is not the one before the scroll");
    assert_eq!(up, list.shown(), "the model's view at (8, 7)");
    place(list, 8, 7);
    assert_eq!(list.run.frame(), up, "the same across a scroll up");
}

#[test]
fn a_key_that_stays_after_a_partial_move_leaves_no_partial_draw_for_the_refresh_after_a_power_down()
{
    let mut walker = opened();
    let list = &mut walker.list;
    place(list, TITLES - 2, TITLES - ROWS);
    assert!(press(list, true));
    assert_ne!(sent(list), 0xFF);
    assert_eq!(patch(list), 1, "the partial move asked for a partial draw");
    assert!(!press(list, true), "at the last title the key stays");
    assert_eq!(patch(list), 0, "the staying key cleared it");
    list.run.shell.power_down();
    assert!(press(list, false));
    assert_eq!(sent(list), 0xFF, "the frame after the refresh is full");
}

/// The byte of the frame, and of the LCD's row, a stray write is aimed at: in text row 7, which no move in
/// view redraws or sends.
const STRAY_ROW: usize = 60;
const STRAY_COLUMN: usize = 5;

/// One move in view after a write to the frame, the LCD's memory or both, and what its checks said.
fn move_after(poke_frame: bool, poke_lcd: bool) -> Option<String> {
    let mut walker = opened();
    let list = &mut walker.list;
    place(list, 2, 0);
    list.run.shell.finish_frame();
    let at = UI_FRAME + (STRAY_ROW * 12 + STRAY_COLUMN) as u16;
    let was = list.run.shell.app.peek(at, 1)[0];
    if poke_frame {
        list.run.shell.app.poke(at, &[!was]);
    }
    if poke_lcd {
        let m = &mut list.run.shell.app.m;
        let lit = |m: &mut mcemu::Machine| {
            let lcd = m.lcd_ram();
            (0..8).fold(0u8, |b, i| {
                (b << 1) | u8::from(lcd.pixel(STRAY_COLUMN * 8 + i, STRAY_ROW))
            })
        };
        let before = lit(m);
        for (port, value) in [
            (0x10, 0x20 | STRAY_COLUMN as u8),
            (0x10, 0x80 | STRAY_ROW as u8),
            (0x11, !before),
        ] {
            m.out_port(port, value);
            m.run_app(200);
        }
        assert_eq!(lit(m), !before, "the write reached the controller's memory");
    }
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        press(list, true);
    }));
    caught
        .err()
        .map(|why| why.downcast_ref::<String>().cloned().unwrap_or_default())
}

#[test]
fn a_stray_byte_in_a_row_the_move_does_not_redraw_fails_the_forced_draw_check_and_names_the_row() {
    assert_eq!(move_after(false, false), None, "no stray write, no failure");
    for lcd in [false, true] {
        let said = move_after(true, lcd).expect("a stray byte in the frame is found");
        assert!(
            said.contains("forced full draw") && said.contains("text row 7"),
            "{said}"
        );
    }
}

#[test]
fn a_stray_byte_in_the_lcds_memory_fails_the_lcd_check_and_names_the_row() {
    let said = move_after(false, true).expect("a stray byte in the LCD is found");
    assert!(
        said.contains("LCD's memory differs") && said.contains("text row 7"),
        "{said}"
    );
}
