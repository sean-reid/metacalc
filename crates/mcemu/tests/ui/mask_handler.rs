//! The masked blit and the clears with the timer's handler running: before or after, never inside, and what
//! each way of losing a DI shows.

use crate::masks::*;
use crate::support::*;
use mcemu::Speed;

/// The row the handler marks in `ui_dirty`, row 5.
const HANDLER_BIT: u8 = 0x20;
/// The RAM byte that holds the bit the next run of the handler marks: it starts at `HANDLER_BIT` and
/// moves up one bit a run, so a mark lost to the blit's clear is not hidden by an earlier run's.
const HANDLER_NEXT: u16 = 0xC800;
/// The frame byte the handler sets, in row 1, and the value it sets.
const HANDLER_AT: u16 = REAL.frame + 96 + 5;
const HANDLER_BYTE: u8 = 0xC3;
/// The sweep of waits before the blit, in rounds of 26 T-states: wider than the timer's period, 11,719
/// T-states at 6 MHz, so the interrupt arrives at every point of the blit and of the calls before it.
const PHASES: std::ops::RangeInclusive<u16> = 1..=520;
/// The stub timer's period at 6 MHz: a blit that takes longer has an interrupt due inside it, which it
/// holds to its end.
const TIMER_PERIOD: u32 = 11_719;
/// More than the longest blit with its waits and the handlers.
const RUN_LIMIT: u32 = 3_000_000;

/// The stub with a handler that sends the LCD command that puts the row counter back at the top,
/// marks `HANDLER_BIT` in `ui_dirty` and sets one frame byte, as a handler that drew would.
fn writing_rom() -> Vec<u8> {
    let mut rom = mcemu::STUB_ROM.to_vec();
    assert_eq!(rom[0x38], 0xC3, "jp isr");
    let at = (0x100..0x3F00)
        .find(|&a| rom[a..a + 64].iter().all(|&b| b == 0xFF))
        .expect("room for a handler");
    let word = |a: u16| a.to_le_bytes();
    let dirty = REAL.vars + u16::from(dirty_at());
    let mut isr = vec![0xF5, 0xDB, 0x03, 0xF5, 0xAF, 0xD3, 0x03, 0xF1, 0xD3, 0x03];
    isr.extend([0x3E, 0x80, 0xD3, 0x10]);
    isr.push(0xC5);
    isr.extend([
        0x3A,
        word(HANDLER_NEXT)[0],
        word(HANDLER_NEXT)[1],
        0x4F,
        0x87,
    ]);
    isr.extend([0x32, word(HANDLER_NEXT)[0], word(HANDLER_NEXT)[1]]);
    isr.extend([0x3A, word(dirty)[0], word(dirty)[1], 0xB1]);
    isr.extend([0x32, word(dirty)[0], word(dirty)[1], 0xC1]);
    isr.extend([0x3E, HANDLER_BYTE]);
    isr.extend([0x32, word(HANDLER_AT)[0], word(HANDLER_AT)[1]]);
    isr.extend([0xF1, 0xFB, 0xED, 0x4D]);
    assert!(isr.len() <= 64);
    rom[at..at + isr.len()].copy_from_slice(&isr);
    rom[0x39..0x3B].copy_from_slice(&word(at as u16));
    rom
}

/// A blit of `mask` over a seeded LCD, called with interrupts on after a wait of `delay` rounds, once
/// the timer's pending interrupt has been taken.
fn handled_script(mask: u8, delay: u16) -> Vec<Op> {
    let (a, b) = frames();
    vec![
        Op::SetFrame(a),
        Op::SetVar(dirty_at(), 0xFF),
        Op::Blit,
        Op::SetFrame(b),
        Op::SetVar(dirty_at(), mask),
        Op::SetVar(sent_at(), mask ^ 0xA5),
        Op::Interrupts(true),
        Op::Delay(200),
        Op::Interrupts(false),
        Op::ClearLcdWrites,
        Op::Poke(HANDLER_NEXT, HANDLER_BIT),
        Op::Interrupts(true),
        Op::Delay(delay),
        Op::Blit,
        Op::Interrupts(false),
    ]
}

/// The same blit with no interrupt source: its LCD writes and its LCD.
fn quiet(mask: u8) -> (Vec<(u8, u8)>, Vec<bool>) {
    let (a, b) = frames();
    let script = [
        Op::SetFrame(a),
        Op::SetVar(dirty_at(), 0xFF),
        Op::Blit,
        Op::SetFrame(b),
        Op::SetVar(dirty_at(), mask),
        Op::SetVar(sent_at(), mask ^ 0xA5),
        Op::ClearLcdWrites,
        Op::Blit,
    ];
    let got = run_code(REAL, REAL.code, (Speed::Mhz6, true), &script, true);
    (writes(&got), got.lcd_ram)
}

/// The bits the handler's runs from the `first`th on mark, `count` of them.
fn handler_bits(first: usize, count: usize) -> u8 {
    (first..first + count).fold(0, |bits, k| bits | HANDLER_BIT << k)
}

/// What a handled run shows: `Ok` with the handler's runs before the blit and after its last write, or the
/// first way the run differs from the blit with no interrupt, the handler's own writes aside.
fn judge(got: &Outcome, mask: u8) -> Result<(usize, usize), String> {
    let (a, b) = frames();
    let all = writes(got);
    let handler = (CMD, 0x80);
    let start = all
        .iter()
        .position(|&w| w == (CMD, 0x01))
        .ok_or("the blit wrote nothing")?;
    let before = start;
    if all[..start].iter().any(|&w| w != handler) {
        return Err("a write before the blit that is not the handler's".into());
    }
    let marked = mask | handler_bits(0, before);
    let (want, want_lcd) = quiet(marked);
    let end = start + want.len();
    if all.len() < end || all[start..end] != want[..] {
        return Err(format!(
            "the blit's writes differ from the blit with no interrupt (mask {marked:02X})"
        ));
    }
    let span = got.lcd_writes[end - 1]
        .clock
        .wrapping_sub(got.lcd_writes[start].clock);
    if span <= TIMER_PERIOD {
        return Err(format!(
            "the blit takes {span} T-states, not over the timer's period"
        ));
    }
    let after = all.len() - end;
    if all[end..].iter().any(|&w| w != handler) {
        return Err("a write after the blit that is not the handler's".into());
    }
    let ran = before + after > 0;
    let mut frame = b.clone();
    if ran {
        frame[usize::from(HANDLER_AT - REAL.frame)] = HANDLER_BYTE;
    }
    if got.frame != frame {
        return Err("the frame".into());
    }
    let sent = got.vars[usize::from(sent_at())];
    if sent != marked {
        return Err(format!("ui_sent is {sent:02X}, not {marked:02X}"));
    }
    let dirty = got.vars[usize::from(dirty_at())];
    let left = handler_bits(before, after);
    if dirty != left {
        return Err(format!("ui_dirty is {dirty:02X}, not {left:02X}"));
    }
    if got.lcd_ram != want_lcd || got.lcd_ram != mirror(&a, &b, marked) {
        return Err("the LCD".into());
    }
    Ok((before, after))
}

/// What a sweep over the phases of one mask saw.
#[derive(Debug)]
struct Seen {
    /// Phases in which the handler ran only after the blit, an interrupt the blit held.
    held: usize,
    /// Phases in which the handler ran after the blit, with or without a run before it.
    after: usize,
}

/// Runs every phase of `mask` on `code` with the script `script` makes: the first way one differs, or
/// one that did not finish, or `Ok` with what the phases saw.
fn sweep(
    rom: &[u8],
    code: &[u8],
    mask: u8,
    script: fn(u8, u16) -> Vec<Op>,
) -> Result<Seen, String> {
    let mut seen = Seen { held: 0, after: 0 };
    for delay in PHASES {
        let Some(got) = run_bounded(rom, REAL, code, &script(mask, delay), RUN_LIMIT) else {
            return Err(format!("phase {delay}: no end within {RUN_LIMIT} T-states"));
        };
        let (before, after) = judge(&got, mask).map_err(|e| format!("phase {delay}: {e}"))?;
        seen.held += usize::from(before == 0 && after > 0);
        seen.after += usize::from(after > 0);
    }
    Ok(seen)
}

/// The blit's code with its `di` moved from the top to just before the jump to the list build, after
/// the mask is read, cleared, stored in ui_sent and sorted into its three ways: the bytes between
/// move one place down. The jumps among them go to labels outside the moved bytes.
fn di_after_the_mask(code: &[u8]) -> Vec<u8> {
    let di = usize::from(label(REAL, "bl_mask")) - 0x4000;
    assert_eq!(code[di], 0xF3, "the di");
    let list = label(REAL, "ui_blit_list").to_le_bytes();
    let jump = [0xC3, list[0], list[1]];
    let end = (di..di + 60)
        .find(|&at| code[at..at + 3] == jump)
        .expect("the jump to the list build");
    let mut out = code.to_vec();
    out.copy_within(di + 1..end, di);
    out[end - 1] = 0xF3;
    out
}

/// What a sweep over the patched `code` shows: the first way a phase differs, or that one did not end
/// within the limit, or the text of the harness's refusal when the handler's pushes land in the frame.
fn shown<T: std::fmt::Debug>(
    rom: &[u8],
    code: &[u8],
    sweep: impl Fn(&[u8], &[u8]) -> Result<T, String>,
) -> String {
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sweep(rom, code)));
    match run {
        Ok(run) => run.expect_err("no phase showed it"),
        Err(panic) => {
            let text = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            assert!(
                text.contains("RAM outside the two blocks changed"),
                "the run panicked: {text}"
            );
            text
        }
    }
}

/// The byte of `code` at `label` plus `skip`, which must be a `di`.
fn di_at(code: &[u8], name: &str, skip: usize) -> usize {
    let at = usize::from(label(REAL, name)) - 0x4000 + skip;
    assert_eq!(code[at], 0xF3, "the di after {name}");
    at
}

/// Phases, of each mask, in which the timer's interrupt falls due inside the blit with no handler run
/// before it, the blit holding it to its end.
const HELD: usize = 279;

#[test]
fn a_handler_runs_before_or_after_a_blit_never_in_it_and_each_way_of_losing_the_di_shows() {
    let rom = writing_rom();
    for mask in [0x18, 0x0D] {
        let seen = sweep(&rom, REAL.code, mask, handled_script)
            .unwrap_or_else(|e| panic!("mask {mask:02X}: the blit as it is: {e}"));
        println!(
            "mask {mask:02X}: the handler ran after the blit in {} of {} phases, with none before it in {}",
            seen.after,
            PHASES.count(),
            seen.held
        );
        assert_eq!(
            seen.after,
            PHASES.count(),
            "mask {mask:02X}: phases that held the handler to the end"
        );
        assert_eq!(
            seen.held, HELD,
            "mask {mask:02X}: phases with no handler run before the blit"
        );
    }
    let late = di_after_the_mask(REAL.code);
    let (_, quiet_lcd) = quiet(0x18);
    let (a, b) = frames();
    let calm = run_code(
        REAL,
        &late,
        (Speed::Mhz6, true),
        &[
            Op::SetFrame(a.clone()),
            Op::SetVar(dirty_at(), 0xFF),
            Op::Blit,
            Op::SetFrame(b.clone()),
            Op::SetVar(dirty_at(), 0x18),
            Op::SetVar(sent_at(), 0x18 ^ 0xA5),
            Op::ClearLcdWrites,
            Op::Blit,
        ],
        true,
    );
    assert_eq!(
        writes(&calm),
        quiet(0x18).0,
        "the late di with no interrupt writes as the blit does"
    );
    assert_eq!(calm.lcd_ram, quiet_lcd, "and leaves the LCD as it does");
    assert_eq!(calm.frame, b, "and the frame");
    let mut gone = REAL.code.to_vec();
    gone[di_at(REAL.code, "bl_mask", 0)] = 0x00;
    let err = shown(&rom, &gone, |rom, code| {
        sweep(rom, code, 0x18, handled_script)
    });
    println!("the di removed: {err}");
    assert_eq!(
        err, "RAM outside the two blocks changed at 86E8",
        "without the di the handler's pushes land in the blit's run list, which the harness refuses"
    );
    let err = shown(&rom, &late, |rom, code| {
        sweep(rom, code, 0x18, handled_script)
    });
    println!("the di after the mask is read: {err}");
    assert!(
        err.starts_with("phase 276: the blit's writes differ from the blit with no interrupt"),
        "the late di shows as a blit that wrote more than the quiet one, in the phase it falls in: {err}"
    );
}

/// A call of `op` on the noise frame, made with interrupts on after a wait of `delay` rounds, the
/// timer's pending interrupt taken before.
fn clear_script(op: &Op, delay: u16) -> Vec<Op> {
    let (a, _) = frames();
    vec![
        Op::SetFrame(a),
        Op::SetVar(dirty_at(), 0x00),
        Op::Interrupts(true),
        Op::Delay(200),
        Op::Interrupts(false),
        Op::Poke(HANDLER_NEXT, HANDLER_BIT),
        Op::Interrupts(true),
        Op::Delay(delay),
        op.clone(),
        Op::Interrupts(false),
    ]
}

/// What a handled clear shows: `Ok` with whether the handler ran only after the call (for a clear of
/// rows, its one run is the only mark above the call's rows), or the first way the frame or `ui_dirty` is
/// not what the call leaves with the handler's one byte and marks.
fn judge_clear(got: &Outcome, op: &Op) -> Result<bool, String> {
    let (a, _) = frames();
    let rows = match op {
        Op::ClearRows { first, count } => Some((usize::from(*first), usize::from(*count))),
        _ => None,
    };
    let (first, count) = rows.unwrap_or((0, 8));
    let mut want = a;
    want[96 * first..96 * (first + count)].fill(0);
    let at = usize::from(HANDLER_AT - REAL.frame);
    let after = got.frame[at] == HANDLER_BYTE;
    if after {
        want[at] = HANDLER_BYTE;
    }
    if got.frame != want {
        let n = got.frame.iter().zip(&want).filter(|(x, y)| x != y).count();
        return Err(format!("{n} frame bytes differ from the cleared frame"));
    }
    let dirty = got.vars[usize::from(dirty_at())];
    let runs = (dirty >> 5).count_ones() as usize;
    let marked = match rows {
        None => 0xFF,
        Some((first, count)) => rows_mask(first, count) | handler_bits(0, runs),
    };
    if dirty != marked {
        return Err(format!("ui_dirty is {dirty:02X}, not {marked:02X}"));
    }
    if after && rows.is_some() && runs == 0 {
        return Err("the handler set its byte and marked nothing".into());
    }
    Ok(after && (rows.is_none() || runs == 1))
}

/// The bits of the text rows `first` to `first + count - 1`.
fn rows_mask(first: usize, count: usize) -> u8 {
    (first..first + count).fold(0, |m, r| m | 1 << r)
}

/// Every phase of `op`: the first way one differs or one that did not finish, or `Ok` with the number of
/// phases in which the handler ran only after the call.
fn clear_sweep(rom: &[u8], code: &[u8], op: &Op) -> Result<usize, String> {
    let mut held = 0;
    for delay in PHASES {
        let Some(got) = run_bounded(rom, REAL, code, &clear_script(op, delay), RUN_LIMIT) else {
            return Err(format!("phase {delay}: no end within {RUN_LIMIT} T-states"));
        };
        held += usize::from(judge_clear(&got, op).map_err(|e| format!("phase {delay}: {e}"))?);
    }
    Ok(held)
}

/// Phases in which each clear call below held the handler to its end: of the whole frame, every phase the
/// handler ran after it, and of rows, those with no run before it.
const CLEAR_HELD: [usize; 2] = [304, 114];

#[test]
fn a_handler_runs_before_or_after_a_clear_never_in_it_and_each_di_removed_shows() {
    let rom = writing_rom();
    let ops = [Op::Clear, Op::ClearRows { first: 1, count: 4 }];
    for (op, want) in ops.iter().zip(CLEAR_HELD) {
        let held = clear_sweep(&rom, REAL.code, op)
            .unwrap_or_else(|e| panic!("{op:?}: the clear as it is: {e}"));
        println!(
            "{op:?}: the handler ran only after the call in {held} of {} phases",
            PHASES.count()
        );
        assert_eq!(
            held, want,
            "{op:?}: phases that held the handler to the end"
        );
    }
    let shows = [
        "RAM outside the two blocks changed at 933A",
        "phase 30: 6 frame bytes differ from the cleared frame",
    ];
    for ((name, skip, op), shows) in [("uc_go", 3, &ops[0]), ("ur_go", 3, &ops[1])]
        .into_iter()
        .zip(shows)
    {
        let mut gone = REAL.code.to_vec();
        gone[di_at(REAL.code, name, skip)] = 0x00;
        let err = shown(&rom, &gone, |rom, code| clear_sweep(rom, code, op));
        println!("{op:?} with the di after {name} removed: {err}");
        assert_eq!(
            err, shows,
            "{op:?} with the di after {name} removed: the handler's pushes land in the frame"
        );
    }
}
