//! The blitcheck probe on the stub OS when its LCD cannot be trusted or stops answering: a
//! self-check that fails at one speed, and a controller that never clears from the start, from a
//! case, from a blit and from a read-back, with the time interrupts stay off.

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
use mcemu::Speed;

/// Runs to the self-check of `pass` and makes it fail by expecting row 0 to hold B, which a full
/// blit of A leaves as A.
fn fail_check(s: &mut Stub, pass: u8) {
    if pass == 1 {
        s.until_wait(1);
        s.run_ms(300);
        s.tap(SCAN_5);
        s.until_wait(2);
        s.m.press_key(SCAN_5);
    }
    s.run_to_label("CHECK_READ_DONE");
    s.m.release_key(SCAN_5);
    s.m.load_ram(s.label("S_MASK"), &[0x01]);
}

fn untrusted(speed: &str) -> Vec<String> {
    [
        "blitchck v1",
        &format!("at {speed}"),
        "full blit of A",
        "reads back off",
        "in 096 bytes",
        "read-back cannot",
        "be trusted: skip",
        "any key",
    ]
    .map(String::from)
    .to_vec()
}

#[test]
fn a_read_back_that_fails_at_one_speed_is_reported_and_skips_that_pass_and_the_other_runs() {
    for (pass, speed, status) in [(0u8, "6MHz", [0xFF, 0]), (1, "15MHz", [0, 0xFF])] {
        let mut s = Stub::new(PROBE, Speed::Mhz6, 0, true);
        fail_check(&mut s, pass);
        let waits = s.waits();
        assert_eq!(s.printed_until_wait(waits + 1), untrusted(speed));
        assert_eq!(s.byte("S_PASS"), pass);
        s.run_ms(300);
        if pass == 0 {
            s.tap(SCAN_5);
            s.until_wait(2);
            assert_eq!(s.byte("S_PASS"), 1, "the other pass runs");
            assert_eq!(
                results(&mut s),
                clean(),
                "and its cases read back no difference"
            );
            s.run_ms(300);
            s.tap(SCAN_5);
            s.until_wait(3);
            s.run_ms(300);
            s.tap(SCAN_5);
            s.until_wait(4);
        } else {
            s.tap(SCAN_5);
            s.until_wait(waits + 2);
        }
        let at = s.label("S_PSTAT");
        assert_eq!(s.peek(at, 2), status, "{speed}: the passes' status");
        assert_eq!(s.byte("S_SKIPS"), 1);
        assert_eq!(s.byte("S_BAD"), 0);
    }
}

#[test]
fn clear_on_the_untrusted_screen_leaves_too() {
    let mut s = Stub::new(PROBE, Speed::Mhz15, 0, false);
    fail_check(&mut s, 0);
    s.until_wait(1);
    s.m.press_key(SCAN_CLEAR);
    s.run_to_label("LEAVE");
    s.run_to_label("LEAVE_GO");
    assert_eq!(s.m.regs().iff1, 1);
    assert_eq!(left_at(s.finish()), Speed::Mhz15);
}

/// The most T-states a pass runs with interrupts off when the controller never clears: the
/// self-check's full blit and read-back, measured at 18,236,885, which is 3 s at 6 MHz.
const STUCK_SELF_CHECK: std::ops::Range<u32> = 17_900_000..18_600_000;

/// The longest span with interrupts off over every case and start: case 12 with the controller stuck
/// from the start of its read-back, measured at 21,905,091, which is 3.7 s at 6 MHz.
const WORST: (u32, u32) = (21_470_000, 22_340_000);
const SELF_CHECK: [std::ops::Range<u32>; 2] = [17_870_000..18_600_000, 19_480_000..20_270_000];

fn stuck_screen(speed: &str, case: &[&str]) -> Vec<String> {
    let mut rows = vec![
        "blitchck v1".to_string(),
        "LCD stopped".into(),
        "answering at".into(),
        speed.into(),
    ];
    rows.extend(case.iter().map(|r| r.to_string()));
    rows.resize(6, String::new());
    rows.push("run stopped".into());
    rows.push("any key".into());
    rows
}

#[test]
fn a_controller_stuck_from_the_start_stops_the_probe_after_its_self_check() {
    for (start, found) in [(Speed::Mhz6, 0u8), (Speed::Mhz15, 1)] {
        let speed = "6MHz";
        let mut s = Stub::new(PROBE, start, 0, false);
        s.m.stick_lcd_busy(true);
        s.run_to_label("PASS_START");
        let from = s.m.clock();
        s.run_to_label("STUCK_STOP");
        let off = s.m.clock().wrapping_sub(from);
        println!("interrupts off for {off} T-states before the stop, self-check stuck");
        assert!(STUCK_SELF_CHECK.contains(&off), "{off}");
        assert_eq!(s.byte("S_CASE"), 0xFF, "in the self-check");
        assert_eq!(s.byte("S_PASS"), 0);
        assert_eq!(s.m.regs().iff1, 0, "interrupts are still off at the stop");
        s.m.stick_lcd_busy(false);
        s.m.trace_lcd(true);
        s.run_to_label("SHOW_STUCK");
        assert_eq!(s.m.regs().iff1, 1, "interrupts are on at the screen");
        let rows = s.printed_until_wait(1);
        assert_eq!(rows, stuck_screen(speed, &["in self-check"]));
        s.run_ms(300);
        let stop = s.press_to_exit(SCAN_5);
        assert_eq!(left_at(stop), start, "the speed found is back");
        assert_eq!(s.byte("S_CASE"), 0xFF, "no case ran");
        let speeds: Vec<u8> =
            s.m.take_lcd_trace()
                .iter()
                .filter(|a| a.is_write() && a.port == PORT_SPEED)
                .map(|a| a.value)
                .collect();
        assert_eq!(
            speeds,
            [found],
            "only the speed found is written after the stop"
        );
        assert_eq!(s.peek(s.graph_flags(), 1)[0] & 1, 1, "graphDraw");
    }
}

#[test]
fn a_controller_that_sticks_in_case_k_stops_the_probe_after_that_case() {
    for case in [0u8, 3, 12] {
        let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
        s.run_to_label("PASS_START");
        let from = s.m.clock();
        for _ in 0..=case {
            s.run_to_label("BLIT_B_START");
        }
        assert_eq!(s.byte("S_CASE"), case);
        assert_eq!(s.byte("LCD_STUCK"), 0, "the controller answered until now");
        s.m.stick_lcd_busy(true);
        s.run_to_label("STUCK_STOP");
        let off = s.m.clock().wrapping_sub(from);
        println!("case {case}: interrupts off for {off} T-states before the stop");
        assert_eq!(s.byte("S_CASE"), case, "no case after it");
        assert_eq!(s.byte("LCD_STUCK"), 1);
        let (low, high) = match case {
            0 => (9_920_000, 10_330_000),
            3 => (5_330_000, 5_540_000),
            _ => (15_060_000, 15_670_000),
        };
        assert!((low..high).contains(&off), "{off}");
        s.m.stick_lcd_busy(false);
        let mask = MASKS[usize::from(case)];
        let rows = s.printed_until_wait(1);
        let want = stuck_screen(
            "6MHz",
            &[&format!("in case {case:03}"), &format!("mask {mask:02X}")],
        );
        assert_eq!(rows, want, "case {case}");
    }
}

#[test]
fn a_controller_stuck_in_the_second_pass_stops_it_at_15_mhz_with_the_speed_put_back() {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    s.until_wait(1);
    s.run_ms(300);
    s.tap(SCAN_5);
    s.until_wait(2);
    s.run_ms(300);
    s.m.press_key(SCAN_5);
    s.m.trace_lcd(true);
    s.run_to_label("BLIT_B_START");
    s.m.release_key(SCAN_5);
    let before = speeds_written(&mut s);
    s.m.trace_lcd(false);
    s.m.stick_lcd_busy(true);
    s.run_to_label("STUCK_STOP");
    s.m.stick_lcd_busy(false);
    s.m.trace_lcd(true);
    assert_eq!(s.byte("S_PASS"), 1);
    let rows = s.printed_until_wait(3);
    let want = stuck_screen("15MHz", &["in case 000", "mask FF"]);
    assert_eq!(rows, want);
    s.run_ms(300);
    let stop = s.press_to_exit(SCAN_5);
    assert_eq!(left_at(stop), Speed::Mhz6, "the speed found is back");
    assert_eq!(before, [1], "the pass was set to 15 MHz");
    assert_eq!(
        speeds_written(&mut s),
        [0],
        "and the speed found was put back"
    );
}

/// T-states from the start of a pass, which is where interrupts go off, to the stop, with the
/// controller stuck from the first instruction of `label`: the self-check, or a case's blit of A,
/// blit of the mask or read-back. `pass` 1 is the 15 MHz pass.
fn off_span(pass: u8, case: Option<u8>, label: &str) -> u32 {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    if pass == 1 {
        s.until_wait(1);
        s.run_ms(300);
        s.tap(SCAN_5);
        s.until_wait(2);
        s.run_ms(300);
        s.m.press_key(SCAN_5);
    }
    s.run_to_label("PASS_START");
    s.m.release_key(SCAN_5);
    let from = s.m.clock();
    for _ in 0..=case.map_or(0, usize::from) {
        s.run_to_label(label);
    }
    assert_eq!(s.byte("S_PASS"), pass);
    s.m.stick_lcd_busy(true);
    s.run_to_label("STUCK_STOP");
    assert_eq!(s.byte("S_CASE"), case.unwrap_or(0xFF));
    assert_eq!(s.byte("LCD_STUCK"), 1);
    s.m.clock().wrapping_sub(from)
}

#[test]
fn the_longest_time_with_interrupts_off_is_a_controller_that_sticks_as_the_last_cases_read_back_starts()
 {
    let mut worst = (0u32, String::new());
    for case in 0..CASES as u8 {
        for label in ["BLIT_A_START", "BLIT_B_START", "READ_START"] {
            let span = off_span(0, Some(case), label);
            println!("case {case:2} stuck from {label}: {span} T-states");
            if span > worst.0 {
                worst = (span, format!("case {case} from {label}"));
            }
        }
    }
    println!("worst: {} T-states, {}", worst.0, worst.1);
    assert!((WORST.0..WORST.1).contains(&worst.0), "{worst:?}");
    for pass in 0..2 {
        let span = off_span(pass, None, "SELF_CHECK");
        println!("pass {pass}: self-check stuck from its first access: {span} T-states");
        assert!(
            SELF_CHECK[pass as usize].contains(&span),
            "pass {pass}: {span}"
        );
    }
}
