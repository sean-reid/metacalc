//! The shell rig's hooks and counters are checked at every stop: a byte written over either is caught.

use crate::built::plain;
use crate::shellrig::*;

fn booted() -> Shell {
    let mut shell = Shell::boot(plain(), Enter::Real);
    shell.tap(DOWN);
    assert!(shell.scr_keys() >= 1, "the counters count");
    shell
}

#[test]
fn a_run_with_nothing_over_the_hooks_and_counters_passes_every_stop() {
    let mut shell = booted();
    shell.at_rest();
    let (blits, keys) = (shell.blits(), shell.scr_keys());
    shell.tap(UP);
    assert!(shell.blits() >= blits && shell.scr_keys() == keys + 1);
}

fn caught_at(at: u16, found: u8, expected: u8, poke: impl FnOnce(&mut Shell)) {
    let mut shell = booted();
    poke(&mut shell);
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        shell.at_rest();
    }))
    .expect_err("the stop catches the write");
    let msg = err.downcast_ref::<String>().cloned().unwrap_or_default();
    let want = format!("written at {at:04X}: found {found:02X}, expected {expected:02X}");
    assert!(msg.contains(&want), "the message names the byte: {msg}");
}

#[test]
fn a_byte_written_below_the_counters_is_caught() {
    caught_at(HOOK_BLOCK.0 + 3, 0, 0xA6, |s| {
        s.app.poke(HOOK_BLOCK.0 + 3, &[0])
    });
}

#[test]
fn a_byte_written_above_the_hooks_is_caught() {
    let last = HOOK_BLOCK.0 + HOOK_BLOCK.1 - 1;
    caught_at(last, 0, 0xA6, |s| s.app.poke(last, &[0]));
}

#[test]
fn a_byte_written_between_the_counters_and_the_hooks_is_caught() {
    caught_at(COUNTERS.1 + 1, 0x11, 0xA6, |s| {
        s.app.poke(COUNTERS.1 + 1, &[0x11])
    });
}

#[test]
fn a_byte_changed_in_a_hook_is_caught() {
    let mut probe = booted();
    let was = probe.app.m.read_ram(ARM_HOOK, 1)[0];
    caught_at(ARM_HOOK, was ^ 0xFF, was, |s| {
        s.app.poke(ARM_HOOK, &[was ^ 0xFF])
    });
}
