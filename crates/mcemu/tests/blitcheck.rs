//! The blitcheck probe on the stub OS: what the LCD holds after each case, what the probe reports
//! for it and for bytes the test changes, and what it prints. The LCD ports' accesses are in
//! blitcheck_trace.rs, the run, the exit and the safety items in blitcheck_exit.rs, and the
//! reference OS in blitcheck_os.rs, which is ignored because it needs the reference ROM.

#[path = "common/blitcheck.rs"]
mod bk;
#[path = "common/keytables.rs"]
mod keytables;
#[path = "common/lcdcheck.rs"]
mod kit;
#[path = "common/realos.rs"]
mod realos;

use bk::*;
use kit::{SCAN_5, Stub, pat, pattern};
use mcemu::Speed;

#[test]
fn the_two_patterns_differ_in_every_byte_and_the_rows_of_one_pattern_differ() {
    let a = pattern();
    let b: Vec<u8> = (0..a.len()).map(other).collect();
    assert!(a.iter().zip(&b).all(|(x, y)| x != y));
    for r in 0..63 {
        let (x, y) = (&a[r * 12..r * 12 + 12], &a[(r + 1) * 12..(r + 1) * 12 + 12]);
        assert!(
            x.iter().zip(y).all(|(p, q)| p != q),
            "rows {r} and {}",
            r + 1
        );
    }
    for mask in MASKS {
        let e = expected(mask);
        let diff = e.iter().zip(&a).filter(|(x, y)| x != y).count();
        assert_eq!(diff, 96 * mask.count_ones() as usize, "mask {mask:02X}");
    }
}

#[test]
fn after_each_case_the_lcd_holds_b_in_the_rows_of_the_mask_and_a_in_the_others_at_both_speeds() {
    for start in [Speed::Mhz6, Speed::Mhz15] {
        let mut s = Stub::new(PROBE, start, 0, false);
        for pass in 0..2 {
            for (case, &mask) in MASKS.iter().enumerate() {
                s.run_to_label("BLIT_B_START");
                if case == 0 {
                    s.m.release_key(SCAN_5);
                }
                assert_eq!(
                    s.lcd_bytes_now(),
                    pattern(),
                    "{start:?} {pass}/{case}: A first"
                );
                s.run_to_label("BLIT_B_DONE");
                assert_eq!(s.byte("S_MASK"), mask);
                assert_eq!(
                    s.lcd_bytes_now(),
                    expected(mask),
                    "{start:?} pass {pass}, case {case}, mask {mask:02X}"
                );
            }
            s.until_wait(2 * pass + 1);
            s.run_ms(300);
            s.tap(SCAN_5);
            s.until_wait(2 * pass + 2);
            if pass == 0 {
                s.m.press_key(SCAN_5);
            }
        }
    }
}

trait Now {
    fn lcd_bytes_now(&mut self) -> Vec<u8>;
}

impl Now for Stub {
    fn lcd_bytes_now(&mut self) -> Vec<u8> {
        lcd_bytes(&mut self.m)
    }
}

#[test]
fn every_case_reads_back_no_difference_at_both_speeds() {
    for start in [Speed::Mhz6, Speed::Mhz15] {
        let mut s = Stub::new(PROBE, start, 0, false);
        let got = run_with(&mut s, &[]);
        assert_eq!(got, [clean(), clean()], "{start:?}");
        assert_eq!(s.byte("S_BAD"), 0);
    }
}

fn at(pass: usize, case: usize, poke: Poke) -> At {
    At { pass, case, poke }
}

fn run(pokes: &[At]) -> ([Vec<Res>; 2], u8) {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    let got = run_with(&mut s, pokes);
    (got, s.byte("S_BAD"))
}

/// What the probe holds when the only case that differs is `case` of `pass`.
fn only(pass: usize, case: usize, res: Res) -> [Vec<Res>; 2] {
    let mut want = [clean(), clean()];
    want[pass][case] = res;
    want
}

#[test]
fn a_row_ui_blit_is_made_to_skip_is_counted_as_one_that_should_have_been_sent() {
    let skip_row_2 = 0x55 & !0x04;
    let (got, bad) = run(&[at(0, 5, Poke::Dirty(skip_row_2))]);
    assert_eq!(got, only(0, 5, Res::bad(0x55, 96, 16, 0, 96, 0)));
    assert_eq!(bad, 1);
    let (got, bad) = run(&[at(1, 8, Poke::Dirty(0xFE & !0x80))]);
    assert_eq!(got, only(1, 8, Res::bad(0xFE, 96, 56, 0, 96, 0)));
    assert_eq!(bad, 1);
}

#[test]
fn a_row_ui_blit_is_made_to_send_is_counted_as_one_that_should_have_been_left() {
    let (got, bad) = run(&[at(0, 5, Poke::Dirty(0x55 | 0x02))]);
    assert_eq!(got, only(0, 5, Res::bad(0x55, 96, 8, 0, 0, 96)));
    assert_eq!(bad, 1);
    let (got, _) = run(&[at(1, 10, Poke::Dirty(0x01))]);
    assert_eq!(got, only(1, 10, Res::bad(0x00, 96, 0, 0, 0, 96)));
}

#[test]
fn a_row_sent_with_the_bytes_of_the_row_below_is_counted_and_located() {
    let pokes: Vec<At> = (0..12)
        .map(|c| at(0, 5, Poke::Frame(17 * 12 + c, other(18 * 12 + c))))
        .collect();
    let (got, _) = run(&pokes);
    assert_eq!(got, only(0, 5, Res::bad(0x55, 12, 17, 0, 12, 0)));
}

#[test]
fn bytes_changed_in_a_frame_row_that_is_not_sent_are_not_a_difference() {
    let pokes: Vec<At> = (0..12)
        .map(|c| at(0, 5, Poke::Frame(9 * 12 + c, pat(9 * 12 + c))))
        .collect();
    let (got, bad) = run(&pokes);
    assert_eq!(got, [clean(), clean()]);
    assert_eq!(bad, 0);
}

#[test]
fn the_first_difference_is_the_first_in_row_major_order_and_each_case_has_its_own_slot() {
    let wrong = |row: usize, col: usize| Poke::Frame(row * 12 + col, pat(row * 12 + col));
    let (got, bad) = run(&[
        at(1, 9, wrong(30, 2)),
        at(1, 9, wrong(10, 9)),
        at(0, 0, Poke::Expect(0x03)),
    ]);
    let mut want = [clean(), clean()];
    want[1][9] = Res::bad(0xFF, 2, 10, 9, 2, 0);
    want[0][0] = Res::bad(0x03, 96, 8, 0, 96, 0);
    assert_eq!(got, want);
    assert_eq!(bad, 2);
}

#[test]
fn a_mask_the_probe_expects_that_differs_from_the_one_sent_is_counted_by_the_expected_rows() {
    let cases = [
        (Poke::Expect(0xAA), Res::bad(0xAA, 768, 0, 0, 384, 384)),
        (Poke::Expect(0x57), Res::bad(0x57, 96, 8, 0, 96, 0)),
        (Poke::Expect(0x51), Res::bad(0x51, 96, 16, 0, 0, 96)),
    ];
    for (poke, res) in cases {
        let (got, _) = run(&[at(0, 5, poke)]);
        assert_eq!(got, only(0, 5, res));
    }
}

#[test]
fn counts_above_255_carry_into_the_high_byte() {
    let (got, _) = run(&[at(0, 10, Poke::Expect(0xFF)), at(1, 9, Poke::Expect(0x00))]);
    let mut want = [clean(), clean()];
    want[0][10] = Res::bad(0xFF, 768, 0, 0, 768, 0);
    want[1][9] = Res::bad(0x00, 768, 0, 0, 0, 768);
    assert_eq!(got, want);
}

#[test]
fn the_cases_hold_the_masks_in_order() {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    let got = run_with(&mut s, &[]);
    let masks: Vec<u8> = got[0].iter().map(|r| r.mask).collect();
    assert_eq!(masks, MASKS);
}

const TABLE: [(u16, u16, u16); CASES] = [
    (0, 0, 0),
    (768, 100, 5),
    (1, 1, 0),
    (99, 0, 99),
    (100, 100, 0),
    (255, 255, 0),
    (256, 0, 256),
    (12, 7, 5),
    (0, 0, 0),
    (3, 3, 0),
    (500, 400, 100),
    (0, 0, 0),
    (768, 768, 0),
];

/// Writes `TABLE` into the result slots and `bad` into S_BAD, at the start of a pass's screens.
fn seed(s: &mut Stub, bad: u8) {
    let at = s.label("S_RES");
    for (k, &(t, sent, left)) in TABLE.iter().enumerate() {
        let mut b = Vec::new();
        b.extend(t.to_le_bytes());
        b.extend([5, 7]);
        b.extend(sent.to_le_bytes());
        b.extend(left.to_le_bytes());
        b.push(MASKS[k]);
        s.m.load_ram(at + (k * RES_LEN) as u16, &b);
    }
    s.m.load_ram(s.label("S_BAD"), &[bad]);
}

#[test]
fn the_screens_print_a_line_a_case_with_the_mask_and_the_three_counts() {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    s.run_to_label("SHOW_PASS");
    seed(&mut s, 0);
    assert_eq!(s.printed_until_wait(1), lines('6', 0, 8, &TABLE));
    s.m.press_key(SCAN_5);
    assert_eq!(s.printed_until_wait(2), page2('6', 8, &TABLE, "any key"));
    s.m.release_key(SCAN_5);
    s.run_ms(300);
    s.m.press_key(SCAN_5);
    s.run_to_label("SHOW_PASS");
    s.m.release_key(SCAN_5);
    seed(&mut s, 14);
    assert_eq!(s.printed_until_wait(3), lines('F', 0, 8, &TABLE));
    s.run_ms(300);
    s.m.press_key(SCAN_5);
    assert_eq!(
        s.printed_until_wait(4),
        page2('F', 8, &TABLE, "diff 014 any key")
    );
}

#[test]
fn a_clean_run_ends_on_all_000() {
    let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
    let zero = [(0, 0, 0); CASES];
    let clean_lines = |speed, from, to| lines(speed, from, to, &zero);
    assert_eq!(s.printed_until_wait(1), clean_lines('6', 0, 8));
    s.m.press_key(SCAN_5);
    let mut want = clean_lines('6', 8, CASES);
    want.extend([
        "S mk tot snt lft".into(),
        "F is 15MHz".into(),
        "any key".into(),
    ]);
    assert_eq!(s.printed_until_wait(2), want);
    s.m.release_key(SCAN_5);
    s.run_ms(300);
    s.m.press_key(SCAN_5);
    assert_eq!(s.printed_until_wait(3), clean_lines('F', 0, 8));
    s.m.release_key(SCAN_5);
    s.run_ms(300);
    s.m.press_key(SCAN_5);
    let mut want = clean_lines('F', 8, CASES);
    want.extend([
        "S mk tot snt lft".into(),
        "F is 15MHz".into(),
        "all 000 any key".into(),
    ]);
    assert_eq!(s.printed_until_wait(4), want);
}
