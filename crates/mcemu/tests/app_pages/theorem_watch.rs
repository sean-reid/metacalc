//! What the theorem screen's partial draws and keys write, from the build's labels: a cursor-only draw
//! writes the frame buffer in the rows it sends and no other, a body-only draw in rows 1 to 6, and a key
//! leaves scr_patch 0 on every answer but SCR_REDRAW, which stores 1 or 2 as the rule gives.

use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_refuse::{arm, cursor_mask, drawn, lefts_to_scroll, many, ready};
use crate::theorem_rig::*;
use mcui::Key;

const SCR_STAY: u8 = 0;
const SCR_REDRAW: u8 = 1;
const SCR_PUSH: u8 = 2;
const SCR_POP: u8 = 3;

fn body_walker() -> Walker {
    let (built, n, _) = many();
    let mut walker = Walker::at(built, None, 0, n);
    for _ in 1..lefts_to_scroll() {
        assert!(walker.press(LEFT, Key::Left));
    }
    walker
}

#[test]
fn a_cursor_only_draw_writes_the_frame_in_the_rows_it_sends() {
    let (mut walker, scan, key, old, new) = ready();
    arm(&mut walker, None);
    let mask = cursor_mask(&mut walker, old, new);
    let Mask::Exact(rows) = mask else {
        unreachable!()
    };
    let drawn = drawn(&mut walker, scan, key, mask);
    println!(
        "cursor only: wrote rows {:08b}, sends {rows:08b}",
        drawn.rows
    );
    assert_eq!(drawn.patch, 1);
    assert_ne!(drawn.rows, 0, "the draw wrote the frame");
    assert_eq!(drawn.rows & !rows, 0, "no row outside the mask");
    assert_eq!(rows & 0x81, 0, "the title and the keys are not sent");
}

#[test]
fn a_body_only_draw_writes_rows_1_to_6_and_not_the_title_or_the_keys() {
    let mut walker = body_walker();
    let drawn = drawn(&mut walker, LEFT, Key::Left, Mask::Exact(0x7E));
    println!("body only: wrote rows {:08b}", drawn.rows);
    assert_eq!(drawn.patch, 2);
    assert_eq!(drawn.rows, 0x7E, "every body row is cleared and drawn");
}

/// The action theorem_key answers and scr_patch at its return, with the frame it asks for let through.
fn answer(walker: &mut Walker, scan: u8, mask: Mask) -> (u8, u8) {
    walker.list.run.press(scan);
    let traced = walker.trace("theorem_key", false, 0);
    let patch = walker.var("scr_patch");
    walker.list.run.release(scan);
    let list = &mut walker.list;
    let blits = list.run.blits();
    if traced.action == SCR_STAY {
        list.run.run(300_000);
        assert_eq!(list.run.blits(), blits, "a key that stays draws nothing");
    } else {
        list.run.shell.expect_mask(mask);
        list.run.next_blit();
        list.run.run(300_000);
    }
    (traced.action, patch)
}

#[test]
fn only_the_keys_own_redraw_stores_a_patch_and_a_push_a_pop_or_a_stay_leaves_0() {
    for (what, scan, action, patch) in [
        ("stays", LETTER, SCR_STAY, 0),
        ("pushes a notice", F3, SCR_PUSH, 0),
        ("pushes the Dist screen", F2, SCR_PUSH, 0),
        ("pops", CLEAR, SCR_POP, 0),
    ] {
        let (mut walker, ..) = ready();
        assert_eq!(
            walker.var("scr_patch"),
            1,
            "{what}: the move before it left 1"
        );
        let mask = if scan == F3 {
            Mask::Exact(0)
        } else {
            Mask::Full
        };
        let got = answer(&mut walker, scan, mask);
        assert_eq!(got, (action, patch), "{what}");
    }
    let (mut walker, scan, _, old, new) = ready();
    let mask = cursor_mask(&mut walker, old, new);
    assert_eq!(
        answer(&mut walker, scan, mask),
        (SCR_REDRAW, 1),
        "cursor only"
    );
    let mut walker = body_walker();
    assert_eq!(
        answer(&mut walker, LEFT, Mask::Exact(0x7E)),
        (SCR_REDRAW, 2),
        "body only"
    );
}
