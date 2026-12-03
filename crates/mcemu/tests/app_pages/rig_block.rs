//! Who writes the shell rig's block (hooks, counters and guards, `HOOK_BLOCK`): on both OSes a Try session,
//! CLEAR and the putaway write it from the rig's hooks only, and the reference OS alone writes it never.

use crate::built::plain;
use crate::list_rig::proofs_three;
use crate::realos::{KEY_2, RealOs};
use crate::shellrig::*;
use crate::try_screen::{KIND_TRY, opened, put_away};
use mcemu::Stop;
use mcui::Key;

fn only_the_hooks_write_the_block(real: bool) {
    let mut walker = opened(proofs_three(), real, 6);
    let m = &mut walker.list.run.shell.app.m;
    m.watch_writes(HOOK_BLOCK.0, HOOK_BLOCK.1);
    assert!(walker.key(F4, Key::F4), "a frame is drawn");
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    assert!(walker.key(CLEAR, Key::Clear), "CLEAR comes back");
    assert!(walker.key(F4, Key::F4), "a second session opens");
    put_away(&mut walker.list.run, real);
    let writes = walker.list.run.shell.app.m.take_writes();
    assert!(
        writes.len() >= 4,
        "the hooks counted: {} writes",
        writes.len()
    );
    let counters = COUNTERS.0..COUNTERS.1;
    let hooks = HOOKS.0..HOOKS.1;
    for w in &writes {
        assert!(
            counters.contains(&w.addr) && hooks.contains(&w.pc),
            "a write to {:04X} by the instruction at {:04X}, not one of the rig's hooks",
            w.addr,
            w.pc
        );
    }
}

#[test]
fn block_written_by_hooks_only_stub() {
    only_the_hooks_write_the_block(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn block_written_by_hooks_only_real() {
    only_the_hooks_write_the_block(true);
}

fn nothing_wrote(os: &mut RealOs, scenario: &str) {
    let writes = os.m.take_writes();
    assert!(
        writes.is_empty(),
        "{scenario}: {} writes to the block, the first to {:04X} by {:04X}",
        writes.len(),
        writes[0].addr,
        writes[0].pc
    );
}

fn tap_keys(os: &mut RealOs, keys: &[u8]) {
    for &key in keys {
        os.tap(key, 150, 400);
    }
}

/// The reference OS with the rig absent, from the home screen on: the app's launch and keys, CLEAR to
/// leave, a power down and wake in the app and at home, and the putaway.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_reference_os_never_writes_the_block() {
    let mut os = RealOs::boot(&plain().file);
    os.m.watch_writes(HOOK_BLOCK.0, HOOK_BLOCK.1);
    os.start_from_menu();
    tap_keys(&mut os, &[0x35, 0x34, 0x01, 0x04]);
    nothing_wrote(&mut os, "launch and keys");
    os.power_down_and_wake();
    nothing_wrote(&mut os, "power down and wake in the app");
    os.tap(0x36, 150, 300);
    os.tap(0x37, 150, 1500);
    nothing_wrote(&mut os, "putaway");
    os.tap(KEY_2, 150, 300);
    os.power_down_and_wake();
    nothing_wrote(&mut os, "power down and wake at home");
    os.start_from_menu();
    os.tap(crate::realos::KEY_CLEAR, 150, 1500);
    nothing_wrote(&mut os, "CLEAR in the app");
}

/// T-states from the first instruction of the hook on scr_idle to the one after its `jp`, in RAM.
#[test]
fn the_idle_hook_costs_110_t_states() {
    let mut shell = Shell::boot(plain(), Enter::Real);
    shell.tap(DOWN);
    let m = &mut shell.app.m;
    m.press_key(UP);
    let mut steps = 0;
    while m.regs().pc != IDLE_HOOK {
        if m.resume(1).stop == Stop::Halted {
            m.run_time(200);
        }
        steps += 1;
        assert!(steps < 5_000_000, "the idle hook ran");
    }
    let start = m.clock();
    while (HOOKS.0..HOOKS.1).contains(&m.regs().pc) {
        m.resume(1);
    }
    let cost = m.clock().wrapping_sub(start);
    println!("the idle hook costs {cost} T-states");
    assert_eq!(cost, 110);
}
