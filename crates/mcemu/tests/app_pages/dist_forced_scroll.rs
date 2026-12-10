//! An interrupt forced after each of the deepest instructions of the Dist screen's partial draw, down and
//! up, as dist_forced.rs does for the enter and the full draw: the depth with the interrupt taken is the
//! masked figure plus what the handler writes, the answer and the frame are unchanged. The scrolls past the
//! row table, the scrolls up into rows 22 to 25 of a library of 276 rows, and the full draw of an arrow
//! pressed straight after a power down's refresh are forced the same way.

use crate::app::Built;
use crate::checkrig::WAIT;
use crate::dist_forced::{Deepest, Forced, deepest_from, take_from};
use crate::dist_lib::{self, ALL, SEVEN};
use crate::dist_more::{LONG_FIRST_128, LONG_SECOND_128};
use crate::dist_past::{TABLE, full_walk, walk};
use crate::dist_rig::*;
use crate::dist_rows::ROWS;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

/// The Dist screen of the scenario opened, scrolled down `before` rows, so that its key can be pressed, with the
/// key held and its dist_key traced, so that the next call of dist_draw is the draw the scenario names. The
/// run-up before the F2 is `phase` steps of 41,113 T-states, which moves where the timer's interrupts fall.
/// After a power down the sentinel is gone, so the press is refreshed first: dist_enter runs before dist_key.
fn ready(on_theorem: &dyn Fn(&str) -> Walker, sc: &Scenario, phase: u32, speed: u8) -> Walker {
    let mut walker = on_theorem(sc.label);
    walker.list.run.run(phase * 41_113);
    walker.list.run.press(F2);
    walker.trace("theorem_key", true, speed);
    walker.trace("dist_enter", true, speed);
    walker.trace("dist_draw", true, speed);
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::F2);
    walker.list.log.push(Key::F2);
    for step in 1..=sc.before {
        assert!(
            press(&mut walker, DOWN, Key::Down),
            "down {step} to the first row of the key"
        );
    }
    let (scan, _) = key(sc.down);
    if sc.power {
        walker.list.run.run(600_000);
        walker.list.run.shell.power_down();
        walker.list.run.run(phase * 2_311);
        let at = walker.list.run.shell.app.label("DV_ROWS");
        walker.list.run.m().load_ram(at, &[0xFF, 0xFF]);
    }
    walker.list.run.press(scan);
    if sc.power {
        let at = walker.list.run.shell.app.label("dist_enter");
        walker.list.run.run_to_addr("dist_enter", at, WAIT);
    }
    let moved = walker.trace("dist_key", true, speed);
    if sc.power {
        assert_eq!(
            app_rows(&mut walker),
            lens_of(sc).len(),
            "the refresh's enter ran before the arrow"
        );
    }
    assert_eq!(moved.action, 1, "the key moves");
    if let Some((stub, call)) = sc.refuse {
        walker.list.fail_at(0, stub, call, 0x67);
    }
    walker
}

/// Sets bit 0 of the byte at iy+16h and bit 7 of the one at iy+0Fh by hand, so the next first timer interrupt
/// takes the OS's page call; no run was seen to reach the two together in a draw.
fn set_wake_bits(walker: &mut Walker) {
    let m = walker.list.run.m();
    for (at, bit) in [(0x8A06u16, 0x01u8), (0x89FF, 0x80)] {
        let byte = m.read_ram(at, 1)[0];
        m.load_ram(at, &[byte | bit]);
    }
}

fn key(down: bool) -> (u8, Key) {
    if down {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    }
}

fn finish(walker: &mut Walker, down: bool, what: &str, sent: u8) {
    let (scan, k) = key(down);
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(k);
    walker.list.log.push(k);
    same_frame(what, &walker.list.run.frame(), &walker.list.shown());
    assert_eq!(ui_sent(walker), sent, "{what}: the rows sent");
}

/// The pairs of each row of the scenario's assertion.
fn lens_of(sc: &Scenario) -> Vec<usize> {
    let lib = lib_of((sc.built)());
    rows_of(&lib, index_of(&lib, sc.label))
        .iter()
        .map(Vec::len)
        .collect()
}

/// The pairs the draw reads the glyphs of, from the model: a full draw's, or a partial draw's, which for an
/// entering row under the table's 23 is the row's own and past it the walk on from row 23.
fn walked(sc: &Scenario, lens: &[usize]) -> usize {
    if sc.power {
        return full_walk(lens, sc.top());
    }
    if sc.row < TABLE {
        return lens[sc.row];
    }
    let (before, pairs, after) = walk(lens, sc.row);
    before + pairs + usize::from(after)
}

/// The draw of the scenario's key from its first row, with the interrupt taken after each of its
/// deepest instructions, which are `sc.masked` bytes down masked. With `sc.refuse`, the stub and the
/// number of the call the partial draw has refused, the draw falls back on a full one and the deepest
/// instructions are the full draw's.
pub fn forced(
    on_theorem: &dyn Fn(&str) -> Walker,
    sc: &Scenario,
    speed: u8,
    timer2_off: bool,
) -> (Vec<Forced>, Deepest) {
    let sent = if sc.refuse.is_some() || sc.power {
        0xFF
    } else {
        0x7E
    };
    let lens = lens_of(sc);
    let mut walker = ready(on_theorem, sc, 0, speed);
    assert_eq!(sc.row, sc.entering(), "{}: the row that enters", sc.what);
    let frame = frame_of(&mut walker);
    assert_eq!(
        frame[4..6],
        (sc.top() as u16).to_le_bytes(),
        "{}: the first row after the key",
        sc.what
    );
    assert_eq!(app_rows(&mut walker), lens.len(), "{}: the rows", sc.what);
    let note = if sc.down { 1 } else { 2 };
    assert_eq!(walker.var("DV_NOTE"), note, "{}: the key's note", sc.what);
    let at = walker.list.run.shell.app.label("dist_draw");
    walker.list.run.run_to_addr("dist_draw", at, WAIT);
    let patch = if sc.power { 0 } else { note };
    assert_eq!(
        walker.var("scr_patch"),
        patch,
        "{}: the shell clears scr_patch after a refresh only",
        sc.what
    );
    let d = deepest_from(&mut walker.list.run, "dist_draw", speed);
    assert_eq!(
        d.entry + 2 - d.low,
        sc.masked,
        "the trace's depth is the figure"
    );
    assert_eq!(
        d.unreachable, 0,
        "every deepest instruction runs with interrupts on"
    );
    assert!(!d.reachable.is_empty());
    finish(&mut walker, sc.down, "the traced draw", sent);
    if let Some((_, call)) = sc.refuse {
        let calls = walker.list.fail_calls(0);
        assert!(
            calls > u16::from(call),
            "the refused call and the full draw's: {calls}"
        );
    }
    if sc.refuse.is_none() && !timer2_off {
        let mut walker = ready(on_theorem, sc, 0, speed);
        walker.list.fail_at(1, "far_lib_glyph", 255, 0x67);
        let at = walker.list.run.shell.app.label("dist_draw");
        walker.list.run.run_to_addr("dist_draw", at, WAIT);
        finish(&mut walker, sc.down, "the counted draw", sent);
        assert_eq!(
            usize::from(walker.list.fail_calls(1)),
            2 * walked(sc, &lens) + 2 * usize::from(sc.long),
            "{}: the glyphs read, two a pair walked",
            sc.what
        );
    }
    let mut found = Vec::new();
    for &target in &d.reachable {
        let before = found.len();
        for idle in [false, true] {
            let phases = if idle { 1 } else { 24 };
            for phase in 0..phases {
                let mut walker = ready(on_theorem, sc, phase, speed);
                let at = walker.list.run.shell.app.label("dist_draw");
                walker.list.run.run_to_addr("dist_draw", at, WAIT);
                if sc.power && timer2_off {
                    set_wake_bits(&mut walker);
                } else if timer2_off {
                    let flags = walker.list.run.m().read_ram(0x89FF, 1)[0];
                    assert_ne!(flags & 0x80, 0, "{}: bit 7 of the byte at iy+0Fh", sc.what);
                }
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
                    finish(&mut walker, sc.down, "after the forced interrupt", sent);
                    found.push(f);
                    break;
                }
                finish(&mut walker, sc.down, "no interrupt was pending", sent);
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

/// A draw whose deepest instructions are taken: the assertion, the first row before the key, the way, the row
/// that enters and the masked depth.
pub struct Scenario {
    what: &'static str,
    built: Open,
    label: &'static str,
    before: usize,
    down: bool,
    row: usize,
    masked: u16,
    /// Whether the held arrow leaves bit 0 of the byte at iy+16h set, so that the mask is 0Fh on the reference
    /// OS, not 0Bh: an UP after a run of DOWNs does not.
    second_timer: bool,
    /// The call the partial draw has refused, which makes the draw a full one, and how many of the
    /// instructions at its deepest point there are.
    refuse: Option<(&'static str, u8)>,
    deepest: usize,
    /// The arrow is pressed after an auto power down: the refresh's enter runs first and the shell clears
    /// scr_patch, so the draw is a full one.
    power: bool,
    /// The row that enters has a pair with a token of DIST_COPY_SIZE codes or more, whose tokens are read again.
    long: bool,
}

impl Scenario {
    /// The first row after the key.
    fn top(&self) -> usize {
        if self.down {
            self.before + 1
        } else {
            self.before - 1
        }
    }

    /// The row the key brings in: the sixth shown going down, the first going up.
    fn entering(&self) -> usize {
        if self.down {
            self.before + 6
        } else {
            self.before - 1
        }
    }
}

/// The draws forced: SEVEN down and up, a long second and first token (24 deep), the four scrolls of dvall
/// that enter row 23 and row 24 from the walk past the table, the scrolls into the last row of 24 and 25
/// rows, the scrolls up into rows 22 to 25 of 276 and the full draws after a power down.
fn scenarios() -> Vec<Scenario> {
    let s = |what, built, label, (before, down, row), masked, second_timer| Scenario {
        what,
        built,
        label,
        before,
        down,
        row,
        masked,
        second_timer,
        refuse: None,
        deepest: 7,
        power: false,
        long: false,
    };
    let (dist, more): (Open, Open) = (dist_lib::built, crate::dist_more::built);
    let (edge, rows): (Open, Open) = (crate::dist_edge::built, crate::dist_rows::built);
    vec![
        s("down", dist, SEVEN, (0, true, 6), 22, true),
        s("up", dist, SEVEN, (1, false, 0), 22, true),
        long(s(
            "a long first token, down",
            more,
            LONG_FIRST_128,
            (0, true, 6),
            24,
            true,
        )),
        long(s(
            "a long second token, up",
            more,
            LONG_SECOND_128,
            (7, false, 6),
            24,
            false,
        )),
        s("down into row 23", dist, ALL, (17, true, 23), 22, true),
        s("down into row 24", dist, ALL, (18, true, 24), 22, true),
        s("up into row 23", dist, ALL, (24, false, 23), 22, false),
        s("up into row 24", dist, ALL, (25, false, 24), 22, false),
        s(
            "down into the last row of 24",
            edge,
            "dme24a",
            (17, true, 23),
            22,
            true,
        ),
        s(
            "down into the last row of 25",
            edge,
            "dme25b",
            (18, true, 24),
            22,
            true,
        ),
        s(
            "276 rows, up into row 22",
            rows,
            ROWS,
            (23, false, 22),
            22,
            false,
        ),
        s(
            "276 rows, up into row 23",
            rows,
            ROWS,
            (24, false, 23),
            22,
            false,
        ),
        s(
            "276 rows, up into row 24",
            rows,
            ROWS,
            (25, false, 24),
            22,
            false,
        ),
        s(
            "276 rows, up into row 25",
            rows,
            ROWS,
            (26, false, 25),
            22,
            false,
        ),
    ]
    .into_iter()
    .chain([
        refused(s("a refusal, down", dist, SEVEN, (0, true, 6), 26, true)),
        refused(s(
            "a refusal, up after one down",
            dist,
            SEVEN,
            (1, false, 0),
            26,
            true,
        )),
        refused(s(
            "a refusal, up after 24 downs",
            dist,
            ALL,
            (24, false, 23),
            26,
            false,
        )),
        powered(s(
            "after a power down, down",
            dist,
            SEVEN,
            (0, true, 6),
            26,
            true,
        )),
        powered(s(
            "after a power down, up after one down",
            dist,
            SEVEN,
            (1, false, 0),
            26,
            true,
        )),
    ])
    .collect()
}

/// The scenario with its partial draw refused at the record: the full draw it falls back on has the
/// eleven deepest instructions of ui_text_width.
fn refused(sc: Scenario) -> Scenario {
    Scenario {
        refuse: Some(("far_lib_record", 1)),
        deepest: 11,
        ..sc
    }
}

/// The scenario whose entering row has the long pair.
fn long(sc: Scenario) -> Scenario {
    Scenario { long: true, ..sc }
}

/// The scenario with its key pressed after a power down: the draw is a full one, with the same eleven.
fn powered(sc: Scenario) -> Scenario {
    Scenario {
        power: true,
        second_timer: false,
        deepest: 11,
        ..sc
    }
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
        sc.deepest,
        "{}: the deepest instructions are lr_cmp24's seven for a partial draw, ui_text_width's eleven for a full one",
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
            let got = forced(&on_theorem, &sc, speed, false);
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

/// The shell holds an arrow key at a scroll. When bit 0 of the flag byte at iy+16h (8A06) is set the OS's
/// second timer is in the mask (0Fh) and pending with the first (status 0Eh): its handler is served first,
/// writes 4 bytes lowest at 0237 and does not reach the keypad scan. With that timer left out of the mask
/// only the first timer's handler runs, and at pc 0170 the same bit, with bit 7 of the byte at iy+0Fh (89FF)
/// tested at 0172, sends it on through the OS's page call at 2B5E, which writes 16 bytes lowest at 2B62. Bit 7
/// is set in these runs, which the test asserts; the power scenarios set both bits by hand. With the bit clear the mask is 0Bh, the handler takes
/// the scan and writes 10 at 047D, as the enter's and the full draw's do with F2 held. The scenarios
/// that refuse the partial draw force the interrupt in the full draw it falls back on.
#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_an_interrupt_after_a_deepest_instruction_of_the_partial_draw_adds_4_10_or_16_bytes()
 {
    for sc in scenarios() {
        let on_theorem = on_theorem_rom((sc.built)());
        for speed in [0u8, 1] {
            for off in [false, true] {
                let os = if off {
                    "ROM, second timer masked"
                } else {
                    "ROM"
                };
                let got = forced(&on_theorem, &sc, speed, off);
                let want = match (sc.second_timer, off) {
                    (false, true) if sc.power => (16, 0x2B62, 0x0A, 0x0B),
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
