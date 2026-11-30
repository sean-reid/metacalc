//! An interrupt forced after each of the deepest instructions of the Dist screen's partial draw, down and
//! up, as dist_forced.rs does for the enter and the full draw: the depth with the interrupt taken is the
//! masked figure plus what the handler writes, the answer and the frame are unchanged.

use crate::app::Built;
use crate::checkrig::WAIT;
use crate::dist_forced::{Deepest, Forced, deepest_from, take_from};
use crate::dist_lib::{self, ALL, SEVEN};
use crate::dist_more::{LONG_FIRST_128, LONG_SECOND_128};
use crate::dist_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

/// The Dist screen of `label` opened, scrolled down `before` rows, so that `down` can be pressed, with the key held and its
/// dist_key traced, so that the next call of dist_draw is the partial draw. The run-up before the F2 is
/// `phase` steps of 41,113 T-states, which moves where the timer's interrupts fall.
fn ready(
    on_theorem: &dyn Fn(&str) -> Walker,
    (label, before): (&str, usize),
    phase: u32,
    down: bool,
    speed: u8,
) -> Walker {
    let mut walker = on_theorem(label);
    walker.list.run.run(phase * 41_113);
    walker.list.run.press(F2);
    walker.trace("theorem_key", true, speed);
    walker.trace("dist_enter", true, speed);
    walker.trace("dist_draw", true, speed);
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::F2);
    walker.list.log.push(Key::F2);
    for step in 1..=before {
        assert!(
            press(&mut walker, DOWN, Key::Down),
            "down {step} to the first row of the key"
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

/// The partial draw of the key `down` from first row `from.1` of the assertion `from.0`, with the interrupt taken
/// after each of its deepest instructions, which are `want` bytes down masked.
pub fn forced(
    on_theorem: &dyn Fn(&str) -> Walker,
    from: (&str, usize),
    down: bool,
    speed: u8,
    want: u16,
    timer2_off: bool,
) -> (Vec<Forced>, Deepest) {
    let mut walker = ready(on_theorem, from, 0, down, speed);
    let at = walker.list.run.shell.app.label("dist_draw");
    walker.list.run.run_to_addr("dist_draw", at, WAIT);
    let d = deepest_from(&mut walker.list.run, "dist_draw", speed);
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
                let mut walker = ready(on_theorem, from, phase, down, speed);
                let at = walker.list.run.shell.app.label("dist_draw");
                walker.list.run.run_to_addr("dist_draw", at, WAIT);
                let got = take_from(
                    &mut walker.list.run,
                    "dist_draw",
                    speed,
                    &d,
                    target,
                    idle,
                    (false, timer2_off),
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

/// What the forced interrupts of one run showed: the handler's bytes, the pc it is lowest at, the interrupt
/// status and the mask, each combination once.
type Seen = std::collections::BTreeSet<(u16, u16, u8, u8)>;

/// The build of a fixture library.
type Open = fn() -> &'static Built;

/// A partial draw whose deepest instructions are taken: the assertion, the first row before the key, the
/// way, and the masked depth.
struct Scenario {
    what: &'static str,
    built: Open,
    label: &'static str,
    before: usize,
    down: bool,
    masked: u16,
    /// Whether the held arrow leaves the mask at 0Fh on the reference OS, not 0Bh: an UP that follows a run of
    /// DOWNs does not, and I did not trace why.
    second_timer: bool,
}

/// The partial draws forced: SEVEN down and up, a long second and first token (24 deep), and the four
/// scrolls of dvall that enter row 23 and row 24 from the walk past the table.
fn scenarios() -> Vec<Scenario> {
    let s = |what, built, label, before, down, masked, second_timer| Scenario {
        what,
        built,
        label,
        before,
        down,
        masked,
        second_timer,
    };
    let (dist, more): (Open, Open) = (dist_lib::built, crate::dist_more::built);
    vec![
        s("down", dist, SEVEN, 0, true, 22, true),
        s("up", dist, SEVEN, 1, false, 22, true),
        s(
            "a long first token, down",
            more,
            LONG_FIRST_128,
            0,
            true,
            24,
            true,
        ),
        s(
            "a long second token, up",
            more,
            LONG_SECOND_128,
            7,
            false,
            24,
            false,
        ),
        s("down into row 23", dist, ALL, 17, true, 22, true),
        s("down into row 24", dist, ALL, 18, true, 22, true),
        s("up into row 23", dist, ALL, 24, false, 22, false),
        s("up into row 24", dist, ALL, 25, false, 22, false),
    ]
}

fn check((os, sc): (&str, &Scenario), speed: u8, (found, d): (Vec<Forced>, Deepest)) -> Seen {
    println!(
        "{os}, speed {speed}, {}: {} of {} deepest instructions taken, masked {}",
        sc.what,
        found.len(),
        d.reachable.len(),
        sc.masked
    );
    assert_eq!(
        d.reachable.len(),
        7,
        "{}: the deepest instructions are the enter's seven of lr_cmp24, the record's read",
        sc.what
    );
    assert_eq!(found.len(), d.reachable.len(), "an interrupt after each");
    let mut seen = Seen::new();
    for f in &found {
        println!(
            "   after {:06X} with sp {:04X}: depth {}, handler {} bytes lowest at {:04X}, status {:02X}, mask {:02X}, run-up {}, clock run on {}",
            f.at.0, f.at.1, f.depth, f.handler, f.handler_at, f.status, f.mask, f.phase, f.waited
        );
        assert_eq!(f.answer, 0, "the status");
        assert_eq!(f.depth, sc.masked + f.handler, "speed {speed}");
        assert_eq!(f.speed, speed, "the speed as it was");
        seen.insert((f.handler, f.handler_at, f.status, f.mask));
    }
    seen
}

fn on_theorem_stub(built: &'static Built) -> impl Fn(&str) -> Walker {
    move |label: &str| {
        let n = index_of(&lib_of(built), label);
        let mut walker = Walker::at(built, None, 0, n);
        walker.mirrored = false;
        walker
    }
}

fn on_theorem_rom(built: &'static Built) -> impl Fn(&str) -> Walker {
    let lib = lib_of(built);
    move |label: &str| {
        let mut list = crate::list_rig::Lister::on_rom_of(built, 0);
        list.open_on_rom();
        let mut walker = Walker::new(list, 0, built);
        walker.gap = 600_000;
        walker.mirrored = false;
        walker.goto(index_of(&lib, label));
        walker.hold_preview();
        walker.open();
        walker
    }
}

#[test]
fn on_the_stub_an_interrupt_after_a_deepest_instruction_of_the_partial_draw_adds_the_handlers_bytes()
 {
    for sc in scenarios() {
        let on_theorem = on_theorem_stub((sc.built)());
        for speed in [0u8, 1] {
            let from = (sc.label, sc.before);
            let got = forced(&on_theorem, from, sc.down, speed, sc.masked, false);
            let seen = check(("stub", &sc), speed, got);
            assert_eq!(
                seen.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(),
                [(4, 0x0163)],
                "{}: the stub's handler writes 4, lowest at 0163",
                sc.what
            );
        }
    }
}

/// The shell holds an arrow key at a scroll and the interrupt mask is 0Fh, not the 0Bh an F2 leaves: the OS's
/// second timer is enabled and pending with the first (status 0Eh). The OS's handler tests the second first
/// (pc 00C5 to 01EE), writes 4 bytes lowest at 0237 and does not reach the keypad scan. With that timer
/// left out of the mask only the first timer's handler runs, which with the arrow held goes through the scan
/// to the key's own processing: 16 bytes lowest at 2B62, where the enter's and the full draw's, run with F2
/// held, stop at the scan's 10 at 047D.
#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_an_interrupt_after_a_deepest_instruction_of_the_partial_draw_adds_4_10_or_16_bytes()
 {
    for sc in scenarios() {
        let on_theorem = on_theorem_rom((sc.built)());
        for speed in [0u8, 1] {
            let from = (sc.label, sc.before);
            for off in [false, true] {
                let os = if off {
                    "ROM, second timer masked"
                } else {
                    "ROM"
                };
                let got = forced(&on_theorem, from, sc.down, speed, sc.masked, off);
                let want = match (sc.second_timer, off) {
                    (true, false) => (4, 0x0237, 0x0E, 0x0F),
                    (true, true) => (16, 0x2B62, 0x0A, 0x0F),
                    (false, _) => (10, 0x047D, 0x0A, 0x0B),
                };
                let seen = check((os, &sc), speed, got);
                assert_eq!(
                    seen,
                    Seen::from([want]),
                    "{os}, {}: the handler's bytes, its lowest pc, the interrupt status and mask",
                    sc.what
                );
            }
        }
    }
}
