//! A recorded execution for the Try screen driven through the shell: the instructions before a stop that is
//! not the time limit, each with the pages mapped in banks A, B and C, SP and the bytes at the pc.

use crate::shellrig::*;
use crate::try_screen::*;
use mcemu::{Machine, Stop};
use std::fmt::Write;

const CHUNK: u32 = 4_000;
const KEEP: usize = 200_000;

#[derive(Debug, Clone)]
pub struct Step {
    pub pc: u16,
    pub sp: u16,
    pub bank_a: u8,
    pub bank_b: u8,
    pub bank_c: u8,
    pub iff: u8,
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub at_pc: [u8; 4],
    pub at_sp: [u8; 4],
}

fn bytes_at(m: &mut Machine, pc: u16, bank_a: u8) -> [u8; 4] {
    let mut out = [0u8; 4];
    let v = match pc {
        0x0000..=0x3FFF => m.read_flash(0, usize::from(pc), 4),
        0x4000..=0x7FFF => m.read_flash(bank_a, usize::from(pc - 0x4000), 4),
        _ => m.read_ram(pc, 4.min(0x1_0000 - usize::from(pc))),
    };
    out[..v.len()].copy_from_slice(&v);
    out
}

pub fn step_of(m: &mut Machine) -> Step {
    let r = m.regs();
    let (bank_a, bank_b, bank_c) = (m.in_port(6), m.in_port(7), m.in_port(5));
    Step {
        pc: r.pc,
        sp: r.sp,
        bank_a,
        bank_b,
        bank_c,
        iff: r.iff1,
        af: r.af,
        bc: r.bc,
        de: r.de,
        hl: r.hl,
        at_pc: bytes_at(m, r.pc, bank_a),
        at_sp: if r.sp <= 0xFFFC {
            let v = m.read_ram(r.sp, 4);
            [v[0], v[1], v[2], v[3]]
        } else {
            [0; 4]
        },
    }
}

/// Runs the machine on until a stop that is not the limit, or `limit` T-states, then goes back to where it
/// was and runs again to `back` T-states before that stop, recording every instruction from there to the
/// stop. Returns the stop, the T-states to it, and the last `KEEP` steps.
pub fn record(m: &mut Machine, limit: u32, back: u32) -> (Stop, u32, Vec<Step>) {
    let start = m.snapshot();
    let mut spent = 0;
    let _stop = loop {
        let run = m.run_app(CHUNK);
        spent += run.tstates;
        if run.stop != Stop::Limit {
            break run.stop;
        }
        assert!(spent < limit, "no stop in {limit} T-states");
    };
    m.restore(&start);
    let mut left = spent.saturating_sub(back);
    while left > 0 {
        let run = m.run_app(left.min(CHUNK));
        assert_eq!(run.stop, Stop::Limit);
        left = left.saturating_sub(run.tstates.max(1));
    }
    let mut ring = std::collections::VecDeque::new();
    loop {
        ring.push_back(step_of(m));
        if ring.len() > KEEP {
            ring.pop_front();
        }
        let run = m.run_app(1);
        if run.stop != Stop::Limit {
            ring.push_back(step_of(m));
            return (run.stop, spent, ring.into());
        }
    }
}

pub fn render(steps: &[Step]) -> String {
    let mut out = String::new();
    for (i, s) in steps.iter().enumerate() {
        let _ = writeln!(
            out,
            "{i:4} pc {:04X} [{:02X} {:02X} {:02X} {:02X}] sp {:04X} [{:02X} {:02X} {:02X} {:02X}] A{:02X} B{:02X} C{:02X} i{} af {:04X} bc {:04X} de {:04X} hl {:04X}",
            s.pc,
            s.at_pc[0],
            s.at_pc[1],
            s.at_pc[2],
            s.at_pc[3],
            s.sp,
            s.at_sp[0],
            s.at_sp[1],
            s.at_sp[2],
            s.at_sp[3],
            s.bank_a,
            s.bank_b,
            s.bank_c,
            s.iff,
            s.af,
            s.bc,
            s.de,
            s.hl
        );
    }
    out
}

#[test]
#[ignore = "diagnostic: writes the trace to the file named by TRY_TRACE"]
fn trace_try_on_the_first_theorem() {
    let built = proofs_three();
    let n: usize = std::env::var("TRY_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let mut walker = opened(built, false, n);
    let m = &mut walker.list.run.shell.app.m;
    let heap = |m: &mut Machine| {
        let b = m.read_ram(0x8200, 4);
        (
            u16::from_le_bytes([b[0], b[1]]),
            u16::from_le_bytes([b[2], b[3]]),
        )
    };
    let before = heap(m);
    let hook_before = m.read_ram(0xB440, 12);
    m.press_key(F4);
    let back = std::env::var("TRY_BACK")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300_000);
    let (stop, spent, steps) = record(m, 8_000_000, back);
    println!(
        "stop {stop:?} after {spent} T-states, {} steps",
        steps.len()
    );
    println!(
        "heap end and symbol table low: before {before:04X?}, at the stop {:04X?}; the rig's hooks start at B440",
        heap(m)
    );
    let work = m
        .read_var("MCWORK")
        .expect("the session's workspace exists");
    println!(
        "MCWORK data {:04X} to {:04X}; the rig's blit hook at B440 was {hook_before:02X?}, is {:02X?}",
        work.pointer,
        usize::from(work.pointer) + 2 + work.data.len(),
        m.read_ram(0xB440, 12)
    );
    let text = render(&steps);
    if let Ok(path) = std::env::var("TRY_TRACE") {
        std::fs::write(path, text).expect("writes the trace");
    }
}
