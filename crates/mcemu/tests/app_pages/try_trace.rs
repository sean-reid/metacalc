//! A recorded execution for the Try screen driven through the shell: the instructions before a stop that is
//! not the time limit, each with the pages mapped in banks A, B and C, SP and the bytes at the pc.

use crate::list_rig::proofs_three;
use crate::shellrig::*;
use crate::try_screen::*;
use mcemu::{Machine, Stop};
use mcui::Key;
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

/// The rig's hook code, the counters (BLITS to the first enter hook) left out, as they count.
fn hooks(m: &mut Machine) -> Vec<u8> {
    let mut all = m.read_ram(HOOKS.0, usize::from(HOOKS.1 - HOOKS.0));
    let (from, to) = (
        usize::from(BLITS - HOOKS.0),
        usize::from(ENTER_HOOK - HOOKS.0),
    );
    all.drain(from..to);
    all
}

/// Try on the first theorem with the rig's hooks open to the heap: the stop, the T-states to it, and the
/// pointer and end of MCWORK, which reach the hooks.
#[test]
#[ignore = "diagnostic: TRY_TRACE names the file the trace of the stop is written to"]
fn without_the_reservation_the_session_workspace_overwrites_the_rigs_hooks() {
    let mut walker = opened_bare(proofs_three(), false, 6);
    let m = &mut walker.list.run.shell.app.m;
    let before = hooks(m);
    m.press_key(F4);
    let (stop, spent, steps) = record(m, 8_000_000, 300_000);
    let work = m.read_var("MCWORK").expect("the workspace exists");
    let end = usize::from(work.pointer) + 2 + work.data.len();
    println!(
        "stop {stop:?} after {spent} T-states; MCWORK data {:04X} to {end:04X}",
        work.pointer
    );
    assert_eq!(stop, Stop::UnsupportedBcall(0xA503));
    assert!(usize::from(work.pointer) < usize::from(HOOKS.0) && end > usize::from(HOOKS.1));
    assert_ne!(hooks(m), before);
    assert_eq!(&hooks(m)[..12], &[0xA5; 12]);
    if let Ok(path) = std::env::var("TRY_TRACE") {
        std::fs::write(path, render(&steps)).expect("writes the trace");
    }
}

#[test]
fn with_the_reservation_the_hooks_survive_the_session_workspace() {
    let mut walker = opened(proofs_three(), false, 6);
    let before = hooks(&mut walker.list.run.shell.app.m);
    assert!(walker.key(F4, Key::F4), "a frame is drawn");
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    let m = &mut walker.list.run.shell.app.m;
    let work = m.read_var("MCWORK").expect("the workspace exists");
    assert!(work.pointer >= HOOKS.1, "MCWORK lies above the hooks");
    assert_eq!(hooks(m), before);
}

#[test]
#[ignore = "diagnostic"]
fn show_statement() {
    let n: usize = std::env::var("TRY_N").unwrap().parse().unwrap();
    let lib = crate::theorem_rig::lib_of(proofs_three());
    let st = lib.statement(n);
    println!("{n}: hyps {} {:?}", st.hyps.len(), st.all());
    println!("{:?}", crate::theorem_rig::facts(&lib, n));
}

#[test]
#[ignore = "diagnostic"]
fn show_model() {
    let n: usize = std::env::var("TRY_N").unwrap().parse().unwrap();
    let mut walker = opened(proofs_three(), false, n);
    walker.list.ui.press(Key::F4);
    println!("{:?}", walker.list.ui.state());
}
