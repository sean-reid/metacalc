//! What the blitcheck tests share: the cases, what the LCD must hold after each, the probe's result
//! slots and the reading of a case's LCD trace. The figures are written out here, not read from
//! the probe. The stub machine and the pattern are the lcdcheck kit's.

#![allow(dead_code)]

use super::kit::{self, LCD_CMD, LCD_DATA, STRIDE, Stub, pat};
use mcemu::{LcdAccess, Machine, Speed, Stop};

pub const PROBE: &str = "blitcheck_probe.z80";
pub const CASES: usize = 13;
pub const PAGE: usize = 8;
pub const RES_LEN: usize = 9;
pub const LCD_ROWS: usize = 64;

/// The masks of the cases, in order: the controls FFh and 00h; rows 0, 3 and 7; rows 1 and 2;
/// rows 0 and 7; every other row; all but row 7 (a scroll by one); all but row 0; a highlight
/// moving from row 2 to row 3; a cursor across rows 2 and 5.
pub const MASKS: [u8; CASES] = [
    0xFF, 0x00, 0x01, 0x08, 0x80, 0x06, 0x81, 0x55, 0xAA, 0x7F, 0xFE, 0x0C, 0x24,
];

/// The most differing cases one screen of the differences lists.
pub const DIFF_LINES: usize = 7;

/// What the probe keeps for one case.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Res {
    pub total: u16,
    pub row: u8,
    pub col: u8,
    pub sent: u16,
    pub left: u16,
    pub mask: u8,
}

pub const CLEAN: Res = Res {
    total: 0,
    row: 0xFF,
    col: 0xFF,
    sent: 0,
    left: 0,
    mask: 0,
};

impl Res {
    pub fn of(mask: u8) -> Res {
        Res { mask, ..CLEAN }
    }

    pub fn bad(mask: u8, total: u16, row: u8, col: u8, sent: u16, left: u16) -> Res {
        Res {
            total,
            row,
            col,
            sent,
            left,
            mask,
        }
    }

    fn from(b: &[u8]) -> Res {
        Res {
            total: u16::from_le_bytes([b[0], b[1]]),
            row: b[2],
            col: b[3],
            sent: u16::from_le_bytes([b[4], b[5]]),
            left: u16::from_le_bytes([b[6], b[7]]),
            mask: b[8],
        }
    }
}

/// The result slots of the pass that has just ended.
pub fn results(s: &mut Stub) -> Vec<Res> {
    let at = s.label("S_RES");
    s.peek(at, CASES * RES_LEN)
        .chunks(RES_LEN)
        .map(Res::from)
        .collect()
}

/// The results of a run with no difference.
pub fn clean() -> Vec<Res> {
    MASKS.iter().map(|&m| Res::of(m)).collect()
}

pub fn in_mask(mask: u8, row: usize) -> bool {
    mask >> (row / 8) & 1 == 1
}

/// Byte `i` of pattern B: the complement of pattern A's.
pub fn other(i: usize) -> u8 {
    !pat(i)
}

/// The LCD after a case: pattern B in the text rows of `mask`, pattern A in the others, 12 bytes a
/// pixel row.
pub fn expected(mask: u8) -> Vec<u8> {
    (0..LCD_ROWS * STRIDE)
        .map(|i| {
            if in_mask(mask, i / STRIDE) {
                other(i)
            } else {
                pat(i)
            }
        })
        .collect()
}

/// The LCD's bytes, 12 a pixel row.
pub fn lcd_bytes(m: &mut Machine) -> Vec<u8> {
    let lcd = m.lcd_ram();
    (0..LCD_ROWS)
        .flat_map(|row| {
            let lcd = &lcd;
            (0..STRIDE).map(move |col| {
                (0..8).fold(0u8, |b, bit| {
                    (b << 1) | u8::from(lcd.pixel(col * 8 + bit, row))
                })
            })
        })
        .collect()
}

/// The runs of set bits of a mask as `(first row, rows)`, in text rows.
pub fn runs(mask: u8) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for r in 0..8 {
        if mask >> r & 1 == 1 {
            match out.last_mut() {
                Some((first, len)) if *first + *len == r => *len += 1,
                _ => out.push((r, 1)),
            }
        }
    }
    out
}

/// The accesses of one blit, counted as ui_blit's header names them.
#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub struct Kinds {
    pub columns: usize,
    pub data: usize,
    pub rows: usize,
    pub row_not_80: usize,
    pub row_after_data: usize,
    pub column_after_short: usize,
}

/// Counts the writes of a blit's trace.
pub fn kinds(trace: &[LcdAccess]) -> Kinds {
    let mut k = Kinds::default();
    let (mut in_column, mut column_seen) = (0usize, false);
    for a in trace.iter().filter(|a| a.is_write()) {
        match (a.port, a.value) {
            (LCD_DATA, _) => {
                k.data += 1;
                in_column += 1;
            }
            (LCD_CMD, 0x20..=0x2B) => {
                k.columns += 1;
                if column_seen && in_column < 64 {
                    k.column_after_short += 1;
                }
                (in_column, column_seen) = (0, true);
            }
            (LCD_CMD, 0x80..=0xBF) => {
                k.rows += 1;
                k.row_not_80 += usize::from(a.value != 0x80);
                k.row_after_data += usize::from(in_column > 0);
            }
            _ => {}
        }
    }
    k
}

/// What a blit of `mask` must make, from the rules of ui_blit's header: the full mask sends every
/// column whole with one row command, the empty mask sends no column, any other sends in each of
/// the 12 columns a column command and a row command and the eight rows of each run.
pub fn mirror(mask: u8) -> Kinds {
    let runs = runs(mask);
    match mask {
        0x00 => Kinds::default(),
        0xFF => Kinds {
            columns: 12,
            data: 768,
            rows: 12,
            ..Kinds::default()
        },
        _ => Kinds {
            columns: 12,
            data: 12 * 8 * runs.iter().map(|r| r.1).sum::<usize>(),
            rows: 12 * runs.len(),
            row_not_80: 12 * runs.iter().filter(|r| r.0 != 0).count(),
            row_after_data: 12 * (runs.len() - 1),
            column_after_short: 11,
        },
    }
}

/// The data bytes a blit of `mask` writes, in order: for each byte column, the rows of each run
/// of text rows, from pattern B.
pub fn data_sent(mask: u8) -> Vec<u8> {
    let mut out = Vec::new();
    if mask == 0 {
        return out;
    }
    for col in 0..STRIDE {
        for (first, len) in runs(mask) {
            for row in first * 8..(first + len) * 8 {
                out.push(other(row * STRIDE + col));
            }
        }
    }
    out
}

/// The commands a blit of `mask` writes, in order: the two modes, then for each byte column its
/// column command and the row command of each run, 80h + 8 * first row. The empty mask writes the
/// modes only, the full mask one 80h a column.
pub fn commands(mask: u8) -> Vec<u8> {
    let mut out = vec![0x01, 0x05];
    if mask == 0 {
        return out;
    }
    for col in 0..STRIDE as u8 {
        out.push(0x20 + col);
        match mask {
            0xFF => out.push(0x80),
            _ => out.extend(runs(mask).iter().map(|r| 0x80 + 8 * r.0 as u8)),
        }
    }
    out
}

/// The commands of a read-back through the driver: the modes, then a column and row 0 for each
/// byte column.
pub fn read_commands() -> Vec<u8> {
    let mut out = vec![0x01, 0x05];
    for col in 0..STRIDE as u8 {
        out.extend([0x20 + col, 0x80]);
    }
    out
}

/// The clocks from the access before each row command's write, which is the last status read, to
/// the write.
pub fn row_gaps(trace: &[LcdAccess]) -> Vec<u32> {
    let mut out = Vec::new();
    for (i, a) in trace.iter().enumerate() {
        if a.is_write() && a.port == LCD_CMD && (0x80..=0xBF).contains(&a.value) {
            let before = trace[i - 1];
            assert!(
                !before.is_write() && before.port == LCD_CMD,
                "a status read comes before a row command"
            );
            out.push(a.clock.wrapping_sub(before.clock));
        }
    }
    out
}

/// The status reads before each write, in order of the writes.
pub fn polls_before_writes(trace: &[LcdAccess]) -> Vec<usize> {
    let (mut run, mut out) = (0, Vec::new());
    for a in trace {
        if a.is_write() {
            out.push(run);
            run = 0;
        } else if a.port == LCD_CMD {
            run += 1;
        }
    }
    out
}

/// A change the test makes to the probe's memory in one case of one pass: to ui_dirty or the frame
/// just before the case's partial blit, which changes what ui_blit sends, or to the mask the probe
/// compares with, just after the read-back, which changes what it expects.
#[derive(Clone, Copy)]
pub enum Poke {
    Dirty(u8),
    Frame(usize, u8),
    Expect(u8),
}

#[derive(Clone, Copy)]
pub struct At {
    pub pass: usize,
    pub case: usize,
    pub poke: Poke,
}

/// Runs both passes with the pokes, pressing a key at each wait but the last of the first pass,
/// and returns the result slots of each pass as the probe held them at its first screen. The
/// probe is left at its last wait, the final screen. The key that ends the first pass's screens
/// is let go at the start of the second pass's first case, so no time runs between.
pub fn run_with(s: &mut Stub, pokes: &[At]) -> [Vec<Res>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    let mut waits = 0u8;
    for (pass, slot) in out.iter_mut().enumerate() {
        for case in 0..CASES {
            let here = |p: &&At| p.pass == pass && p.case == case;
            s.run_to_label("BLIT_B_START");
            if case == 0 {
                s.m.release_key(kit::SCAN_5);
            }
            assert_eq!(usize::from(s.byte("S_PASS")), pass);
            assert_eq!(usize::from(s.byte("S_CASE")), case, "pass {pass}");
            for p in pokes.iter().filter(here) {
                match p.poke {
                    Poke::Dirty(m) => s.m.load_ram(s.label("UI_DIRTY"), &[m]),
                    Poke::Frame(at, v) => s.poke_frame(at, v),
                    Poke::Expect(_) => {}
                }
            }
            s.run_to_label("READ_DONE");
            for p in pokes.iter().filter(here) {
                if let Poke::Expect(m) = p.poke {
                    s.m.load_ram(s.label("S_MASK"), &[m]);
                }
            }
        }
        s.until_wait(waits + 1);
        *slot = results(s);
        let differing = slot.iter().filter(|r| r.total > 0).count();
        let here = 2 + differing.div_ceil(DIFF_LINES) as u8;
        for k in 1..=here {
            s.until_wait(waits + k);
            if pass == 0 && k == here {
                s.m.press_key(kit::SCAN_5);
            } else {
                s.run_ms(300);
                s.tap(kit::SCAN_5);
            }
        }
        waits += here;
    }
    s.until_wait(waits + 1);
    out
}

/// The lines of cases `from` to `to` as the probe prints them: the speed letter, the mask in hex
/// and the three counts of `res`.
pub fn lines(speed: char, from: usize, to: usize, res: &[(u16, u16, u16)]) -> Vec<String> {
    (from..to)
        .map(|k| {
            let (t, s, l) = res[k];
            format!("{speed} {:02X} {t:03} {s:03} {l:03}", MASKS[k])
        })
        .collect()
}

/// The second screen of a pass: the lines of cases `from` on, the column names, the speed letters
/// and `last` on the last row.
pub fn page2(speed: char, from: usize, res: &[(u16, u16, u16)], last: &str) -> Vec<String> {
    let mut rows = lines(speed, from, CASES, res);
    rows.extend(["S mk tot snt lft".into(), "F is 15MHz".into(), last.into()]);
    rows
}

pub const SCAN_CLEAR: u8 = 0x0F;

/// The speed an app left the machine at, from how the stub says it stopped.
pub fn left_at(stop: Stop) -> Speed {
    match stop {
        Stop::Exited => Speed::Mhz6,
        Stop::BadExit(left) => left.speed,
        other => panic!("the probe did not leave: {other:?}"),
    }
}

/// The values written to the speed port since the trace was last taken.
pub fn speeds_written(s: &mut Stub) -> Vec<u8> {
    s.m.take_lcd_trace()
        .iter()
        .filter(|a| a.is_write() && a.port == kit::PORT_SPEED)
        .map(|a| a.value)
        .collect()
}
