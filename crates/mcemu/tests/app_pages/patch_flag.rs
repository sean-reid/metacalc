//! scr_patch through the shell: a Libraries screen whose key sets it and whose draw records what it
//! held, so the clear the shell makes after a refresh is seen without a screen that draws partially.

use crate::built::plain;
use crate::realos::BASE;
use crate::shellrig::*;

const KEY_AT: u16 = 0xB640;
const DRAW_AT: u16 = 0xB660;
const SEEN: u16 = 0xB680;
const SET: u8 = 0x5C;
const EMPTY: u8 = 0xEE;
const SCR_REDRAW: u8 = 1;
const SLOT_DRAW: usize = 2;
const SLOT_KEY: usize = 4;

/// The Libraries screen's key stores `SET` in scr_patch and answers SCR_REDRAW; its draw stores what
/// scr_patch holds at its first instruction in `SEEN`, then draws.
fn booted_with_patching_libraries() -> Shell {
    let mut shell = Shell::boot(plain(), Enter::Real);
    let built = plain();
    let table = usize::from(built.label("screen_kinds") - 0x4000);
    let real = shell.app.m.read_flash(BASE, table + SLOT_DRAW, 2);
    let [p0, p1] = built.label("scr_patch").to_le_bytes();
    let [s0, s1] = SEEN.to_le_bytes();
    let key = [0x3E, SET, 0x32, p0, p1, 0x3E, SCR_REDRAW, 0xC9];
    let draw = [
        0xF5, 0x3A, p0, p1, 0x32, s0, s1, 0xF1, 0xC3, real[0], real[1],
    ];
    let m = &mut shell.app.m;
    m.load_ram(KEY_AT, &key);
    m.load_ram(DRAW_AT, &draw);
    m.load_ram(SEEN, &[EMPTY]);
    patch_slot(m, built, KIND_LIBRARIES, SLOT_KEY, KEY_AT);
    patch_slot(m, built, KIND_LIBRARIES, SLOT_DRAW, DRAW_AT);
    shell
}

fn seen(shell: &mut Shell) -> u8 {
    shell.peek(SEEN, 1)[0]
}

#[test]
fn a_key_after_an_auto_power_down_draws_with_scr_patch_clear_and_the_next_one_with_what_the_key_set()
 {
    let mut shell = booted_with_patching_libraries();
    let blits = shell.blits();
    shell.tap(DOWN);
    assert_eq!(shell.blits(), blits + 1, "the key redrew");
    assert_eq!(seen(&mut shell), SET, "the draw after an ordinary key");

    shell.app.poke(SEEN, &[EMPTY]);
    shell.power_down();
    shell.tap(DOWN);
    assert_eq!(shell.blits(), blits + 2, "the key redrew");
    assert_eq!(seen(&mut shell), 0, "the draw after a refresh");

    shell.app.poke(SEEN, &[EMPTY]);
    shell.tap(DOWN);
    assert_eq!(shell.blits(), blits + 3, "the key redrew");
    assert_eq!(seen(&mut shell), SET, "the next draw is partial again");
}

#[test]
fn the_rig_hook_on_scr_key_follows_the_routine_and_the_framework_clears_the_flag_through_it() {
    let mut shell = Shell::boot(plain(), Enter::Real);
    let at = shell.app.label("scr_patch");
    shell.app.poke(at, &[0xEE]);
    let keys = shell.scr_keys();
    shell.tap(DOWN);
    assert_eq!(shell.scr_keys(), keys + 1, "the hook counted the key");
    assert_eq!(
        shell.app.peek(at, 1),
        [0],
        "the key left scr_patch as the framework clears it"
    );
}

/// The key of the Libraries screen stores `SET` in scr_patch and answers SCR_STAY, SCR_RES_IDLE being 0:
/// the kind asks for a partial draw and then no draw.
fn booted_with_staying_libraries() -> Shell {
    let mut shell = booted_with_patching_libraries();
    let [p0, p1] = shell.app.label("scr_patch").to_le_bytes();
    let key = [0x3E, SET, 0x32, p0, p1, 0xAF, 0xC9];
    shell.app.m.load_ram(KEY_AT, &key);
    shell
}

#[test]
fn a_key_that_stays_after_an_auto_power_down_still_has_the_refresh_drawn_with_scr_patch_clear() {
    let mut shell = booted_with_staying_libraries();
    let patch = shell.app.label("scr_patch");
    let (blits, keys) = (shell.blits(), shell.scr_keys());
    shell.tap(DOWN);
    assert_eq!(shell.blits(), blits, "a key that stays draws no frame");
    assert_eq!(seen(&mut shell), EMPTY, "no draw ran");

    shell.power_down();
    shell.tap(DOWN);
    assert_eq!(shell.scr_keys(), keys + 2, "both keys reached scr_key");
    assert_eq!(
        shell.blits(),
        blits + 1,
        "the refresh drew the screen though the key stayed"
    );
    assert_eq!(
        seen(&mut shell),
        0,
        "the frame the refresh forces is drawn with scr_patch 0"
    );
    assert_eq!(shell.app.peek(patch, 1), [0]);
}

#[test]
fn the_rig_hook_on_scr_idle_follows_the_routine_and_the_framework_clears_the_flag_through_it() {
    let mut shell = booted_with_staying_libraries();
    let patch = shell.app.label("scr_patch");
    shell.at_rest();
    let (keys, idles) = (shell.scr_keys(), shell.idle_calls());
    shell.app.poke(patch, &[0xEE]);
    shell.tap(DOWN);
    assert_eq!(shell.scr_keys(), keys + 1, "the hook counted the key");
    assert_eq!(
        shell.idle_calls(),
        idles + 1,
        "the hook counted the call of scr_idle that followed the key"
    );
    assert_eq!(
        shell.app.peek(patch, 1),
        [0],
        "the key set the flag and scr_idle cleared it through the hook"
    );
}
