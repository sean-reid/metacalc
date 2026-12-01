//! The proof screen's enter, key, draw and idle routine traced one call at a time: the stack each writes below
//! its return address (the return address counted), interrupts and the speed at every exit, and the stack
//! balanced. The idle routine is traced in every phase of an open.

use crate::checkrig::WAIT;
use crate::proof_rig::*;
use crate::proof_states::with_subgoals;
use crate::shellrig::*;
use crate::theorem_depth::{Trace, trace_here};
use std::collections::BTreeMap;

/// What each phase's idle call wrote, keyed by the phase it ran in.
pub type Idle = BTreeMap<u8, Vec<Trace>>;

/// Runs the open of `n` to its end one idle call at a time, each traced.
pub fn trace_open(p: &mut Prover, mask: bool, speed: u8) -> Idle {
    let mut found: Idle = BTreeMap::new();
    for _ in 0..200 {
        let run = &mut p.w.list.run;
        run.shell.at_rest();
        run.shell.app.poke(GATE_COUNT, &[1]);
        let at = run.shell.app.label("proof_idle");
        run.run_to_addr("proof_idle", at, WAIT);
        let phase = run.byte("PVW_PHASE");
        let t = trace_here(run, "proof_idle", mask, speed);
        found.entry(phase).or_default().push(t);
        if t.action != 0 || phase == 0 {
            return found;
        }
        run.run(1_000);
        if run.byte("PVW_PHASE") == 0 && t.action == 1 {
            return found;
        }
    }
    panic!("the open never settled");
}

/// The theorem screen's F3 up to the pending frame: the key, the enter and the draw, each traced.
pub fn trace_why(p: &mut Prover, mask: bool, speed: u8) -> [Trace; 3] {
    p.w.list.run.m().press_key(F3);
    let key = p.w.trace("theorem_key", mask, speed);
    let enter = p.w.trace("proof_enter", mask, speed);
    let draw = p.w.trace("proof_draw", mask, speed);
    [key, enter, draw]
}

pub fn held(built: &'static crate::built::Built, n: usize) -> Prover {
    let mut p = Prover::theorem(built, n);
    p.w.list.run.shell.app.poke(GATE_COUNT, &[0]);
    p.why();
    p
}

/// Makes fm's open mark neither of the two the app knows, so that fm_drop answers FM_ERR_NOT_OPEN.
pub fn close_fm(p: &mut Prover) {
    let app = &mut p.w.list.run.shell.app;
    let at = usize::from(app.label("kv_ready") - 0xC000);
    app.m.ram_page(crate::support::SPARE_PAGE)[at..at + 2].fill(0);
}

/// The key `scan` traced in the proof screen's key routine.
pub fn trace_key(p: &mut Prover, scan: u8, mask: bool) -> Trace {
    p.w.list.run.run(1_000_000);
    p.w.list.run.m().press_key(scan);
    p.w.trace("proof_key", mask, 0)
}

/// The longest run of T-states with interrupts off in the idle call about to run, which starts with them
/// on: the machine is stepped an instruction at a time to the call's return.
pub fn stretch(p: &mut Prover) -> (u8, u32, u32) {
    let run = &mut p.w.list.run;
    run.shell.at_rest();
    run.shell.app.poke(GATE_COUNT, &[1]);
    let at = run.shell.app.label("proof_idle");
    run.run_to_addr("proof_idle", at, WAIT);
    let phase = run.byte("PVW_PHASE");
    let m = run.m();
    let sp = m.regs().sp;
    let b = m.read_ram(sp, 2);
    let back = u16::from_le_bytes([b[0], b[1]]);
    let (mut now, mut best, mut last, mut off) = (0u32, 0u32, m.clock(), false);
    let start = last;
    for _ in 0..50_000_000 {
        m.resume(1);
        let clock = m.clock();
        let spent = clock.wrapping_sub(last);
        last = clock;
        let regs = m.regs();
        if regs.pc == 0x0038 {
            best = best.max(now);
            now = 0;
            off = true;
            continue;
        }
        if off {
            now += spent;
        } else {
            best = best.max(now);
            now = 0;
        }
        off = regs.iff1 == 0;
        if regs.pc == back && regs.sp == sp + 2 {
            return (phase, best.max(now), clock.wrapping_sub(start));
        }
    }
    panic!("the idle call never returned");
}

/// What the idle calls of an open cost with interrupts off, by phase, the greatest of the open's calls.
pub fn stretches(p: &mut Prover) -> BTreeMap<u8, (u32, u32)> {
    let mut found: BTreeMap<u8, (u32, u32)> = BTreeMap::new();
    for _ in 0..200 {
        let (phase, off, whole) = stretch(p);
        let e = found.entry(phase).or_default();
        *e = (e.0.max(off), e.1.max(whole));
        if phase == 9 {
            return found;
        }
        p.w.list.run.run(1_000);
    }
    panic!("the open never settled");
}

/// The depth of each routine in bytes, the return address counted, on the stub OS with interrupts masked
/// for the call: the figures the headers of screen_proof*.inc state.
pub const IDLE_DEPTHS: [(u8, u16); 9] = [
    (1, 8),
    (2, 8),
    (3, 16),
    (4, 12),
    (5, 12),
    (6, 8),
    (7, 12),
    (8, 8),
    (9, 8),
];
const KEYS: [(&str, u8); 10] = [
    ("up", UP),
    ("down", DOWN),
    ("enter", ENTER),
    ("right", RIGHT),
    ("left", LEFT),
    ("f1", F1),
    ("f2", F2),
    ("f3", F3),
    ("clear", CLEAR),
    ("f4", F4),
];

fn depths_of(idle: &Idle) -> Vec<(u8, u16)> {
    idle.iter()
        .map(|(k, v)| (*k, v.iter().map(|t| t.depth).max().unwrap()))
        .collect()
}

fn kept_all(what: &str, idle: &Idle, speed: u8, mask: bool) {
    for (phase, calls) in idle {
        crate::theorem_depth::kept(&format!("{what}, phase {phase}"), calls, speed, mask);
    }
}

#[test]
fn the_enter_the_draw_and_every_phase_of_the_idle_routine_keep_interrupts_and_the_speed_and_use_the_stack_the_headers_state()
 {
    let (built, n) = with_subgoals();
    for speed in [0, 1] {
        for mask in [false, true] {
            let mut p = Prover::theorem(built, n);
            let [key, enter, draw] = trace_why(&mut p, mask, speed);
            let got = crate::theorem_depth::kept("why", &[key, enter, draw], speed, mask);
            assert_eq!(got, 8, "speed {speed}");
            assert_eq!(
                (key.depth, key.action),
                (8, 2),
                "F3 on the theorem screen pushes"
            );
            assert_eq!((enter.depth, enter.action), (2, 0), "the enter");
            assert_eq!((draw.depth, draw.action), (4, 0), "the quiet draw");
            let mut p = held(built, n);
            close_fm(&mut p);
            let closed = trace_open(&mut p, mask, speed);
            kept_all("fm closed", &closed, speed, mask);
            if mask {
                assert_eq!(
                    depths_of(&closed),
                    IDLE_DEPTHS
                        .iter()
                        .copied()
                        .filter(|d| d.0 != 4)
                        .collect::<Vec<_>>()
                );
            }
            let mut p = held(built, 33);
            let cut = trace_open(&mut p, mask, speed);
            kept_all("a walk", &cut, speed, mask);
            assert!(
                cut.contains_key(&4),
                "the walk of theorem 33 is cut by its budget"
            );
            if mask {
                assert_eq!(
                    depths_of(&cut),
                    IDLE_DEPTHS
                        .iter()
                        .copied()
                        .filter(|d| d.0 != 2)
                        .collect::<Vec<_>>()
                );
            }
        }
    }
}

#[test]
fn a_notice_uses_the_stack_the_headers_state() {
    let (built, _) = with_subgoals();
    let bytes = built.library.clone().unwrap();
    let lib = crate::theorem_rig::lib_of(built);
    let axiom = (0..crate::pw_rom::Ring::of(&bytes).labels.len())
        .find(|n| format!("{:?}", lib.goals(*n).err()).contains("an axiom has no proof"))
        .expect("the fixture has an axiom");
    let mut p = held(built, axiom);
    let idle = trace_open(&mut p, true, 0);
    assert_eq!(
        depths_of(&idle),
        [(1, 8), (3, 14)],
        "the notice replaces the screen"
    );
    assert_eq!(idle[&3][0].action, 1, "a redraw");
    let draw = p.w.trace("notice_draw", true, 0);
    assert_eq!(draw.depth, NOTICE_DRAW_DEPTH, "notice_draw's stack");
}

/// The stack of notice_draw in bytes from the return address down on the stub OS.
const NOTICE_DRAW_DEPTH: u16 = 22;

#[test]
fn every_key_keeps_interrupts_and_the_speed_and_uses_the_stack_the_headers_state() {
    let (built, n) = with_subgoals();
    for (name, scan) in KEYS {
        for mask in [false, true] {
            let mut p = held(built, n);
            let pending = trace_key(&mut p, scan, mask);
            let mut p = Prover::at(built, n);
            let rest = trace_key(&mut p, scan, mask);
            let (pd, rd) = match scan {
                CLEAR => (2, 2),
                F3 => (4, 8),
                _ => (4, 4),
            };
            crate::theorem_depth::kept(name, &[pending, rest], 0, mask);
            assert_eq!((pending.depth, rest.depth), (pd, rd), "key {name}");
            let (pa, ra) = match scan {
                CLEAR => (3, 3),
                F3 => (0, 2),
                UP | DOWN => (0, 1),
                _ => (0, 0),
            };
            assert_eq!(
                (pending.action, rest.action),
                (pa, ra),
                "key {name}: the action"
            );
        }
    }
}

#[test]
fn the_draw_of_a_settled_view_uses_the_stack_the_header_states() {
    let (built, n) = with_subgoals();
    for mask in [false, true] {
        let mut p = Prover::at(built, n);
        p.w.list.run.run(1_000_000);
        p.w.list.run.m().press_key(DOWN);
        let patch = p.w.list.run.shell.app.label("scr_patch");
        let t =
            p.w.trace_after("proof_draw", mask, 0, |run| run.shell.app.poke(patch, &[0]));
        crate::theorem_depth::kept("draw", &[t], 0, mask);
        assert_eq!(t.depth, 28);
    }
}

#[test]
fn the_longest_stretch_with_interrupts_off_in_a_walk_slice_and_a_build_slice() {
    let (built, n) = with_subgoals();
    let mut p = held(built, n);
    let all = stretches(&mut p);
    let mut p = held(built, 33);
    let cut = stretches(&mut p);
    println!("stub OS, interrupts off: whole open {all:?}, with a cut walk {cut:?}");
    let (walk, build) = (cut[&4].0, all[&7].0.max(cut[&7].0));
    crate::list_rig::within("a walk slice", walk, 14_636);
    crate::list_rig::within("a build slice", build, 37_242);
    crate::list_rig::within("the first walk call", cut[&3].0, 41_784);
}

/// The keys that bring the fan (a goal over 31 subgoals, opened on subgoal 0) to the position a case starts from,
/// and the case's own key: the case, the keys before it, its scan, the stack its partial draw uses in bytes from
/// the return address down on the stub OS, and the scroll change the key notes (0 none, 1 down, 2 up).
pub const PARTIAL_CASES: [(&str, &[u8], u8, u16, u8); 7] = [
    ("sub>sub", &[], DOWN, 10, 0),
    ("sub>goal, marker set", &[], UP, 10, 0),
    ("goal>sub, marker cleared", &[UP], DOWN, 12, 0),
    ("sub>sub scroll +1", &[DOWN, DOWN, DOWN], DOWN, 16, 1),
    (
        "sub>goal, no marker",
        &[DOWN, DOWN, DOWN, DOWN, UP, UP, UP, UP],
        UP,
        10,
        0,
    ),
    (
        "goal>goal scroll -1",
        &[DOWN, DOWN, DOWN, DOWN, UP, UP, UP, UP, UP],
        UP,
        16,
        2,
    ),
    (
        "sub>sub scroll -1",
        &[
            DOWN, DOWN, DOWN, DOWN, DOWN, DOWN, DOWN, DOWN, DOWN, UP, UP, UP, UP, UP,
        ],
        UP,
        16,
        2,
    ),
];

/// The fan at the position `before` leads to, `scan` pressed, its key and then the partial draw it asks for traced,
/// and the scroll change the key noted.
pub fn trace_partial(before: &[u8], scan: u8, mask: bool, speed: u8) -> (Trace, Trace, u8) {
    let (built, n) = crate::proof_refusals::fan31();
    let mut p = Prover::at(built, n);
    for &k in before {
        p.press(
            k,
            if k == UP {
                mcui::Key::Up
            } else {
                mcui::Key::Down
            },
        );
    }
    p.w.list.run.run(1_000_000);
    p.w.list.run.m().press_key(scan);
    let key = p.w.trace("proof_key", mask, 0);
    assert_eq!(key.action, 1, "the key redraws");
    assert_eq!(
        p.w.list.run.byte("scr_patch"),
        1,
        "the key asks for a partial draw"
    );
    let at = p.w.list.run.shell.app.label("PVW_NOTES") + 1;
    let note = p.w.list.run.shell.app.peek(at, 1)[0];
    let draw = p.w.trace("proof_draw", mask, speed);
    (key, draw, note)
}

#[test]
fn every_partial_draw_keeps_interrupts_and_the_speed_and_uses_the_stack_the_header_states() {
    for (case, before, scan, depth, scroll) in PARTIAL_CASES {
        for speed in [0, 1] {
            for mask in [false, true] {
                let (key, draw, note) = trace_partial(before, scan, mask, speed);
                crate::theorem_depth::kept(case, &[draw], speed, mask);
                crate::theorem_depth::kept(case, &[key], 0, mask);
                assert_eq!(draw.depth, depth, "{case}: the stack of the draw");
                assert_eq!(note, scroll, "{case}: the scroll the key noted");
                assert_eq!(key.depth, 4, "{case}: the stack of the key");
            }
        }
    }
}

/// The stack of the idle call that shows the busy mark and of that draw, in bytes from the return address down on the
/// stub OS.
const BUSY_DEPTHS: (u16, u16) = (4, 26);

#[test]
fn the_busy_marks_draw_keeps_interrupts_and_the_speed_and_uses_the_stack_the_header_states() {
    let (built, n) = crate::proof_refusals::fan31();
    for speed in [0, 1] {
        for mask in [false, true] {
            let mut p = held(built, n);
            p.gate_loud();
            crate::proof_busy::slow_up(&mut p);
            let cost = p.w.list.run.shell.app.label("PVW_COST");
            let line = p.w.list.run.shell.app.label("PVW_BUSY_LINE");
            p.w.list.run.shell.at_rest();
            p.w.list.run.shell.app.poke(GATE_COUNT, &[1]);
            p.w.list.run.shell.app.poke(cost, &line.to_le_bytes());
            let idle = p.w.trace("proof_idle", mask, speed);
            assert_eq!(idle.action, 1, "the call that shows the mark redraws");
            assert_eq!(p.w.list.run.byte("PVW_FLAGS") & 2, 2, "the mark is up");
            let t = p.w.trace("proof_draw", mask, speed);
            assert_eq!(p.w.list.run.byte("scr_patch"), 2, "the mark's draw");
            crate::theorem_depth::kept("the mark", &[idle, t], speed, mask);
            assert_eq!(
                (idle.depth, t.depth),
                BUSY_DEPTHS,
                "the stacks of the mark's idle call and draw"
            );
        }
    }
}

/// The stack of the idle call that draws the pending frame and of that draw, in bytes from the return address down
/// on the stub OS.
const SLOW_DEPTHS: (u16, u16) = (4, 28);

#[test]
fn the_slow_calls_idle_and_draw_keep_interrupts_and_the_speed_and_use_the_stack_the_header_states()
{
    let (built, n) = crate::proof_refusals::fan31();
    for speed in [0, 1] {
        for mask in [false, true] {
            let mut p = held(built, n);
            p.gate_loud();
            let app = &p.w.list.run.shell.app;
            let (cost, line, fm) = (
                app.label("PVW_COST"),
                app.label("PVW_SLOW_LINE"),
                app.label("PVW_C_FM"),
            );
            p.w.list.run.shell.at_rest();
            p.w.list.run.shell.app.poke(GATE_COUNT, &[1]);
            let over = line - fm + 1;
            p.w.list.run.shell.app.poke(cost, &over.to_le_bytes());
            let idle = p.w.trace("proof_idle", mask, speed);
            assert_eq!(idle.action, 1, "the slow call redraws");
            assert_eq!(p.w.list.run.byte("scr_patch"), 0, "a whole draw");
            assert_eq!(p.w.list.run.byte("PVW_FLAGS") & 4, 4);
            let draw = p.w.trace("proof_draw", mask, speed);
            crate::theorem_depth::kept("the slow call", &[idle, draw], speed, mask);
            assert_eq!((idle.depth, draw.depth), SLOW_DEPTHS, "the stacks");
        }
    }
}
