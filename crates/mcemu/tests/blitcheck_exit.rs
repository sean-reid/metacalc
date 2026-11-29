//! The blitcheck probe on the stub OS from launch to exit: the speeds it writes, interrupts, the
//! shadow registers, the LCD commands, the memory it writes, CLEAR, the self-check and what it
//! prints when that fails. The stub's `_PutC` draws nothing and keeps no text shadow, so a screen
//! is read from the characters the probe passes to its own `putchar`.

#[path = "common/blitcheck.rs"]
mod bk;
#[path = "common/keytables.rs"]
mod keytables;
#[path = "common/lcdcheck.rs"]
mod kit;
#[path = "common/realos.rs"]
mod realos;

use bk::*;
use kit::{PORT_SPEED, SCAN_5, Stub};
use mcemu::{LcdAccess, Speed, Stop};
use std::collections::BTreeSet;

const SCAN_CLEAR: u8 = 0x0F;

/// Runs from launch to the `n`th wait with a key at each wait before it and returns the whole
/// trace and the machine. The trace is taken after each case and wait, which keeps the record
/// short of its limit.
fn run_to_wait(speed: Speed, n: u8) -> (Vec<LcdAccess>, Stub) {
    let mut s = Stub::new(PROBE, speed, 0, true);
    let mut trace = Vec::new();
    s.run_to_label("CHECK_READ_DONE");
    trace.extend(s.m.take_lcd_trace());
    for pass in 0..2u8 {
        for case in 0..CASES {
            s.run_to_label("READ_DONE");
            if pass == 1 && case == 0 {
                s.m.release_key(SCAN_5);
            }
            trace.extend(s.m.take_lcd_trace());
        }
        for k in [2 * pass + 1, 2 * pass + 2] {
            s.until_wait(k);
            trace.extend(s.m.take_lcd_trace());
            if k == n {
                return (trace, s);
            }
            s.run_ms(300);
            if k == 2 {
                s.m.press_key(SCAN_5);
            } else {
                s.tap(SCAN_5);
            }
        }
    }
    unreachable!("the probe has four waits");
}

/// Runs the whole probe to its exit and returns the whole trace, how the probe stopped and the
/// machine.
fn whole_run(speed: Speed) -> (Vec<LcdAccess>, Stop, Stub) {
    let (mut trace, mut s) = run_to_wait(speed, 4);
    s.m.load_ram(s.graph_flags(), &[0]);
    s.m.press_key(SCAN_5);
    s.run_to_label("LEAVE_GO");
    assert_eq!(s.m.regs().iff1, 1, "interrupts are on when it leaves");
    let stop = s.finish();
    trace.extend(s.m.take_lcd_trace());
    (trace, stop, s)
}

fn left_at(stop: Stop) -> Speed {
    match stop {
        Stop::Exited => Speed::Mhz6,
        Stop::BadExit(left) => left.speed,
        other => panic!("the probe did not leave: {other:?}"),
    }
}

#[test]
fn the_probe_writes_the_speed_only_to_set_a_pass_and_put_it_back_and_uses_no_other_port() {
    for (speed, found) in [(Speed::Mhz6, 0u8), (Speed::Mhz15, 1)] {
        let (trace, stop, mut s) = whole_run(speed);
        let speeds: Vec<u8> = trace
            .iter()
            .filter(|a| a.is_write() && a.port == PORT_SPEED)
            .map(|a| a.value)
            .collect();
        assert_eq!(speeds, [0, found, 1, found], "the speeds written, in order");
        assert_eq!(left_at(stop), speed, "the speed it found");
        assert_eq!(
            s.peek(s.graph_flags(), 1)[0] & 1,
            1,
            "graphDraw is set at the exit"
        );
        let ports: BTreeSet<u8> = trace.iter().map(|a| a.port).collect();
        assert_eq!(
            ports,
            BTreeSet::from([0x10, 0x11, PORT_SPEED]),
            "ports used"
        );
        let commands: BTreeSet<u8> = trace
            .iter()
            .filter(|a| a.is_write() && a.port == kit::LCD_CMD)
            .map(|a| a.value)
            .collect();
        assert!(
            commands.iter().all(|&c| c < 0xC0),
            "no contrast write: {commands:x?}"
        );
    }
}

#[test]
fn a_pass_runs_with_interrupts_off_from_before_its_speed_write_until_after_the_restore() {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    let iff = |s: &Stub| s.m.regs().iff1;
    s.run_to_label("CHECK_BLIT_DONE");
    assert_eq!(
        iff(&s),
        1,
        "the self-check's blit gives them back as it found them"
    );
    s.run_to_label("CHECK_READ_DONE");
    assert_eq!(iff(&s), 1, "and its read-back");
    for pass in 0..2 {
        s.run_to_label("SET_SPEED");
        if pass == 1 {
            s.m.release_key(SCAN_5);
        }
        assert_eq!(
            iff(&s),
            0,
            "pass {pass}: the speed is written with interrupts off"
        );
        for case in 0..CASES {
            for label in ["BLIT_A_DONE", "BLIT_B_START", "BLIT_B_DONE", "READ_DONE"] {
                s.run_to_label(label);
                assert_eq!(iff(&s), 0, "pass {pass}, case {case}: off at {label}");
            }
        }
        s.run_to_label("PASS_CASES_DONE");
        assert_eq!(iff(&s), 0, "pass {pass}: off after the last case");
        s.run_to_label("SET_SPEED");
        assert_eq!(
            iff(&s),
            0,
            "pass {pass}: the speed is restored with them off"
        );
        s.run_to_label("SHOW_PASS");
        assert_eq!(iff(&s), 1, "pass {pass}: on again after the restore");
        if pass == 0 {
            s.until_wait(1);
            s.run_ms(300);
            s.tap(SCAN_5);
            s.until_wait(2);
            s.m.press_key(SCAN_5);
        }
    }
}

#[test]
fn the_probes_own_code_leaves_the_shadow_registers_as_it_found_them() {
    let seed = |s: &mut Stub, k: u16| {
        let mut r = s.m.regs();
        (r.af2, r.bc2, r.de2, r.hl2) = (0x1234 + k, 0x5678, 0x9ABC, 0xDEF0);
        s.m.set_regs(&r);
        r
    };
    let same = |s: &Stub, r: &mcemu::Regs, at: &str| {
        let now = s.m.regs();
        assert_eq!(
            (now.af2, now.bc2, now.de2, now.hl2),
            (r.af2, r.bc2, r.de2, r.hl2),
            "{at}"
        );
    };
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    s.run_to_label("SPEED_FOUND");
    let mut r = seed(&mut s, 1);
    r.iff1 = 0;
    r.iff2 = 0;
    s.m.set_regs(&r);
    s.run_to_label("CHECK_READ_DONE");
    same(&s, &r, "the self-check");
    s.run_to_label("CASE_LOOP");
    assert_eq!(s.m.regs().iff1, 0);
    let r = seed(&mut s, 2);
    s.run_to_label("PASS_CASES_DONE");
    same(&s, &r, "a pass");
}

/// The bytes the stub OS keeps around kbdScanCode, which its key scan changes.
const STUB_KEYS: u16 = 8;

#[test]
fn the_probe_writes_only_the_memory_it_names_and_leaves_a_marker_everywhere_else() {
    const MARKER: u8 = 0xA7;
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    let (base, size) = (s.label("S_BASE"), s.label("S_SIZE"));
    assert_eq!(size, 26 + 13 * 9, "the scratch and the 13 result slots");
    let start = s.label("APPDATA") + size;
    let past = start..s.label("APPDATA") + s.label("APP_DATA_SIZE");
    let marked = [
        (past.start, past.len() as u16),
        (s.label("TEXTSHADOW"), s.label("TEXT_SHADOW_SIZE")),
        (s.label("STATVARS"), s.label("STAT_VARS_SIZE")),
        (s.label("PREVDATA"), s.label("PREV_DATA_SIZE")),
        (s.label("SMALLEDITRAM"), s.label("SCR_VARS_SIZE")),
        (s.label("CMDSHADOW"), s.label("SCR_STACK_SIZE")),
    ];
    for (at, len) in marked {
        s.m.load_ram(at, &vec![MARKER; usize::from(len)]);
    }
    let before = s.peek(0x8000, 0x4000);
    assert!(past.len() > 90, "appData has room past the scratch");
    assert!(
        past.clone()
            .all(|a| before[usize::from(a - 0x8000)] == MARKER),
        "the marker is in appData past the scratch before the run"
    );
    let spans = [
        (base, size),
        (s.label("LCD_BUF"), s.label("UI_FRAME_SIZE")),
        (s.frame(), s.label("UI_FRAME_SIZE")),
        (s.label("UI_VARS"), s.label("UI_VARS_SIZE")),
        (s.label("CURROW"), 2),
        (s.graph_flags(), 1),
        (s.label("KBDSCANCODE"), STUB_KEYS),
    ];
    run_with(&mut s, &[]);
    s.press_to_exit(SCAN_5);
    let after = s.peek(0x8000, 0x4000);
    let strays: Vec<u16> = (0..0x4000u16)
        .filter(|&i| before[usize::from(i)] != after[usize::from(i)])
        .map(|i| 0x8000 + i)
        .filter(|a| !spans.iter().any(|&(at, len)| (at..at + len).contains(a)))
        .collect();
    assert!(
        strays.is_empty(),
        "bytes changed outside the probe's regions: {strays:04X?}"
    );
    assert!(
        past.clone()
            .all(|a| after[usize::from(a - 0x8000)] == MARKER),
        "the marker past the scratch is intact"
    );
}

#[test]
fn clear_at_each_of_the_four_waits_leaves_through_the_exit_and_nothing_follows() {
    for speed in [Speed::Mhz6, Speed::Mhz15] {
        for waits in 1..=4u8 {
            let at = format!("{speed:?}, wait {waits}");
            let (history, mut s) = run_to_wait(speed, waits);
            let speeds = history
                .iter()
                .filter(|a| a.is_write() && a.port == PORT_SPEED)
                .count();
            assert_eq!(
                speeds,
                if waits < 3 { 2 } else { 4 },
                "{at}: speed writes so far"
            );
            let flags = s.graph_flags();
            s.m.load_ram(flags, &[0]);
            s.m.press_key(SCAN_CLEAR);
            s.run_to_label("LEAVE");
            let mut r = s.m.regs();
            r.iff1 = 0;
            r.iff2 = 0;
            s.m.set_regs(&r);
            s.run_to_label("LEAVE_GO");
            assert_eq!(s.m.regs().iff1, 1, "{at}: interrupts are on at the exit");
            let stop = s.finish();
            assert_eq!(left_at(stop), speed, "{at}: the speed found");
            assert_eq!(s.waits(), waits, "{at}: no wait after the CLEAR");
            assert_eq!(s.peek(flags, 1)[0] & 1, 1, "{at}: graphDraw");
            let after = s.m.take_lcd_trace();
            assert!(
                after.iter().all(|a| !a.is_write()),
                "{at}: a write followed the CLEAR: {after:?}"
            );
        }
    }
}

#[test]
fn the_speed_found_is_masked_to_its_low_bit_before_it_is_written_back() {
    for (junk, found) in [(0xF2u16, 0u8), (0xFF, 1)] {
        let mut s = Stub::new(PROBE, Speed::Mhz6, 0, true);
        s.run_to_label("SPEED_FOUND");
        let mut r = s.m.regs();
        r.af = (junk << 8) | (r.af & 0xFF);
        s.m.set_regs(&r);
        s.until_wait(1);
        let speeds: Vec<u8> =
            s.m.take_lcd_trace()
                .iter()
                .filter(|a| a.is_write() && a.port == PORT_SPEED)
                .map(|a| a.value)
                .collect();
        assert_eq!(speeds, [0, found], "found {junk:02X}");
    }
}

/// Makes the self-check fail by expecting row 0 to hold B, which a full blit of A leaves as A.
fn fail_check(s: &mut Stub) {
    s.run_to_label("CHECK_READ_DONE");
    s.m.load_ram(s.label("S_MASK"), &[0x01]);
}

#[test]
fn a_read_back_that_does_not_match_a_full_blit_of_a_is_reported_and_stops_the_probe_before_a_pass()
{
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, true);
    fail_check(&mut s);
    let rows = s.printed_until_wait(1);
    let want = [
        "blitchck v1",
        "full blit of A",
        "reads back off",
        "in 096 bytes",
        "read-back cannot",
        "be trusted here",
        "stopped",
        "any key",
    ];
    assert_eq!(rows, want);
    assert_eq!(s.byte("S_PASS"), 0);
    s.m.take_lcd_trace();
    s.run_ms(300);
    let stop = s.press_to_exit(SCAN_5);
    assert_eq!(left_at(stop), Speed::Mhz6);
    assert_eq!(s.waits(), 1, "no screen after it");
    let after = s.m.take_lcd_trace();
    assert!(
        after.iter().all(|a| a.port != PORT_SPEED),
        "no speed was written"
    );
    assert_eq!(s.peek(s.graph_flags(), 1)[0] & 1, 1, "graphDraw");
}

#[test]
fn clear_on_the_untrusted_screen_leaves_too() {
    let mut s = Stub::new(PROBE, Speed::Mhz15, 0, false);
    fail_check(&mut s);
    s.until_wait(1);
    s.m.press_key(SCAN_CLEAR);
    s.run_to_label("LEAVE");
    s.run_to_label("LEAVE_GO");
    assert_eq!(s.m.regs().iff1, 1);
    assert_eq!(left_at(s.finish()), Speed::Mhz15);
}

#[test]
fn a_controller_that_never_clears_costs_a_bounded_wait_for_each_write_and_not_a_hang() {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    s.m.stick_lcd_busy(true);
    let start = s.m.clock();
    s.run_to_label("CHECK_READ_DONE");
    let elapsed = s.m.clock().wrapping_sub(start);
    println!("the self-check with a stuck controller: {elapsed} T-states");
    assert!((17_400_000..18_200_000).contains(&elapsed), "{elapsed}");
}
