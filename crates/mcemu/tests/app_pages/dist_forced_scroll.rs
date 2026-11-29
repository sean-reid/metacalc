//! An interrupt forced after each of the deepest instructions of the Dist screen's partial draw, down and
//! up, as dist_forced.rs does for the enter and the full draw: the depth with the interrupt taken is the
//! masked figure plus what the handler writes, the answer and the frame are unchanged.

use crate::checkrig::WAIT;
use crate::dist_depth::expected;
use crate::dist_forced::{Deepest, Forced, deepest_from, take_from};
use crate::dist_lib::{self, SEVEN};
use crate::dist_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

/// What the handler writes at the partial draw's deepest instructions on both systems: the stub's and the
/// reference OS's interrupt entry, not the keypad scan's 10 bytes at 047D that the enter's and the full draw's
/// forced interrupts reach there.
const SCAN_BYTES: u16 = 4;

fn name(down: bool) -> &'static str {
    if down {
        "draw, a partial scroll down"
    } else {
        "draw, a partial scroll up"
    }
}

/// The Dist screen of SEVEN opened, scrolled to where `down` can be pressed, with the key held and its
/// dist_key traced, so that the next call of dist_draw is the partial draw. The run-up before the F2 is
/// `phase` steps of 41,113 T-states, which moves where the timer's interrupts fall.
fn ready(on_theorem: &dyn Fn(&str) -> Walker, phase: u32, down: bool, speed: u8) -> Walker {
    let mut walker = on_theorem(SEVEN);
    walker.list.run.run(phase * 41_113);
    walker.list.run.press(F2);
    walker.trace("theorem_key", true, speed);
    walker.trace("dist_enter", true, speed);
    walker.trace("dist_draw", true, speed);
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::F2);
    walker.list.log.push(Key::F2);
    if !down {
        assert!(
            press(&mut walker, DOWN, Key::Down),
            "down to have a row to go up from"
        );
    }
    let (scan, _) = key(down);
    walker.list.run.press(scan);
    let moved = walker.trace("dist_key", true, speed);
    assert_eq!(moved.action, 1, "the key moves");
    walker
}

fn key(down: bool) -> (u8, Key) {
    if down {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    }
}

fn finish(walker: &mut Walker, down: bool, what: &str) {
    let (scan, k) = key(down);
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(k);
    walker.list.log.push(k);
    same_frame(what, &walker.list.run.frame(), &walker.list.shown());
    assert_eq!(ui_sent(walker), 0x7E, "{what}: the partial blit");
}

fn forced(on_theorem: &dyn Fn(&str) -> Walker, down: bool, speed: u8) -> (Vec<Forced>, Deepest) {
    let mut walker = ready(on_theorem, 0, down, speed);
    let at = walker.list.run.shell.app.label("dist_draw");
    walker.list.run.run_to_addr("dist_draw", at, WAIT);
    let d = deepest_from(&mut walker.list.run, "dist_draw", speed);
    let want = expected()[name(down)].0;
    assert_eq!(d.entry + 2 - d.low, want, "the trace's depth is the figure");
    assert_eq!(
        d.unreachable, 0,
        "every deepest instruction runs with interrupts on"
    );
    assert!(!d.reachable.is_empty());
    finish(&mut walker, down, "the traced partial draw");
    let mut found = Vec::new();
    for &target in &d.reachable {
        let before = found.len();
        for idle in [false, true] {
            let phases = if idle { 1 } else { 24 };
            for phase in 0..phases {
                let mut walker = ready(on_theorem, phase, down, speed);
                let at = walker.list.run.shell.app.label("dist_draw");
                walker.list.run.run_to_addr("dist_draw", at, WAIT);
                let got = take_from(
                    &mut walker.list.run,
                    "dist_draw",
                    speed,
                    &d,
                    target,
                    idle,
                    false,
                );
                if let Some(mut f) = got {
                    f.phase = phase;
                    finish(&mut walker, down, "after the forced interrupt");
                    found.push(f);
                    break;
                }
                finish(&mut walker, down, "no interrupt was pending");
            }
            if found.len() > before {
                break;
            }
        }
    }
    (found, d)
}

fn check(os: &str, speed: u8, down: bool, (found, d): (Vec<Forced>, Deepest), real: bool) {
    let masked = expected()[name(down)].0;
    println!(
        "{os}, speed {speed}, {}: {} of {} deepest instructions taken, masked {masked}",
        name(down),
        found.len(),
        d.reachable.len()
    );
    assert_eq!(
        d.reachable.len(),
        7,
        "the deepest instructions are the enter's seven of lr_cmp24, the record's read"
    );
    assert_eq!(found.len(), d.reachable.len(), "an interrupt after each");
    for f in &found {
        println!(
            "   after {:06X} with sp {:04X}: depth {}, handler {} bytes lowest at {:04X}, run-up {}, clock run on {}",
            f.at.0, f.at.1, f.depth, f.handler, f.handler_at, f.phase, f.waited
        );
        assert_eq!(f.answer, 0, "the status");
        assert_eq!(f.handler, SCAN_BYTES, "the handler's bytes");
        assert_eq!(
            f.handler_at,
            if real { 0x0237 } else { 0x0163 },
            "where it is lowest"
        );
        assert_eq!(f.depth, masked + SCAN_BYTES, "speed {speed}");
        assert_eq!(f.speed, speed, "the speed as it was");
    }
}

fn on_theorem_stub(label: &str) -> Walker {
    let built = dist_lib::built();
    let n = index_of(&lib_of(built), label);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker
}

#[test]
fn on_the_stub_an_interrupt_after_a_deepest_instruction_of_the_partial_draw_adds_the_handlers_bytes()
 {
    for speed in [0u8, 1] {
        for down in [true, false] {
            let got = forced(&on_theorem_stub, down, speed);
            check("stub", speed, down, got, false);
        }
    }
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_an_interrupt_after_a_deepest_instruction_of_the_partial_draw_adds_4_bytes() {
    let built = dist_lib::built();
    let lib = lib_of(built);
    let on_theorem = |label: &str| {
        let mut list = crate::list_rig::Lister::on_rom_of(built, 0);
        list.open_on_rom();
        let mut walker = Walker::new(list, 0, built);
        walker.gap = 600_000;
        walker.mirrored = false;
        walker.goto(index_of(&lib, label));
        walker.hold_preview();
        walker.open();
        walker
    };
    for speed in [0u8, 1] {
        for down in [true, false] {
            let got = forced(&on_theorem, down, speed);
            check("ROM", speed, down, got, true);
        }
    }
}
