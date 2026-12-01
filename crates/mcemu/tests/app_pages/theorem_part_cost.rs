//! What the theorem screen's partial draws cost on the fixture and the stub OS: one move of the cursor
//! only and one scroll that redraws rows 1 to 6, each from scr_key's entry to the blit's return, with the
//! draw's kind read before the cost is asserted.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_keys::{cursor, scroll};
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

/// T-states a run to the draw or the blit may take before the test fails.
const CAP: u32 = 3_000_000;
/// What a key stores in scr_patch for the draw.
const THM_PATCH_CURSOR: u8 = 1;
const THM_PATCH_BODY: u8 = 2;

/// Presses `key` as `Walker::press` does, every check of the frame included, and returns the value
/// scr_patch held when the draw began and the T-states from scr_key's entry to the blit's return.
fn timed(walker: &mut Walker, scan: u8, key: Key) -> (u8, u32) {
    walker.mirror();
    let list = &mut walker.list;
    let (before, state) = (list.shown(), list.ui.state());
    let entered = tap(list, scan);
    list.ui.press(key);
    list.log.push(key);
    let want = list.shown();
    assert_ne!(want, before, "the key draws a frame");
    let mask = theorem_mask(
        &state,
        &list.ui.state(),
        walker.mirror.as_ref().unwrap(),
        (&before, &want),
    )
    .expect("a theorem frame");
    let list = &mut walker.list;
    list.run.shell.expect_mask(mask);
    list.run.shell.expect_model(before, want.clone());
    list.run.run_to("theorem_draw", CAP);
    let patch_at = list.run.shell.app.label("scr_patch");
    let patch = list.run.peek(patch_at, 1)[0];
    list.run.run_to("far_ui_blit", CAP);
    let (sp, blits) = (list.run.m().regs().sp, list.run.blits());
    let ret = {
        let at = list.run.m().read_ram(sp, 2);
        u16::from_le_bytes([at[0], at[1]])
    };
    let key_and_draw = list.run.m().clock().wrapping_sub(entered.clock);
    let frame = list.run.peek(UI_FRAME, FRAME_LEN);
    if let Err(crate::frame_rig::Found(why)) = list.run.shell.try_check_at_blit("the timed key") {
        panic!("{why}");
    }
    let from = list.run.m().clock();
    list.run.m().resume(1);
    list.run.run_to_addr("the blit's return", ret, CAP);
    let spent = key_and_draw + list.run.m().clock().wrapping_sub(from);
    assert!(spent < CAP, "the move ran into its cap");
    list.run.run(2_000);
    assert_eq!(list.run.blits(), blits + 1, "one frame blitted");
    same_frame("the timed key", &frame, &want);
    (patch, spent)
}

/// A figure under its ceiling, which sits within 2% above it, and over its floor.
#[track_caller]
fn pinned(what: &str, got: u32, ceiling: u32, floor: u32) {
    println!("{what}: {got} T-states (floor {floor}, ceiling {ceiling})");
    assert!(
        got <= ceiling,
        "{what}: {got} is over its ceiling {ceiling}"
    );
    assert!(
        ceiling <= got + got / 50,
        "{what}: the ceiling {ceiling} is more than 2% over {got}"
    );
    assert!(got > floor, "{what}: {got} is under its floor {floor}");
}

#[test]
fn a_cursor_only_move_costs_this_on_the_stub() {
    reset_kinds();
    let built = with_library();
    let (n, _) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    let mut walker = Walker::at(built, None, 0, n);
    let at = (scroll(&walker), cursor(&walker));
    let (patch, spent) = timed(&mut walker, DOWN, Key::Down);
    assert_eq!(scroll(&walker), at.0, "the scroll is kept");
    assert_ne!(cursor(&walker), at.1, "the cursor moved");
    let (cursor_only, body, _, _) = walk_frames();
    assert_eq!((cursor_only, body), (1, 0), "the move is the cursor only");
    assert_eq!(patch, THM_PATCH_CURSOR, "the key asked for the cursor only");
    pinned("cursor only move", spent, 49_800, 47_500);
}

#[test]
fn a_scroll_of_rows_1_to_6_costs_this_on_the_stub() {
    reset_kinds();
    let built = with_library();
    let (n, f) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    let one = lib_of(built)
        .statement(n)
        .hyps
        .iter()
        .position(|e| e.len() == 1)
        .expect("a hypothesis of one node");
    let mut walker = Walker::at(built, None, 0, n);
    for _ in 0..f.hyps - one {
        walker.press(LEFT, Key::Left);
    }
    let at = scroll(&walker);
    let (scan, key) = if at + 6 < f.rows {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    };
    let (_, body_before, ..) = walk_frames();
    let (patch, spent) = timed(&mut walker, scan, key);
    assert_ne!(scroll(&walker), at, "the view moved");
    assert_eq!(cursor(&walker), (one, 0), "the cursor stays");
    let (_, body, ..) = walk_frames();
    assert_eq!(body, body_before + 1, "the scroll is a body frame");
    assert_eq!(patch, THM_PATCH_BODY, "the key asked for rows 1 to 6");
    pinned("body only scroll", spent, 189_900, 180_000);
}
