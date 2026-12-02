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

#[test]
#[should_panic(expected = "low guard")]
fn a_byte_written_below_the_counters_is_caught() {
    let mut shell = booted();
    shell.app.poke(COUNTER_BLOCK.0 + 3, &[0]);
    shell.at_rest();
}

#[test]
#[should_panic(expected = "high guard")]
fn a_byte_written_above_the_counters_is_caught() {
    let mut shell = booted();
    shell.app.poke(COUNTER_BLOCK.0 + COUNTER_BLOCK.1 - 1, &[0]);
    shell.at_rest();
}

#[test]
#[should_panic(expected = "no longer holds the bytes of the rig's hooks")]
fn a_byte_changed_in_a_hook_is_caught() {
    let mut shell = booted();
    shell.app.m.load_flash(0, usize::from(ARM_HOOK), &[0x00]);
    shell.at_rest();
}
