//! The blit against main's: a full mask reaches the LCD's ports exactly as main's blit does, and a
//! partial mask keeps the gaps main's data bytes have and gives every command the gap main gives.
//! Gaps are in CPU clocks, which count a clock more for each opcode fetch from flash, so a gap
//! holds both the T-states and the fetches between two accesses.

use crate::blit::SETTINGS;
use crate::masks::{dirty_at, expected, frames};
use crate::support::*;
use mcemu::{LcdAccess, Speed};
use std::collections::BTreeSet;

pub(crate) const CMD: u8 = 0x10;
const DATA: u8 = 0x11;
pub(crate) const WINDOWS: [u32; 2] = [50, 60];

/// The accesses to ports 10h and 11h of one blit of `mask` on a frame of noise, `ui_blit` or
/// main's `ui_blit_ref`, both in the `REF` image.
pub(crate) fn trace(
    settings: (Speed, bool),
    window: u32,
    mask: u8,
    reference: bool,
) -> Vec<LcdAccess> {
    let (_, frame) = frames();
    let script = [
        Op::SetFrame(frame),
        Op::SetVar(dirty_at(), mask),
        Op::ClearLcdWrites,
        if reference { Op::BlitRef } else { Op::Blit },
    ];
    let got = run_window(REF, settings, window, &script);
    assert_eq!(
        got.vars[usize::from(dirty_at())],
        if reference { mask } else { 0 },
        "the blit took the mask"
    );
    got.lcd_trace
}

/// One write of a trace with the gaps around it. `after` is the clocks from the write to the next
/// access, which is a poll, `into` the clocks from the write before it to the write's first poll
/// (what the byte waits after the access before it), and `before` the clocks from the last poll to
/// the write. `pos` is the number of data writes since the last command, for a data write.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub port: u8,
    pub value: u8,
    pub after: Option<u32>,
    pub into: Option<u32>,
    pub before: u32,
    pub pos: usize,
}

pub(crate) fn steps(trace: &[LcdAccess]) -> Vec<Step> {
    let mut out: Vec<Step> = vec![];
    for (i, w) in trace.iter().enumerate().filter(|(_, a)| a.is_write()) {
        assert!(
            i > 0 && !trace[i - 1].is_write(),
            "a write with no poll before it"
        );
        let after = trace.get(i + 1).map(|n| {
            assert!(!n.is_write(), "two writes in a row");
            n.clock - w.clock
        });
        let pos = match out.last() {
            Some(p) if w.port == DATA && p.port == DATA => p.pos + 1,
            _ => 0,
        };
        out.push(Step {
            port: w.port,
            value: w.value,
            after,
            into: out.last().and_then(|p| p.after),
            before: w.clock - trace[i - 1].clock,
            pos,
        });
    }
    out
}

/// The gaps of main's full frame, in clocks, as a printed run gives them.
#[derive(Debug, PartialEq, Eq)]
struct Gaps {
    /// What a data byte waits from the write before it to its first poll: inside a block, at a
    /// block's head after the four loop instructions, and after a row command.
    in_block: u32,
    boundary: u32,
    first: u32,
    /// Last poll to write of a data byte.
    before: u32,
    /// The last data write of a column to the next command's first poll.
    column_end: u32,
    /// A command's write to its first poll: the two modes, a column command and a row command.
    mode1: u32,
    mode2: u32,
    column: u32,
    row: u32,
}

impl Gaps {
    fn slowest(&self) -> u32 {
        self.mode1.max(self.mode2).max(self.column).max(self.row)
    }

    fn data_into(&self) -> BTreeSet<u32> {
        BTreeSet::from([self.in_block, self.boundary, self.first])
    }
}

/// What the reference's full frame gives; each gap must be the one value, or the frame is not main's.
fn measure(reference: &[Step]) -> Gaps {
    let one = |what: &str, values: BTreeSet<u32>| -> u32 {
        assert_eq!(values.len(), 1, "{what}: {values:?}");
        *values.iter().next().unwrap()
    };
    let data: Vec<&Step> = reference.iter().filter(|s| s.port == DATA).collect();
    let into = |keep: &dyn Fn(&Step) -> bool| -> BTreeSet<u32> {
        data.iter()
            .filter(|s| keep(s))
            .filter_map(|s| s.into)
            .collect()
    };
    let cmds = |keep: &dyn Fn(&Step) -> bool| -> BTreeSet<u32> {
        reference
            .iter()
            .filter(|s| s.port == CMD && keep(s))
            .filter_map(|s| s.after)
            .collect()
    };
    Gaps {
        in_block: one("in block", into(&|s| s.pos % 8 != 0)),
        boundary: one("block head", into(&|s| s.pos % 8 == 0 && s.pos != 0)),
        first: one("after a row command", into(&|s| s.pos == 0)),
        before: one(
            "last poll to write",
            data.iter().map(|s| s.before).collect(),
        ),
        column_end: one(
            "column end",
            data.iter()
                .filter(|s| s.pos == 63)
                .filter_map(|s| s.after)
                .collect(),
        ),
        mode1: one("mode 1", cmds(&|s| s.value == 0x01)),
        mode2: one("mode 2", cmds(&|s| s.value == 0x05)),
        column: one("column command", cmds(&|s| (0x20..0x2C).contains(&s.value))),
        row: one("row command", cmds(&|s| s.value == 0x80)),
    }
}

/// The reference's full frame at each of `SETTINGS` and then each of `WINDOWS`, from a printed run:
/// its gaps, which a busy window does not change, and the number of status reads, which it does.
const REFERENCE: [[(Gaps, usize); 2]; 4] = [
    [
        (
            Gaps {
                in_block: 62,
                boundary: 107,
                first: 85,
                before: 23,
                column_end: 161,
                mode1: 32,
                mode2: 77,
                column: 32,
                row: 85,
            },
            807,
        ),
        (
            Gaps {
                in_block: 62,
                boundary: 107,
                first: 85,
                before: 23,
                column_end: 161,
                mode1: 32,
                mode2: 77,
                column: 32,
                row: 85,
            },
            1479,
        ),
    ],
    [
        (
            Gaps {
                in_block: 70,
                boundary: 115,
                first: 93,
                before: 23,
                column_end: 169,
                mode1: 40,
                mode2: 85,
                column: 40,
                row: 93,
            },
            2287,
        ),
        (
            Gaps {
                in_block: 70,
                boundary: 115,
                first: 93,
                before: 23,
                column_end: 169,
                mode1: 40,
                mode2: 85,
                column: 40,
                row: 93,
            },
            3043,
        ),
    ],
    [
        (
            Gaps {
                in_block: 55,
                boundary: 95,
                first: 75,
                before: 21,
                column_end: 144,
                mode1: 29,
                mode2: 69,
                column: 29,
                row: 75,
            },
            1479,
        ),
        (
            Gaps {
                in_block: 55,
                boundary: 95,
                first: 75,
                before: 21,
                column_end: 144,
                mode1: 29,
                mode2: 69,
                column: 29,
                row: 75,
            },
            1493,
        ),
    ],
    [
        (
            Gaps {
                in_block: 63,
                boundary: 104,
                first: 84,
                before: 21,
                column_end: 154,
                mode1: 37,
                mode2: 78,
                column: 37,
                row: 84,
            },
            2287,
        ),
        (
            Gaps {
                in_block: 63,
                boundary: 104,
                first: 84,
                before: 21,
                column_end: 154,
                mode1: 37,
                mode2: 78,
                column: 37,
                row: 84,
            },
            3055,
        ),
    ],
];

pub(crate) fn data_masks() -> Vec<u8> {
    let mut masks: Vec<u8> = (0..8).map(|r| 1 << r).collect();
    masks.extend([0x03, 0x66, 0x81, 0x55, 0xAA, 0x7E]);
    masks
}

pub(crate) fn runs(mask: u8) -> usize {
    (mask & !(mask << 1)).count_ones() as usize
}

#[test]
fn the_reference_is_main_with_the_gaps_and_counts_the_tests_state() {
    for (n, settings) in SETTINGS.into_iter().enumerate() {
        for (w, window) in WINDOWS.into_iter().enumerate() {
            let r = trace(settings, window, 0xFF, true);
            let (gaps, reads) = &REFERENCE[n][w];
            let at = format!("{settings:?} window {window}");
            assert_eq!(
                r.iter().filter(|a| a.is_write()).count(),
                794,
                "{at}: writes"
            );
            assert_eq!(
                r.iter().filter(|a| !a.is_write()).count(),
                *reads,
                "{at}: reads"
            );
            assert_eq!(&measure(&steps(&r)), gaps, "{at}");
        }
    }
}

#[test]
fn a_full_mask_reaches_the_lcd_access_for_access_as_main_does() {
    let (a, b) = (REF.code, REAL.code);
    assert_eq!(&a[..b.len()], b, "the image holds the real canvas");
    assert_eq!(label(REF, "ui_blit"), label(REAL, "ui_blit"));
    for (n, settings) in SETTINGS.into_iter().enumerate() {
        for (w, window) in WINDOWS.into_iter().enumerate() {
            let at = format!("{settings:?} window {window}");
            let real = trace(settings, window, 0xFF, false);
            let reference = trace(settings, window, 0xFF, true);
            assert_eq!(real.len(), 794 + REFERENCE[n][w].1, "{at}: accesses");
            assert_eq!(real.len(), reference.len(), "{at}");
            for (i, (x, y)) in real.iter().zip(&reference).enumerate() {
                assert_eq!(
                    (x.port, x.is_write(), x.value, x.clock - real[0].clock),
                    (y.port, y.is_write(), y.value, y.clock - reference[0].clock),
                    "{at}: access {i}"
                );
            }
        }
    }
}

fn check_partial(settings: (Speed, bool), window: u32, mask: u8, gaps: &Gaps) {
    let (_, frame) = frames();
    let sent = steps(&trace(settings, window, mask, false));
    let at = format!("{settings:?} window {window} mask {mask:02X}");
    let got: Vec<(u8, u8)> = sent.iter().map(|s| (s.port, s.value)).collect();
    assert_eq!(got, expected(&frame, mask), "{at}: the writes");
    let allowed = gaps.data_into();
    let (mut inside, mut after_data, mut row_after_data) = (0, 0, 0);
    for (i, s) in sent.iter().enumerate() {
        if s.port == DATA {
            let into = s.into.expect("a data byte follows a write");
            assert_eq!(s.before, gaps.before, "{at}: write {i}, last poll to write");
            assert!(allowed.contains(&into), "{at}: write {i} waits {into}");
            if s.pos % 8 != 0 {
                assert_eq!(into, gaps.in_block, "{at}: write {i} inside a block");
                inside += 1;
            }
            continue;
        }
        let floor = match s.value {
            0x01 => gaps.mode1,
            0x05 => gaps.mode2,
            0x20..=0x2B => gaps.column,
            _ => gaps.row,
        };
        if let Some(after) = s.after {
            assert!(
                after >= floor,
                "{at}: command {:02X} waits {after}",
                s.value
            );
            if s.value >= 0x80 && sent[i - 1].port == DATA {
                assert!(
                    after >= gaps.slowest(),
                    "{at}: row command after data waits {after}"
                );
            }
        }
        if i > 0 && sent[i - 1].port == DATA {
            let before = sent[i - 1].after.expect("data before a command");
            assert!(
                before >= gaps.column_end,
                "{at}: data then {:02X} waits {before}",
                s.value
            );
            after_data += 1;
            row_after_data += usize::from(s.value >= 0x80);
        }
    }
    assert_eq!(
        inside,
        12 * 8 * 7 * mask.count_ones() as usize / 8,
        "{at}: bytes inside a block"
    );
    assert_eq!(
        after_data,
        11 + 12 * (runs(mask) - 1),
        "{at}: commands that follow data"
    );
    assert_eq!(
        row_after_data,
        12 * (runs(mask) - 1),
        "{at}: row commands that follow data"
    );
}

#[test]
fn a_partial_mask_keeps_the_gaps_of_a_full_frames_data_and_gives_every_command_main_s_gap_or_more()
{
    for (n, settings) in SETTINGS.into_iter().enumerate() {
        for (w, window) in WINDOWS.into_iter().enumerate() {
            for mask in data_masks() {
                check_partial(settings, window, mask, &REFERENCE[n][w].0);
            }
        }
    }
    assert!(
        data_masks().iter().any(|&m| runs(m) == 4),
        "a four-run mask"
    );
    assert!(data_masks().iter().any(|&m| runs(m) == 2), "a two-run mask");
}

/// The gaps the partial path gives a command, mask 55h, in clocks at each of `SETTINGS`: the second
/// mode command to the first poll, a column command, a row command (which waits the same at a
/// column's head and after data), the last data write of a column to the next column command, and
/// to a row command after data. Each is at least the reference's, and a row command's is a data
/// block head's.
const PARTIAL: [[u32; 5]; 4] = [
    [96, 86, 107, 175, 165],
    [104, 94, 115, 183, 173],
    [86, 75, 95, 157, 146],
    [95, 84, 104, 167, 156],
];

#[test]
fn the_partial_path_gives_its_commands_the_gaps_its_instructions_add_up_to() {
    for (n, settings) in SETTINGS.into_iter().enumerate() {
        let sent = steps(&trace(settings, 50, 0x55, false));
        let cmd = |keep: &dyn Fn(&Step) -> bool| -> BTreeSet<u32> {
            sent.iter()
                .filter(|s| s.port == CMD && keep(s))
                .filter_map(|s| s.after)
                .collect()
        };
        let ended = |keep: &dyn Fn(&Step) -> bool| -> BTreeSet<u32> {
            sent.windows(2)
                .filter(|w| w[0].port == DATA && w[1].port == CMD && keep(&w[1]))
                .filter_map(|w| w[0].after)
                .collect()
        };
        let one = |v: BTreeSet<u32>| {
            assert_eq!(v.len(), 1, "{settings:?}: {v:?}");
            *v.iter().next().unwrap()
        };
        let got = [
            one(cmd(&|s| s.value == 0x05)),
            one(cmd(&|s| (0x20..0x2C).contains(&s.value))),
            one(cmd(&|s| s.value >= 0x80)),
            one(ended(&|s| (0x20..0x2C).contains(&s.value))),
            one(ended(&|s| s.value >= 0x80)),
        ];
        assert_eq!(got, PARTIAL[n], "{settings:?}");
        let reference = &REFERENCE[n][0].0;
        assert!(got[0] >= reference.mode2 && got[1] >= reference.column);
        assert!(got[2] >= reference.row && got[3] >= reference.column_end);
        assert!(got[4] >= reference.column_end);
        assert_eq!(
            got[2], reference.boundary,
            "{settings:?}: a block head's gap"
        );
    }
}

#[test]
fn a_full_mask_costs_main_s_blit_and_the_dispatch() {
    let (_, frame) = frames();
    let script = |op: Op| {
        [
            Op::SetFrame(frame.clone()),
            Op::SetVar(dirty_at(), 0xFF),
            op,
        ]
    };
    for settings in SETTINGS {
        let blit = run_code(REF, REF.code, settings, &script(Op::Blit), true).tstates;
        let main = run_code(REF, REF.code, settings, &script(Op::BlitRef), true).tstates;
        println!("{settings:?}: the full mask {blit} T-states, main's blit {main}");
        assert!(blit > main, "{settings:?}: the dispatch costs");
        assert!(
            blit - main < 150,
            "{settings:?}: {} T-states over main's",
            blit - main
        );
    }
}
