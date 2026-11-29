//! The accesses to the LCD ports one blit of a partial sections frame makes, by kind, counted from the
//! emulator's LCD trace on the stub OS: an in-view move, one whose old row is the first, a scroll, and a
//! full frame to set them against. A full frame writes 2 mode commands, a column command and a row command
//! for each of 12 columns, and 64 data bytes in each: 794 writes, none of which is a row command that
//! is not 80h, a row command after data in a column, or a column command after a shorter column.

use crate::app::*;
use crate::realos::BASE;
use crate::sections_real_cost::*;
use crate::sections_rig::rich;
use crate::theorem_rig::Walker;
use mcemu::LcdAccess;
use std::collections::BTreeMap;

const LCD_CMD: u8 = 0x10;
const LCD_DATA: u8 = 0x11;
const SPEED: u8 = 0x20;

/// The accesses of one blit by kind.
#[derive(Debug, Default, PartialEq, Eq)]
struct Kinds {
    /// Command writes below 20h: the two mode commands.
    modes: usize,
    columns: usize,
    /// Row commands by operand.
    rows: BTreeMap<u8, usize>,
    data: usize,
    /// Reads of the status port.
    polls: usize,
    /// Row commands whose operand is not 80h.
    rows_not_80: usize,
    /// Row commands written after data in the same column.
    rows_after_data: usize,
    /// Column commands that follow a column with fewer than 64 data bytes.
    columns_after_short: usize,
}

impl Kinds {
    fn writes(&self) -> usize {
        self.modes + self.columns + self.rows.values().sum::<usize>() + self.data
    }
}

fn kinds(trace: &[LcdAccess]) -> Kinds {
    let mut k = Kinds::default();
    let (mut seen_column, mut in_column) = (false, 0);
    for a in trace.iter().filter(|a| a.port != SPEED) {
        match (a.port, a.is_write()) {
            (LCD_CMD, false) => k.polls += 1,
            (LCD_DATA, true) => {
                k.data += 1;
                in_column += 1;
            }
            (LCD_CMD, true) => match a.value {
                0x00..=0x1F => k.modes += 1,
                0x20..=0x3F => {
                    k.columns += 1;
                    k.columns_after_short += usize::from(seen_column && in_column != 64);
                    (seen_column, in_column) = (true, 0);
                }
                0x80..=0xBF => {
                    *k.rows.entry(a.value).or_default() += 1;
                    k.rows_not_80 += usize::from(a.value != 0x80);
                    k.rows_after_data += usize::from(in_column > 0);
                }
                other => panic!("a command {other:02X} the blit does not send"),
            },
            other => panic!("an access {other:?} the blit does not make"),
        }
    }
    k
}

/// The frame of a move on the stub's sections screen of 33 titles, drawn as the key asks, and the LCD
/// accesses of the blit that follows it.
fn blit_of(p: &mut Probe, cursor: usize, top: usize, code: u8, full: bool) -> (u8, Kinds) {
    p.put(cursor, top);
    let (status, _) = p.key(code);
    assert_eq!(status, SCR_REDRAW);
    let patch = p.app().label("scr_patch");
    if full {
        p.app().poke(patch, &[0]);
    }
    let app = p.app();
    let draw = app.label("scr_draw");
    app.timed(BASE, draw, In::default());
    app.m.trace_lcd(true);
    let blit = app.label("far_ui_blit");
    app.timed(BASE, blit, In::default());
    let trace = app.m.take_lcd_trace();
    app.m.trace_lcd(false);
    let sent = app.label("ui_sent");
    (app.peek(sent, 1)[0], kinds(&trace))
}

fn rows(of: &[(u8, usize)]) -> BTreeMap<u8, usize> {
    of.iter().copied().collect()
}

#[test]
fn a_partial_sections_blit_makes_these_accesses_to_the_lcd_and_a_full_one_makes_none_of_the_kinds_that_differ()
 {
    let mut p = Probe::on_sections(Walker::on_list(rich(), None, 4).list);
    assert_eq!(p.len, 33);
    let cases = [
        (
            "in view, rows 0, 3 and 4",
            blit_of(&mut p, 22, 20, DOWN_CODE, false),
            0x19,
        ),
        (
            "in view, old row 1",
            blit_of(&mut p, 20, 20, DOWN_CODE, false),
            0x07,
        ),
        (
            "scroll, rows 0 to 6",
            blit_of(&mut p, 25, 20, DOWN_CODE, false),
            0x7F,
        ),
        (
            "full frame",
            blit_of(&mut p, 22, 20, RIGHT_CODE, false),
            0xFF,
        ),
    ];
    for (name, (sent, k), mask) in &cases {
        println!("{name}: ui_sent {sent:02X}, {k:?}, {} writes", k.writes());
        assert_eq!(sent, mask, "{name}: the mask the blit sent");
    }
    let full = &cases[3].1.1;
    assert_eq!(
        *full,
        Kinds {
            modes: 2,
            columns: 12,
            rows: rows(&[(0x80, 12)]),
            data: 768,
            polls: 807,
            ..Kinds::default()
        }
    );
    assert_eq!(full.writes(), 794);
    let writes: Vec<usize> = cases.iter().map(|c| c.1.1.writes()).collect();
    assert_eq!(writes, [326, 314, 698, 794], "writes of each blit");
    let (a, b, c) = (&cases[0].1.1, &cases[1].1.1, &cases[2].1.1);
    assert_eq!(
        *a,
        Kinds {
            modes: 2,
            columns: 12,
            rows: rows(&[(0x80, 12), (0x98, 12)]),
            data: 288,
            polls: 327,
            rows_not_80: 12,
            rows_after_data: 12,
            columns_after_short: 11,
        }
    );
    assert_eq!(
        *b,
        Kinds {
            modes: 2,
            columns: 12,
            rows: rows(&[(0x80, 12)]),
            data: 288,
            polls: 315,
            rows_not_80: 0,
            rows_after_data: 0,
            columns_after_short: 11,
        }
    );
    assert_eq!(
        *c,
        Kinds {
            modes: 2,
            columns: 12,
            rows: rows(&[(0x80, 12)]),
            data: 672,
            polls: 699,
            rows_not_80: 0,
            rows_after_data: 0,
            columns_after_short: 11,
        }
    );
}
