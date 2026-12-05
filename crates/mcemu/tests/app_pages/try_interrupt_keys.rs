//! The candidate scan of the Try screen under a key that goes down inside a slice, ON, a power down and a wake, and a variable
//! the rig makes under MCWORK between two slices (try_interrupt.rs has the library and the helpers). Each frame is the host
//! model's for the rows found; each body runs on the stub OS and, ignored, on the reference OS.

use crate::checkrig::WAIT;
use crate::list_rig::code_of;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_cands::{held_in, model_rows};
use crate::try_cursor::key_while_filling;
use crate::try_interrupt::{Block, block, built, cursor_on, number};
use crate::try_open::plant;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::{appvar, log_name, model_bytes, same_log};
use crate::ui_support::same_frame;
use mcemu::Machine;
use mcui::Key;

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}

/// The settled scan's whole list, label and goals left, is the model's rows, the scan is done and its mark is down.
#[track_caller]
fn the_list_is_the_models(w: &mut Walker, what: &str) {
    let (rows, done, mark) = held_in(w, built());
    assert!(done && !mark, "{what}: the scan is done, the mark down");
    assert_eq!(rows.len(), 151, "{what}: the 150 rules and ax-mp");
    assert_eq!(rows, model_rows(w), "{what}: the whole list is the model's");
}

/// Try on `two` with the scan running and six rows found, the cursor on the last.
pub fn scanning(real: bool) -> (Walker, (u8, bool)) {
    let mut w = opened(built(), real, number("two"));
    let mut now = (0u8, false);
    assert!(w.key(F4, Key::F4));
    cursor_on(&mut w, &mut now, 5);
    (w, now)
}

/// Runs to the middle of a slice: the entry of an idle call and a thousand T-states past it. The block is as the slice found
/// it and the key counter is returned.
fn into_slice(w: &mut Walker) -> (Block, u16) {
    w.list.run.run_to("try_idle_far", WAIT);
    w.list.run.m().resume(1);
    let (calls, keys) = (w.list.run.shell.idle_calls(), w.list.run.scr_keys());
    w.list.run.run(1_000);
    assert_eq!(
        w.list.run.shell.idle_calls(),
        calls,
        "still in the same call"
    );
    assert_eq!(w.list.run.scr_keys(), keys, "no key has reached the screen");
    (block(w), keys)
}

/// Puts `scan` down inside a slice and runs to the screen's key routine. Returns the block at the press, the block when the
/// key reached the screen and the key counter before it.
#[track_caller]
fn down_in_slice(w: &mut Walker, scan: u8) -> (Block, Block, u16) {
    let (at_press, keys) = into_slice(w);
    assert_eq!(at_press.done, 0, "the scan was running");
    w.list.run.press(scan);
    let code = u16::from(code_of(scan));
    for stops in 0.. {
        assert!(stops < 64, "the key did not reach scr_key");
        w.list.run.run_to("scr_key", WAIT);
        if w.list.run.m().regs().af >> 8 == code {
            break;
        }
        w.list.run.m().resume(1);
    }
    let at_key = block(w);
    w.list.run.release(scan);
    w.list.run.m().resume(1);
    (at_press, at_key, keys)
}

/// A key that goes down inside a slice is acted on once, after the slice.
fn key_in_a_slice(real: bool) {
    let (mut w, _) = scanning(real);
    assert_eq!(live_frame(&mut w)[12], 5);
    let (at_press, at_key, keys) = down_in_slice(&mut w, UP);
    assert!(
        at_key.next > at_press.next,
        "the slice ran to its end before the key was taken: {at_press:?} then {at_key:?}"
    );
    let (found, done, mark) = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(!done);
    let place = crate::try_part::place(&mut w.list);
    w.list.ui.set_filling(Some(usize::from(found)));
    w.list.ui.set_filling_mark(mark);
    let before = w.list.shown();
    w.list.ui.press(Key::Up);
    w.list.log.push(Key::Up);
    if let Some(mask) = crate::try_part::mask(place, UP, &w.list.ui.state()) {
        w.list.run.shell.expect_mask(mask);
    }
    let want = w.list.shown();
    assert_ne!(before, want, "the key moves the cursor");
    w.list.run.shell.expect_model(before, want.clone());
    let frame = w.list.run.next_blit();
    same_frame("the key's frame", &frame, &want);
    w.list.run.run(300_000);
    assert_eq!(
        w.list.run.scr_keys(),
        keys + 1,
        "the key reached the screen once"
    );
    assert_eq!(live_frame(&mut w)[12], 4, "and moved the cursor once");
    follow_scan(&mut w.list, "after the key");
    assert!(w.key(CLEAR, Key::Clear));
}

twin!(key_slice_stub, key_slice_real, key_in_a_slice);

/// CLEAR inside a slice closes the session: no MCWORK, the log cut to its steps.
fn clear_in_a_slice(real: bool) {
    let (mut w, mut now) = scanning(real);
    let two = number("two");
    let (_, found, at) = key_while_filling(&mut w, &mut now, ENTER, Key::Enter);
    assert_eq!(at, 5, "Aply on ax-mp, {found} rows");
    same_log(&mut w, two, "after Aply");
    let (at_press, at_key, keys) = down_in_slice(&mut w, CLEAR);
    assert!(at_key.next > at_press.next, "the slice ended first");
    w.list.ui.press(Key::Clear);
    w.list.log.push(Key::Clear);
    let want = w.list.shown();
    let frame = w.list.run.next_blit();
    same_frame("CLEAR's frame", &frame, &want);
    w.list.run.run(300_000);
    assert_eq!(w.list.run.scr_keys(), keys + 1);
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
    assert!(appvar(&mut w, "MCWORK").is_none(), "no workspace is left");
    let (_, log) = appvar(&mut w, &log_name(two)).expect("the log");
    assert_eq!(
        u16::from_le_bytes([log[12], log[13]]),
        1,
        "the log's one step"
    );
    let want = model_bytes(&w).expect("the model keeps the proof");
    assert_eq!(log, want, "the log is cut to its steps, the model's bytes");
}

twin!(clear_slice_stub, clear_slice_real, clear_in_a_slice);

/// ON held through slices reaches no screen: the scan goes on and ends at the model's settled frame.
fn on_during_a_scan(real: bool) {
    let (mut w, _) = scanning(real);
    let (at_press, keys) = into_slice(&mut w);
    w.list.run.m().press_key(Machine::KEY_ON);
    w.list.run.run(1_500_000);
    w.list.run.m().release_key(Machine::KEY_ON);
    let after = block(&mut w);
    assert!(
        after.next > at_press.next || after.done == 1,
        "the scan went on while ON was down: {at_press:?} then {after:?}"
    );
    assert_eq!(w.list.run.scr_keys(), keys, "ON reached no screen");
    follow_scan(&mut w.list, "after ON");
    assert_eq!(block(&mut w).done, 1);
    the_list_is_the_models(&mut w, "after ON");
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    assert!(w.key(CLEAR, Key::Clear));
}

twin!(on_stub, on_real, on_during_a_scan);

/// A power down where the machine stands, the scan still running: the frame under way is finished, and when `wipe` is set the
/// LCD's pixels land over saveSScreen as an auto power down leaves them.
fn power_off(w: &mut Walker, wipe: bool) {
    let shell = &mut w.list.run.shell;
    shell.finish_frame();
    let pixels = shell.lcd_bytes();
    if wipe {
        shell.app.poke(SAVE_SCREEN, &pixels);
    }
}

/// A power down and a wake with the scan running: the frame comes back with the rows found by then and the scan ends at the
/// settled frame. Once as the OS's power down, once as an auto power down that loses saveSScreen.
fn power_mid_scan(real: bool) {
    for wipe in [false, true] {
        let (mut w, _) = scanning(real);
        let at = block(&mut w);
        power_off(&mut w, wipe);
        let down = block(&mut w);
        assert!(
            down.done == 0 && down.list.len() >= at.list.len(),
            "the scan was running at the power down"
        );
        w.list.ui.press(Key::Letter('A'));
        w.list.log.push(Key::Letter('A'));
        let blits = w.list.run.blits();
        w.tap(LETTER);
        assert!(w.list.run.blits() > blits, "the wake drew a frame");
        let found = block(&mut w);
        assert!(
            found.done == 0 && found.list.len() >= down.list.len(),
            "the scan went on after the wake: {found:?}"
        );
        follow_scan(&mut w.list, "after the wake");
        assert_eq!(block(&mut w).done, 1);
        the_list_is_the_models(&mut w, &format!("after the wake, wipe {wipe}"));
        w.list
            .run
            .shell
            .assert_lcd_holds_the_idle_frame("the LCD after the wake");
        assert!(w.key(CLEAR, Key::Clear));
    }
}

twin!(power_stub, power_real, power_mid_scan);

/// A variable below MCWORK deleted between two slices moves it, and one made after it resizes the heap around it: the scan
/// goes on and ends at the model's frame.
fn variable_moved_mid_scan(real: bool) {
    let mut w = opened(built(), real, number("two"));
    plant(&mut w, "ZZPAD", &[0x5A; 700]);
    let mut now = (0u8, false);
    assert!(w.key(F4, Key::F4));
    cursor_on(&mut w, &mut now, 5);
    let (at, _) = appvar(&mut w, "MCWORK").expect("the workspace");
    let was = block(&mut w);
    crate::try_sweeps::delete(&mut w, "ZZPAD");
    let (moved, _) = appvar(&mut w, "MCWORK").expect("the workspace");
    assert_ne!(moved, at, "the workspace moved");
    plant(&mut w, "ZZNEW", &[0xA5; 300]);
    let frames = follow_scan(&mut w.list, "after the variables moved");
    assert!(!frames.is_empty(), "the scan went on");
    let end = block(&mut w);
    assert!(
        end.done == 1 && end.list[..was.list.len()] == was.list[..],
        "{was:?} then {end:?}"
    );
    the_list_is_the_models(&mut w, "after the variables moved");
    crate::try_sweeps::delete(&mut w, "ZZNEW");
    assert!(w.key(CLEAR, Key::Clear));
}

twin!(variable_stub, variable_real, variable_moved_mid_scan);
