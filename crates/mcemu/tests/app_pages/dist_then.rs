//! A scroll is drawn partly only straight after a frame of this screen: the first frame after an enter, a
//! notice popped over the screen and an auto power down's refresh is full, the scroll after it partial, and
//! the key that follows a refresh is full even when it scrolls. A scroll and its way back leave the frame
//! buffer and the LCD's memory as they were.

use crate::dist_large::{self, LARGE_SEVEN};
use crate::dist_lib::{self, SCROLL};
use crate::dist_more::{assert_walk, scrolled_to};
use crate::dist_rig::*;
use crate::frame_rig::{Mask, reset_mask_counts, thread_counts};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

const STATUS: u8 = 0x68;

/// The LCD controller's memory as bytes, the 96 by 64 pixels packed 8 to a byte.
fn lcd_memory(walker: &mut Walker) -> Vec<u8> {
    walker.list.run.shell.finish_frame();
    let lcd = walker.list.run.shell.app.m.lcd_ram();
    let mut out = Vec::new();
    for y in 0..64 {
        for x in 0..12 {
            out.push((0..8).fold(0u8, |b, i| (b << 1) | u8::from(lcd.pixel(x * 8 + i, y))));
        }
    }
    out
}

/// The refresh after an auto power down, with a key that stays: one full frame, the model's.
fn refresh(walker: &mut Walker) {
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
        "one frame for the refresh"
    );
    walker.list.ui.press(Key::Letter('A'));
    walker.list.log.push(Key::Letter('A'));
    same_frame("the refresh", &frame, &walker.list.shown());
}

#[test]
fn the_first_frame_after_an_enter_is_full_and_the_scroll_after_it_is_partial() {
    reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    let small = dist_lib::built();
    let large = dist_large::built();
    for (built, label, from) in [
        (small, SCROLL, "the theorem screen"),
        (large, LARGE_SEVEN, "the too large screen"),
    ] {
        let n = index_of(&lib_of(built), label);
        let mut walker = Walker::at(built, None, 0, n);
        walker.mirrored = false;
        assert_eq!(
            walker.var("TV_LARGE"),
            u8::from(label == LARGE_SEVEN),
            "{from}"
        );
        open_dist(&mut walker);
        assert_eq!(walker.var("scr_patch"), 0, "{from}: the enter sets no flag");
        assert!(
            press(&mut walker, DOWN, Key::Down),
            "{from}: the scroll after the enter"
        );
        assert_eq!(ui_sent(&mut walker), 0x7E, "{from}");
        assert_eq!(
            walker.var("scr_patch"),
            1,
            "{from}: a partial draw was asked for"
        );
        leave(&mut walker);
        full += 1;
        partial += 1;
    }
    assert_walk("an enter from each screen", partial, full);
}

#[test]
fn the_first_frame_after_a_power_downs_refresh_is_full_and_the_next_scroll_partial_either_way() {
    reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    for (top, down) in [(3, true), (3, false), (0, true)] {
        let mut walker = scrolled_to(dist_lib::built(), SCROLL, top);
        refresh(&mut walker);
        assert_eq!(ui_sent(&mut walker), 0xFF, "the refresh at {top}");
        assert!(
            if down {
                press(&mut walker, DOWN, Key::Down)
            } else {
                press(&mut walker, UP, Key::Up)
            },
            "the scroll after the refresh"
        );
        assert_eq!(ui_sent(&mut walker), 0x7E, "top {top}, down {down}");
        leave(&mut walker);
        partial += top + 1;
        full += 2;
    }
    assert_walk("the scroll after a refresh", partial, full);
}

#[test]
fn the_key_straight_after_a_refresh_is_full_even_when_it_scrolls_and_leaves_no_flag() {
    reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    for (top, down) in [(3, true), (3, false)] {
        let mut walker = scrolled_to(dist_lib::built(), SCROLL, top);
        walker.list.run.run(600_000);
        walker.list.run.shell.power_down();
        let (scan, key) = if down {
            (DOWN, Key::Down)
        } else {
            (UP, Key::Up)
        };
        assert!(walker.key(scan, key), "the key scrolls");
        let after = if down { top + 1 } else { top - 1 };
        assert_eq!(model_top(&walker), after);
        walker
            .list
            .run
            .shell
            .check_frame("the key after a refresh", None, Mask::Full);
        assert_eq!(ui_sent(&mut walker), 0xFF, "top {top}, down {down}");
        assert_eq!(
            walker.var("scr_patch"),
            0,
            "the shell cleared the flag the key set"
        );
        assert!(press(&mut walker, scan, key), "the next key scrolls");
        assert_eq!(ui_sent(&mut walker), 0x7E, "and draws partly");
        assert_eq!(walker.var("scr_patch"), if down { 1 } else { 2 });
        leave(&mut walker);
        partial += top + 1;
        full += 2;
    }
    assert_walk("the key after a refresh", partial, full);
}

#[test]
fn the_first_frame_after_a_notice_is_popped_over_the_screen_is_full_and_the_scroll_after_it_partial()
 {
    reset_mask_counts();
    let (mut partial, mut full, mut refused, mut undeclared) = (0, 0, 0, 0);
    for (top, down) in [(3, true), (3, false), (0, true)] {
        let mut walker = scrolled_to(dist_lib::built(), SCROLL, top);
        let depth = walker.list.run.depth();
        walker.list.run.run(600_000);
        walker.list.run.shell.power_down();
        walker.list.fail_at(0, "far_lib_record", 1, STATUS);
        walker.list.run.press(LETTER);
        let drawn = walker.list.run.next_blit();
        walker.list.run.release(LETTER);
        walker.list.run.run(300_000);
        same_frame("the notice", &drawn, &model::error(STATUS));
        undeclared += 1;
        assert_eq!(
            walker.list.run.depth(),
            depth + 1,
            "the notice is over the screen"
        );
        let frames = walker.list.run.frames();
        assert_eq!(frames[depth][..3], [KIND_NOTICE, NOTICE_ERROR, STATUS]);
        assert_eq!(walker.list.fail_calls(0), 1, "the refusal ran");
        walker.list.run.shell.clear_refusals();
        walker.tap(CLEAR);
        let frame = walker.list.run.next_blit();
        walker.list.run.run(2_000);
        assert_eq!(walker.list.run.depth(), depth, "the notice closed");
        same_frame("the screen after the notice", &frame, &walker.list.shown());
        undeclared += 1;
        assert_eq!(
            ui_sent(&mut walker),
            0xFF,
            "the frame after the pop is full"
        );
        assert_eq!(model_top(&walker), top);
        assert!(
            if down {
                press(&mut walker, DOWN, Key::Down)
            } else {
                press(&mut walker, UP, Key::Up)
            },
            "the scroll after the pop"
        );
        assert_eq!(ui_sent(&mut walker), 0x7E, "top {top}, down {down}");
        leave(&mut walker);
        partial += top + 1;
        full += 2;
        refused += 1;
    }
    assert_eq!(refused, 3);
    let all = thread_counts();
    println!("after a notice: {all:?}");
    assert_eq!(
        all.frames - all.forced,
        refused,
        "the forced draw is off for the notice's frame in each case and no other"
    );
    assert_eq!(
        all.frames - all.bounded,
        undeclared,
        "and no model pair is declared for the notice or for the screen after it: two frames a case"
    );
    assert_eq!(
        crate::frame_rig::mask_counts_of(KIND_DIST),
        crate::dist_more::dist_masks(partial, full),
        "the Dist frames by mask"
    );
}

#[test]
fn a_scroll_and_its_way_back_leave_the_frame_and_the_lcd_as_they_were_and_the_models() {
    reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    let last = last_of(16);
    for (top, first_down) in [(0, true), (4, true), (4, false), (last, false)] {
        let mut walker = scrolled_to(dist_lib::built(), SCROLL, top);
        let frame = walker.list.run.frame();
        let lcd = lcd_memory(&mut walker);
        let model = walker.list.shown();
        let there = [(DOWN, Key::Down), (UP, Key::Up)];
        let order = if first_down {
            there
        } else {
            [there[1], there[0]]
        };
        for (scan, key) in order {
            assert!(press(&mut walker, scan, key), "{top}: {scan:02X}");
        }
        assert_eq!(model_top(&walker), top);
        assert_eq!(
            walker.list.run.frame(),
            frame,
            "top {top}: the frame buffer"
        );
        assert_eq!(lcd_memory(&mut walker), lcd, "top {top}: the LCD's memory");
        assert_eq!(walker.list.shown(), model, "top {top}: the model's frame");
        same_frame(&format!("top {top}"), &walker.list.run.frame(), &model);
        leave(&mut walker);
        partial += top + 2;
        full += 1;
    }
    assert_walk("a scroll and back", partial, full);
}
