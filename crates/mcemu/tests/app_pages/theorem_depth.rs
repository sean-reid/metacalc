//! The theorem screen's routines traced one call at a time on the app's own path: the stack each
//! writes, counting the caller's return address, whether interrupts and the speed are as they were at
//! the call, and that the stack comes back balanced. Each call is traced with interrupts masked for
//! its length, so that no handler's pushes are in the figure.

use crate::app::*;
use crate::checkrig::{Run, WAIT};
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_keys::scroll;
use crate::theorem_rig::*;
use mcui::Key;
use std::collections::BTreeMap;

/// What one traced call did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trace {
    /// Bytes written below the stack pointer at the entry, the return address added.
    pub depth: u16,
    pub iff: (u8, u8),
    pub speed: (u8, u8),
    pub action: u8,
}

fn set_interrupts(run: &mut Run, on: u8) {
    let mut regs = run.m().regs();
    regs.iff1 = on;
    regs.iff2 = on;
    run.m().set_regs(&regs);
}

impl Walker {
    /// Runs to the entry of the routine at `label`, runs it to its return and reports it. With `mask`
    /// interrupts are off for the call and on again after it.
    pub fn trace(&mut self, label: &str, mask: bool, speed: u8) -> Trace {
        self.trace_after(label, mask, speed, |_| {})
    }

    /// `trace` with `before` run at the entry, where it may set registers and memory for the call.
    pub fn trace_after(
        &mut self,
        label: &str,
        mask: bool,
        speed: u8,
        before: impl FnOnce(&mut Run),
    ) -> Trace {
        let run = &mut self.list.run;
        let at = run.shell.app.label(label);
        run.run_to_addr(label, at, WAIT);
        before(run);
        trace_here(run, label, mask, speed)
    }
}

/// `trace` for a machine that is at the entry of `label` already. The speed port holds `speed` at the
/// call and is written back to 6 MHz after it.
pub fn trace_here(run: &mut Run, label: &str, mask: bool, speed: u8) -> Trace {
    run.m().out_port(0x20, speed);
    let sp = run.m().regs().sp;
    let ret = {
        let b = run.m().read_ram(sp, 2);
        u16::from_le_bytes([b[0], b[1]])
    };
    if mask {
        set_interrupts(run, 0);
    }
    let kept = run.m().read_ram(sp - 256, 256);
    let fill: Vec<u8> = (0..=255u8).map(|i| i.wrapping_mul(7) | 1).collect();
    run.m().load_ram(sp - 256, &fill);
    let before = (run.m().regs().iff1, run.m().in_port(0x20) & 1);
    let back = match label {
        "list_key" | "theorem_key" | "dist_key" | "proof_key" => {
            run.shell.app.label("scr_key") + crate::shellrig::ENTRY_LEN
        }
        _ => ret,
    };
    if back >= 0x8000 {
        let mut steps = 0u32;
        while run.m().regs().pc != back || run.m().regs().sp != sp + 2 {
            run.m().resume(1);
            steps += 1;
            assert!(steps < 50_000_000, "{label} never returned");
        }
    } else {
        run.run_to_addr(&format!("the return of {label}"), back, WAIT);
    }
    let regs = run.m().regs();
    assert_eq!(regs.sp, sp + 2, "{label}: the stack is balanced");
    let after = run.m().read_ram(sp - 256, 256);
    run.m().load_ram(sp - 256, &kept);
    // The stack is written in words, and the low byte of the deepest may equal the fill's.
    let lowest = after
        .iter()
        .zip(&fill)
        .position(|(a, f)| a != f)
        .map_or(0, |i| 256 - i as u16)
        .next_multiple_of(2);
    let trace = Trace {
        depth: lowest + 2,
        iff: (before.0, regs.iff1),
        speed: (before.1, run.m().in_port(0x20) & 1),
        action: (regs.af >> 8) as u8,
    };
    if mask {
        set_interrupts(run, 1);
    }
    run.m().out_port(0x20, 0);
    trace
}

/// The draw of the key just pressed, traced from its entry, with scr_patch asserted to be `patch` there.
fn trace_draw(walker: &mut Walker, patch: u8, mask: bool, speed: u8) -> Trace {
    walker.trace_after("theorem_draw", mask, speed, |run| {
        let at = run.shell.app.label("scr_patch");
        assert_eq!(
            run.peek(at, 1)[0],
            patch,
            "scr_patch at the entry of the draw"
        );
    })
}

pub const NO_PATCH: u8 = 0;
pub const PATCH_CURSOR: u8 = 1;
pub const PATCH_BODY: u8 = 2;

/// A key pressed on the open screen and its draw traced, which `patch` is asserted to be.
fn draw_after(
    mut walker: Walker,
    scan: u8,
    patch: u8,
    (mask, speed): (bool, u8),
) -> (Walker, Trace) {
    walker.list.run.press(scan);
    let t = trace_draw(&mut walker, patch, mask, speed);
    walker.list.run.release(scan);
    walker.list.run.run(1_000_000);
    (walker, t)
}

/// The three kinds of draw after a key: the cursor only (DOWN from the conclusion's root), the body only
/// (LEFT, as many times as the first scroll takes, on `tall`), and the cursor's refusal falling back to
/// the full draw; each with scr_patch asserted at its entry and the refusal asserted to have run.
fn draw_cases(
    before: &dyn Fn(usize) -> Walker,
    (n, tall): (usize, usize),
    speed: u8,
    mask: bool,
) -> Vec<(&'static str, Trace)> {
    let open = |n: usize| {
        let mut walker = before(n);
        walker.open();
        walker
    };
    let (_, cursor) = draw_after(open(n), DOWN, PATCH_CURSOR, (mask, speed));
    let mut scratch = open(tall);
    let first = scroll(&scratch);
    let mut lefts = 0;
    while scroll(&scratch) == first {
        lefts += 1;
        assert!(lefts <= 40, "LEFT scrolls the view");
        assert!(scratch.press(LEFT, Key::Left));
    }
    let mut walker = open(tall);
    for _ in 1..lefts {
        walker.press(LEFT, Key::Left);
    }
    assert_eq!(scroll(&walker), first, "one LEFT short of the scroll");
    let (_, body) = draw_after(walker, LEFT, PATCH_BODY, (mask, speed));
    let mut walker = open(n);
    walker.list.fail_at(0, "far_fm_cursor", 1, 0x5D);
    let (mut walker, fell) = draw_after(walker, DOWN, PATCH_CURSOR, (mask, speed));
    assert_eq!(
        walker.list.fail_calls(0),
        2,
        "the refused call and the full draw's own ran"
    );
    vec![
        ("draw, cursor only", cursor),
        ("draw, body only", body),
        ("draw, cursor refused and drawn in full", fell),
    ]
}

/// The greatest depth over `calls`, asserting that every call kept interrupts as they were at the call
/// and returned with the speed port as it was set to `speed`.
pub fn kept(what: &str, calls: &[Trace], speed: u8, mask: bool) -> u16 {
    assert!(!calls.is_empty(), "{what}: no call was traced");
    for (n, t) in calls.iter().enumerate() {
        assert_eq!(
            t.iff.0,
            u8::from(!mask),
            "{what}, call {n}: the state at the call"
        );
        assert_eq!(
            t.iff.1, t.iff.0,
            "{what}, call {n}: interrupts at the return"
        );
        assert_eq!(t.speed, (speed, speed), "{what}, call {n}: the speed");
    }
    calls.iter().map(|t| t.depth).max().unwrap()
}

/// The depths of each routine, in bytes, at `speed`.
pub fn figures(speed: u8, mask: bool) -> BTreeMap<String, u16> {
    let built = with_library();
    let lib = lib_of(built);
    let (n, _) = find(&lib, |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    let (plain, _) = find(&lib, |f| f.hyps == 0 && !f.large);
    figures_of(
        &|n| {
            let mut walker = Walker::on_list(built, None, 0);
            walker.goto(n);
            walker
        },
        (n, plain, n),
        speed,
        mask,
    )
}

/// `figures` for a library: `before(n)` gives both on the list with the cursor on assertion `n`, `n`
/// being an assertion with several statements, `plain` one with none but the conclusion and `tall` one
/// with several statements and more than six rows. The keys that move the cursor are traced by path in
/// theorem_paths.rs.
/// Moves the cursor about for up to 60 keys until byte 8 of the frame is 0; whether it got there.
pub fn reach_byte_8_clear(walker: &mut Walker) -> bool {
    let moves = [(UP, Key::Up), (LEFT, Key::Left), (DOWN, Key::Down)];
    for step in 0..60 {
        if walker.frame()[8] == 0 {
            break;
        }
        let (scan, key) = moves[step % 3];
        walker.press(scan, key);
    }
    walker.frame()[8] == 0
}

pub fn figures_of(
    before: &dyn Fn(usize) -> Walker,
    (n, plain, tall): (usize, usize, usize),
    speed: u8,
    mask: bool,
) -> BTreeMap<String, u16> {
    let at = |n: usize| {
        let mut walker = before(n);
        walker.open();
        walker
    };
    let mut found = BTreeMap::new();
    let mut put = |name: &str, calls: &[Trace]| {
        found.insert(name.to_string(), kept(name, calls, speed, mask));
    };
    let mut walker = before(n);
    walker.list.run.m().press_key(ENTER);
    let pushed = walker.trace("list_key", mask, speed);
    assert_eq!(pushed.action, 2, "the list's ENTER pushes");
    let entered = walker.trace("theorem_enter", mask, speed);
    assert_eq!(entered.action, 0, "the enter is built");
    let first = trace_draw(&mut walker, NO_PATCH, mask, speed);
    walker.list.run.m().release_key(ENTER);
    walker.list.run.run(1_000_000);
    put("list_key enter", &[pushed]);
    put("enter on a push", &[entered]);
    put("draw", &[first]);
    for (name, trace) in draw_cases(before, (n, tall), speed, mask) {
        put(name, &[trace]);
    }
    for (name, scan) in [
        ("f3", F3),
        ("f4", F4),
        ("f5", F5),
        ("clear", CLEAR),
        ("letter", LETTER),
    ] {
        let mut walker = at(n);
        for _ in 0..4 {
            walker.press(LEFT, Key::Left);
        }
        walker.press(DOWN, Key::Down);
        let quiet = matches!(name, "f5" | "letter");
        let mut label = format!("key {name}");
        if quiet && reach_byte_8_clear(&mut walker) {
            label.push_str(" while byte 8 is 0");
        }
        walker.list.run.m().press_key(scan);
        let t = walker.trace("theorem_key", mask, speed);
        walker.list.run.m().release_key(scan);
        put(&label, &[t]);
        if quiet {
            let mut walker = at(n);
            assert_eq!(walker.frame()[8], 1, "{name}: an opened screen follows");
            walker.list.run.m().press_key(scan);
            let t = walker.trace("theorem_key", mask, speed);
            walker.list.run.m().release_key(scan);
            put(&format!("key {name}"), &[t]);
        }
    }
    let mut walker = at(n);
    walker.tap(F4);
    walker.list.run.run(300_000);
    walker.list.run.m().press_key(CLEAR);
    let t = walker.trace("theorem_enter", mask, speed);
    walker.list.run.m().release_key(CLEAR);
    put("enter on an uncovering", &[t]);
    let mut walker = at(n);
    for _ in 0..4 {
        walker.press(LEFT, Key::Left);
    }
    let mut guard = 0;
    while walker.frame()[5] == 0 {
        guard += 1;
        assert!(guard < 12, "the keys reach a node inside a statement");
        if !walker.press(DOWN, Key::Down) {
            walker.press(LEFT, Key::Left);
        }
    }
    assert_ne!(walker.frame()[5], 0, "the cursor is inside a statement");
    walker.tap(F4);
    walker.list.run.run(300_000);
    walker.list.run.m().press_key(CLEAR);
    walker.trace("theorem_enter", mask, speed);
    let t = walker.trace("theorem_draw", mask, speed);
    walker.list.run.m().release_key(CLEAR);
    put("draw with the cursor's rectangles", &[t]);
    let mut walker = at(plain);
    walker.list.run.m().press_key(DOWN);
    let t = walker.trace("theorem_key", mask, speed);
    walker.list.run.m().release_key(DOWN);
    put("key at the root of a short statement", &[t]);
    found
}

/// The stack each routine writes, counting the caller's return address, as the header states them; the
/// enter's is 24 on the stub OS and 34 on the reference OS, whose lookup of the status table is deeper.
pub fn depths(enter: u16, draw: u16, partial: [u16; 3]) -> BTreeMap<String, u16> {
    [
        ("draw", draw),
        ("draw with the cursor's rectangles", draw),
        ("draw, cursor only", partial[0]),
        ("draw, body only", partial[1]),
        ("draw, cursor refused and drawn in full", partial[2]),
        ("enter on a push", enter),
        ("enter on an uncovering", enter),
        ("key at the root of a short statement", 14),
        ("key clear", 2),
        ("key f3", 8),
        ("key f4", 8),
        ("key f5", 4),
        ("key f5 while byte 8 is 0", 12),
        ("key letter", 4),
        ("key letter while byte 8 is 0", 12),
    ]
    .map(|(name, depth)| (name.to_string(), depth))
    .into()
}

pub fn depths_on_the_reference_os() -> BTreeMap<String, u16> {
    depths(34, 18, [16, 16, 18])
}

#[test]
fn the_routines_return_with_interrupts_and_speed_as_they_were_and_the_stack_balanced() {
    for speed in [0, 1] {
        figures(speed, false);
        let mut got = figures(speed, true);
        assert_eq!(
            got.remove("list_key enter"),
            Some(8),
            "speed {speed}: the list's push"
        );
        assert_eq!(got, depths(24, 18, [16, 16, 18]), "speed {speed}");
    }
}
