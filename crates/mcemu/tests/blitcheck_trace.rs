//! The accesses to the LCD ports that the probe's blit of each case makes, from the trace of the
//! stub machine's controller: the ones ui_blit's header names for a partial blit, counted per case
//! against the figures the header's rules give and against a table written out here.

#[path = "common/blitcheck.rs"]
mod bk;
#[path = "common/keytables.rs"]
mod keytables;
#[path = "common/lcdcheck.rs"]
mod kit;
#[path = "common/realos.rs"]
mod realos;

use bk::*;
use kit::{LCD_CMD, LCD_DATA, SCAN_5, Stub};
use mcemu::{LcdAccess, Speed};

/// One case's partial blit, and the read-back after it.
struct Case {
    pass: usize,
    case: usize,
    blit: Vec<LcdAccess>,
    read: Vec<LcdAccess>,
}

/// Runs both passes on a stub that starts at `start`, taking the LCD trace of each case's second
/// blit and of its read-back.
fn cases(start: Speed) -> Vec<Case> {
    let mut s = Stub::new(PROBE, start, 0, true);
    let mut out = Vec::new();
    for pass in 0..2 {
        for case in 0..CASES {
            s.run_to_label("BLIT_A_DONE");
            if case == 0 {
                s.m.release_key(SCAN_5);
            }
            s.m.take_lcd_trace();
            s.run_to_label("BLIT_B_DONE");
            let blit = s.m.take_lcd_trace();
            s.run_to_label("READ_DONE");
            let read = s.m.take_lcd_trace();
            out.push(Case {
                pass,
                case,
                blit,
                read,
            });
        }
        s.until_wait(2 * pass as u8 + 1);
        s.run_ms(300);
        s.tap(SCAN_5);
        s.until_wait(2 * pass as u8 + 2);
        if pass == 0 {
            s.m.press_key(SCAN_5);
        }
    }
    out
}

fn writes(trace: &[LcdAccess], port: u8) -> Vec<u8> {
    trace
        .iter()
        .filter(|a| a.is_write() && a.port == port)
        .map(|a| a.value)
        .collect()
}

fn reads(trace: &[LcdAccess], port: u8) -> usize {
    trace
        .iter()
        .filter(|a| !a.is_write() && a.port == port)
        .count()
}

/// For each mask of the cases: the row commands, those with an operand other than 80h, those after
/// data in a column, and the column commands after a column shorter than 64 rows.
const KINDS: [(u8, usize, usize, usize, usize); CASES] = [
    (0xFF, 12, 0, 0, 0),
    (0x00, 0, 0, 0, 0),
    (0x01, 12, 0, 0, 11),
    (0x08, 12, 12, 0, 11),
    (0x80, 12, 12, 0, 11),
    (0x06, 12, 12, 0, 11),
    (0x81, 24, 12, 12, 11),
    (0x55, 48, 36, 36, 11),
    (0xAA, 48, 48, 36, 11),
    (0x7F, 12, 0, 0, 11),
    (0xFE, 12, 12, 0, 11),
    (0x0C, 12, 12, 0, 11),
    (0x24, 24, 24, 12, 11),
];

#[test]
fn each_cases_blit_makes_the_accesses_the_header_names_and_the_data_and_commands_of_its_mask() {
    for start in [Speed::Mhz6, Speed::Mhz15] {
        for c in cases(start) {
            let mask = MASKS[c.case];
            let at = format!(
                "{start:?}, pass {}, case {} (mask {mask:02X})",
                c.pass, c.case
            );
            let k = kinds(&c.blit);
            assert_eq!(k, mirror(mask), "{at}: from the header's rules");
            let (m, rows, not80, after, short) = KINDS[c.case];
            assert_eq!(m, mask);
            assert_eq!(
                (k.rows, k.row_not_80, k.row_after_data, k.column_after_short),
                (rows, not80, after, short),
                "{at}: from the table"
            );
            assert_eq!(writes(&c.blit, LCD_CMD), commands(mask), "{at}: commands");
            assert_eq!(writes(&c.blit, LCD_DATA), data_sent(mask), "{at}: data");
            assert_eq!(reads(&c.blit, LCD_DATA), 0, "{at}: no data read");
            assert!(
                c.blit.iter().all(|a| matches!(a.port, LCD_CMD | LCD_DATA)),
                "{at}: only the LCD ports"
            );
        }
    }
}

#[test]
fn the_case_list_exercises_each_of_the_new_accesses_in_each_pass() {
    for start in [Speed::Mhz6, Speed::Mhz15] {
        let all = cases(start);
        for pass in 0..2 {
            let ks: Vec<Kinds> = all
                .iter()
                .filter(|c| c.pass == pass)
                .map(|c| kinds(&c.blit))
                .collect();
            assert_eq!(ks.len(), CASES);
            let sum = |f: fn(&Kinds) -> usize| ks.iter().map(f).sum::<usize>();
            let (not80, after, short) = (
                sum(|k| k.row_not_80),
                sum(|k| k.row_after_data),
                sum(|k| k.column_after_short),
            );
            let row_cmds = sum(|k| k.rows);
            println!(
                "{start:?} pass {pass}: row commands {row_cmds}, not 80h {not80}, after data {after}, after a short column {short}"
            );
            assert_eq!((row_cmds, not80, after, short), (240, 180, 96, 121));
            assert!(not80 > 0 && after > 0 && short > 0);
            let partial = ks.iter().filter(|k| k.rows > 0 && k.column_after_short > 0);
            assert_eq!(partial.count(), 11, "the cases that take the run list");
        }
    }
}

#[test]
fn the_read_back_after_each_case_makes_only_its_own_accesses() {
    for start in [Speed::Mhz6, Speed::Mhz15] {
        for c in cases(start) {
            let at = format!("{start:?}, pass {}, case {}", c.pass, c.case);
            assert_eq!(writes(&c.read, LCD_CMD), read_commands(), "{at}: commands");
            assert_eq!(
                writes(&c.read, LCD_DATA),
                Vec::<u8>::new(),
                "{at}: no data write"
            );
            assert_eq!(reads(&c.read, LCD_DATA), 12 * 65, "{at}: data reads");
            assert!(
                c.read.iter().all(|a| matches!(a.port, LCD_CMD | LCD_DATA)),
                "{at}: only the LCD ports"
            );
        }
    }
}

#[test]
fn a_partial_blits_row_commands_follow_their_last_poll_three_clocks_sooner_than_a_full_blits() {
    let all = cases(Speed::Mhz6);
    for pass in 0..2 {
        let gaps = |wanted: &dyn Fn(u8) -> bool| -> Vec<u32> {
            all.iter()
                .filter(|c| c.pass == pass && wanted(MASKS[c.case]))
                .flat_map(|c| row_gaps(&c.blit))
                .collect()
        };
        let full = gaps(&|m| m == 0xFF);
        let partial = gaps(&|m| m != 0xFF);
        println!(
            "pass {pass}: row command after the last poll, clocks: full {:?}, partial {:?}",
            full.first(),
            partial.first()
        );
        assert_eq!(full.len(), 12, "the full blit's row commands");
        assert_eq!(partial.len(), 228, "the partial blits' row commands");
        assert!(full.iter().all(|&g| g == 31), "{full:?}");
        assert!(partial.iter().all(|&g| g == 28), "{partial:?}");
    }
}

#[test]
fn with_a_controller_that_never_clears_each_wait_ends_at_its_limit_and_every_write_is_still_made() {
    // The record holds 65536 accesses, which a blit of more than two rows overruns with polls.
    let small: Vec<(usize, &u8)> = MASKS
        .iter()
        .enumerate()
        .filter(|(_, m)| m.count_ones() <= 2)
        .collect();
    assert_eq!(small.len(), 8, "the masks of at most two rows");
    for (case, &mask) in small {
        let mut s = Stub::new(PROBE, Speed::Mhz6, 0, false);
        for _ in 0..=case {
            s.run_to_label("BLIT_B_START");
        }
        assert_eq!(usize::from(s.byte("S_CASE")), case);
        s.m.stick_lcd_busy(true);
        s.m.trace_lcd(true);
        s.run_to_label("BLIT_B_DONE");
        let trace = s.m.take_lcd_trace();
        let polls = polls_before_writes(&trace);
        let writes = commands(mask).len() + data_sent(mask).len();
        assert_eq!(polls.len(), writes, "mask {mask:02X}: every write is made");
        assert!(
            polls.iter().all(|&p| p == 255),
            "mask {mask:02X}: {polls:?}"
        );
        assert_eq!(kinds(&trace), mirror(mask), "mask {mask:02X}");
    }
}
