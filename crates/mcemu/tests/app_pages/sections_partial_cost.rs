//! What a move that redraws part of the sections screen costs on the reference OS at 6 MHz, ignored in
//! the default run: UP and DOWN in view and scrolling by one over every view of ring's largest stage, the
//! worst views, the parts of each, and the instructions the flag adds to the loop.

use crate::app::*;
use crate::list_real::RING;
use crate::realos::BASE;
use crate::sections_real_cost::*;
use mcemu::{Reached, Regs};

/// Pinned costs: asserted within 1% above and 2% below, every figure printed first, and printed as
/// source lines when one is missing or moved.
pub fn pinned_pins(pins: &[(&str, u32)], measured: &[(String, u32)]) {
    let mut wrong = Vec::new();
    for (name, got) in measured {
        println!("ROM {name}: {got} T-states");
        let line = format!("    (\"{name}\", {got}),");
        match pins.iter().find(|(n, _)| n == name) {
            Some(&(_, want)) => {
                let (low, high) = (want - want / 50, want + want / 100);
                if !(low..=high).contains(got) {
                    wrong.push(line);
                }
            }
            None => wrong.push(line),
        }
    }
    assert!(
        wrong.is_empty(),
        "no pin, or a pin that moved:\n{}",
        wrong.join("\n")
    );
}

impl Probe {
    /// A move from `cursor` with the first title at `top`: the key was taken, the cursor and first title are
    /// the model's rule, one frame is blitted. Returns the key, the draw and the blit.
    pub fn moved(&mut self, cursor: usize, top: usize, code: u8) -> (u32, u32, u32) {
        self.moved_with(cursor, top, code, false)
    }

    /// `moved` with the draw forced to draw everything, as a key that does not ask for a partial draw
    /// leaves it.
    pub fn moved_full(&mut self, cursor: usize, top: usize, code: u8) -> (u32, u32, u32) {
        self.moved_with(cursor, top, code, true)
    }

    fn moved_with(&mut self, cursor: usize, top: usize, code: u8, full: bool) -> (u32, u32, u32) {
        self.put(cursor, top);
        let blits = self.list.run.blits();
        let (status, key) = self.key(code);
        assert_eq!(status, SCR_REDRAW, "the key was taken and moves");
        let want = after(cursor, top, code, self.len);
        assert_ne!(want.0, cursor, "the cursor moves");
        assert_eq!(self.at(), want, "the cursor and first title after");
        let patch = self.app().label("scr_patch");
        let asked = self.app().peek(patch, 1)[0];
        let partial = matches!(code, UP_CODE | DOWN_CODE);
        assert_eq!(
            asked,
            u8::from(partial),
            "the key asks for a partial draw as the rule says"
        );
        if full {
            self.app().poke(patch, &[0]);
        }
        let (draw, blit) = self.frame_cost();
        assert_eq!(self.list.run.blits(), blits + 1, "one frame blitted");
        (key, draw, blit)
    }
}

/// What a move may not cost less than, whatever the pins: the key, two flips, the title and the blit
/// of three rows; and for a scroll the shift and a row read from the library as well.
const IN_VIEW_FLOOR: u32 = 50_000;
const SCROLL_FLOOR: u32 = 120_000;

/// A move's cost split as `Probe::moved` returns it, and where it was made.
#[derive(Clone, Copy, Debug)]
struct Move {
    total: u32,
    top: usize,
    row: usize,
}

/// The cheapest and dearest of a set of moves.
fn extremes(moves: &[Move]) -> (Move, Move) {
    assert!(!moves.is_empty());
    let first =
        |f: fn(&Move, &Move) -> std::cmp::Ordering| *moves.iter().min_by(|a, b| f(a, b)).unwrap();
    (
        first(|a, b| a.total.cmp(&b.total)),
        first(|a, b| b.total.cmp(&a.total)),
    )
}

/// A figure, what it was pinned at, and the least it may be.
struct Pin {
    what: String,
    got: u32,
    print: u32,
    floor: u32,
}

impl Pin {
    fn new(what: &str, got: u32, print: u32, floor: u32) -> Pin {
        Pin {
            what: what.to_string(),
            got,
            print,
            floor,
        }
    }
}

/// Prints every figure, then asserts each is within 2 percent of its pin either way and above its floor.
fn pinned(pins: &[Pin]) {
    let mut wrong = Vec::new();
    for Pin {
        what,
        got,
        print,
        floor,
    } in pins
    {
        let (low, high) = (print - print / 50, print + print / 50);
        println!(
            "ROM {what}: {got} T-states (pinned {print}, allowed {low} to {high}, floor {floor})"
        );
        if *got <= *floor || !(low..=high).contains(got) {
            wrong.push(format!("{what}: {got}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "pins that moved or sit under their floor: {wrong:?}"
    );
}

/// Every in-view and scrolling move of ring's largest stage with the view's first title anywhere.
struct Sweep {
    in_view_down: Vec<Move>,
    in_view_up: Vec<Move>,
    scroll_down: Vec<Move>,
    scroll_up: Vec<Move>,
}

fn sweep(p: &mut Probe) -> Sweep {
    let n = p.len;
    let mut s = Sweep {
        in_view_down: Vec::new(),
        in_view_up: Vec::new(),
        scroll_down: Vec::new(),
        scroll_up: Vec::new(),
    };
    let measure = |p: &mut Probe, cursor: usize, top: usize, code: u8| {
        let (key, draw, blit) = p.moved(cursor, top, code);
        Move {
            total: key + draw + blit,
            top,
            row: cursor - top,
        }
    };
    for top in 0..=n - 6 {
        for row in 0..5 {
            s.in_view_down.push(measure(p, top + row, top, DOWN_CODE));
        }
        for row in 1..6 {
            s.in_view_up.push(measure(p, top + row, top, UP_CODE));
        }
        if top + 6 < n {
            s.scroll_down.push(measure(p, top + 5, top, DOWN_CODE));
        }
        if top > 0 {
            s.scroll_up.push(measure(p, top, top, UP_CODE));
        }
    }
    s
}

/// The totals of the sweep and of the views the study names, in T-states as measured.
const IN_VIEW_DOWN_BEST: u32 = 57878;
const IN_VIEW_DOWN_WORST: u32 = 63009;
const IN_VIEW_UP_BEST: u32 = 57801;
const IN_VIEW_UP_WORST: u32 = 62932;
const SCROLL_DOWN_BEST: u32 = 123673;
const SCROLL_DOWN_WORST: u32 = 148173;
const SCROLL_UP_BEST: u32 = 124045;
const SCROLL_UP_WORST: u32 = 148038;
/// The study's worst view, first title 123: DOWN from its fifth row, which stays in view, and DOWN from
/// its last row, which scrolls.
const VIEW_123_IN_VIEW: u32 = 62509;
const VIEW_123_SCROLL: u32 = 138474;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_an_in_view_move_and_a_scroll_by_one_on_ring_cost_this_and_are_far_under_the_budget()
 {
    let mut p = Probe::open(RING);
    let s = sweep(&mut p);
    let built = p.list.built;
    let mut pins = Vec::new();
    for (name, moves, floor, best_pin, worst_pin) in [
        (
            "in view DOWN",
            &s.in_view_down,
            IN_VIEW_FLOOR,
            IN_VIEW_DOWN_BEST,
            IN_VIEW_DOWN_WORST,
        ),
        (
            "in view UP",
            &s.in_view_up,
            IN_VIEW_FLOOR,
            IN_VIEW_UP_BEST,
            IN_VIEW_UP_WORST,
        ),
        (
            "scroll DOWN",
            &s.scroll_down,
            SCROLL_FLOOR,
            SCROLL_DOWN_BEST,
            SCROLL_DOWN_WORST,
        ),
        (
            "scroll UP",
            &s.scroll_up,
            SCROLL_FLOOR,
            SCROLL_UP_BEST,
            SCROLL_UP_WORST,
        ),
    ] {
        let (best, worst) = extremes(moves);
        println!(
            "ROM ring {name}: {} moves, best {} (first title {}, row {}), worst {} (first title {}, row {})",
            moves.len(),
            best.total,
            best.top,
            best.row,
            worst.total,
            worst.top,
            worst.row
        );
        assert!(
            worst.total < MOVE_BUDGET,
            "{name}: the dearest move is over {MOVE_BUDGET}"
        );
        pins.push(Pin::new(
            &format!("ring {name} best"),
            best.total,
            best_pin,
            floor,
        ));
        pins.push(Pin::new(
            &format!("ring {name} worst"),
            worst.total,
            worst_pin,
            floor,
        ));
        if name.starts_with("scroll") {
            let title = if name.ends_with("DOWN") {
                worst.top + 6
            } else {
                worst.top - 1
            };
            let (chars, px, depth) = row_of(built, title);
            println!(
                "ROM dearest {name} entering row, title {title}: depth {depth}, {chars} characters, {px} pixels of the first 48, {}",
                if chars > 48 { "cut" } else { "not cut" }
            );
        }
    }
    let at_123 = |moves: &[Move], row: usize| {
        moves
            .iter()
            .find(|m| m.top == 123 && m.row == row)
            .copied()
            .expect("the view with first title 123")
    };
    pins.push(Pin::new(
        "ring view 123, DOWN from its fifth row",
        at_123(&s.in_view_down, 4).total,
        VIEW_123_IN_VIEW,
        IN_VIEW_FLOOR,
    ));
    pins.push(Pin::new(
        "ring view 123, DOWN from its last row",
        at_123(&s.scroll_down, 5).total,
        VIEW_123_SCROLL,
        SCROLL_FLOOR,
    ));
    pinned(&pins);
}

impl Probe {
    /// scr_draw run once in the driver, with the T-states each call to `order`'s labels takes, in the
    /// order the draw makes them, and the whole run with the driver at the end.
    fn calls(&mut self, order: &[&str]) -> Vec<(String, u32)> {
        let app = self.app();
        let stop = app.label("screen_ret");
        let draw = app.label("scr_draw");
        let [lo, hi] = draw.to_le_bytes();
        let [slo, shi] = stop.to_le_bytes();
        app.poke(app.driver, &[0xCD, lo, hi, 0xC3, slo, shi]);
        app.m.out_port(0x06, BASE);
        app.m.set_regs(&Regs {
            af: 0,
            bc: 0,
            de: 0,
            hl: 0,
            ix: 0x1111,
            iy: 0x89F0,
            sp: app.stack,
            pc: app.driver,
            af2: 0x2222,
            bc2: 0x3333,
            de2: 0x4444,
            hl2: 0x5555,
            i: 0xFF,
            iff1: 0,
            iff2: 0,
            im: 1,
        });
        let start = app.m.clock();
        let mut out = Vec::new();
        for name in order {
            let at = app.label(name);
            assert_eq!(app.m.run_to(BASE, at, 5_000_000), Reached::Target, "{name}");
            let (c0, sp) = (app.m.clock(), app.m.regs().sp);
            let ret = app.m.read_ram(sp, 2);
            let ret = u16::from_le_bytes([ret[0], ret[1]]);
            // A routine the draw jumps to returns to the driver in RAM: it is timed to the driver's
            // jump to screen_ret, whose own cost it includes.
            let to = if ret >= 0x8000 { stop } else { ret };
            assert_eq!(
                app.m.run_to(BASE, to, 5_000_000),
                Reached::Target,
                "{name} returns"
            );
            out.push((name.to_string(), app.m.clock().wrapping_sub(c0)));
        }
        if app.m.pc() != stop {
            assert_eq!(app.m.run_to(BASE, stop, 5_000_000), Reached::Target);
        }
        out.push((
            "the whole draw with the driver".into(),
            app.m.clock().wrapping_sub(start),
        ));
        out
    }

    /// The blit of what the draw wrote.
    fn blit(&mut self) -> u32 {
        let app = self.app();
        let blit = app.label("far_ui_blit");
        app.timed(BASE, blit, In::default()).tstates
    }
}

/// The calls of a draw in view, and of one that scrolls.
const IN_VIEW_CALLS: [&str; 5] = [
    "app_stage_block",
    "far_ui_invert_row",
    "far_ui_invert_row",
    "far_ui_clear_rows",
    "sections_title",
];
const SCROLL_CALLS: [&str; 6] = [
    "app_stage_block",
    "far_ui_invert_row",
    "far_ui_shift_rows",
    "sections_row",
    "far_ui_clear_rows",
    "sections_title",
];

/// The parts of the study's worst view, first title 123, in T-states: the key, each call of the draw
/// in the order made, the rest of the draw (the dispatch and the draw's own instructions), and the blit.
fn parts(p: &mut Probe, cursor: usize, code: u8, order: &[&str]) -> Vec<(String, u32)> {
    let top = 123;
    p.put(cursor, top);
    let (status, key) = p.key(code);
    assert_eq!(status, SCR_REDRAW);
    let flag = p.app().label("scr_patch");
    assert_eq!(
        p.app().peek(flag, 1),
        [1],
        "the key asks for a partial draw"
    );
    let mut out = vec![("key".to_string(), key)];
    let calls = p.calls(order);
    let whole = calls.last().unwrap().1;
    let named: u32 = calls[..calls.len() - 1].iter().map(|c| c.1).sum();
    out.extend(calls);
    out.push(("the rest of the draw and its driver".into(), whole - named));
    out.push(("blit".into(), p.blit()));
    for (name, t) in &out {
        println!(
            "ROM view 123, code {code}, cursor row {}: {name} {t}",
            cursor - top
        );
    }
    out
}

/// The parts of the moves in the worst view of the study, first title 123, as `parts` returns them: the
/// key, the draw's calls, the whole draw with the driver, what the draw does itself, and the blit.
type Parts = [(&'static str, u32); 9];
const IN_VIEW_DOWN_PARTS: Parts = [
    ("key", 578),
    ("app_stage_block", 117),
    ("far_ui_invert_row", 2900),
    ("far_ui_invert_row", 2900),
    ("far_ui_clear_rows", 1600),
    ("sections_title", 19581),
    ("the whole draw with the driver", 28051),
    ("the rest of the draw and its driver", 953),
    ("blit", 33899),
];
const IN_VIEW_UP_PARTS: Parts = [
    ("key", 501),
    ("app_stage_block", 117),
    ("far_ui_invert_row", 2900),
    ("far_ui_invert_row", 2900),
    ("far_ui_clear_rows", 1600),
    ("sections_title", 19581),
    ("the whole draw with the driver", 28051),
    ("the rest of the draw and its driver", 953),
    ("blit", 33837),
];
type ScrollParts = [(&'static str, u32); 10];
const SCROLL_DOWN_PARTS: ScrollParts = [
    ("key", 678),
    ("app_stage_block", 117),
    ("far_ui_invert_row", 2900),
    ("far_ui_shift_rows", 13797),
    ("sections_row", 32570),
    ("far_ui_clear_rows", 1600),
    ("sections_title", 19611),
    ("the whole draw with the driver", 71637),
    ("the rest of the draw and its driver", 1042),
    ("blit", 66178),
];
const SCROLL_UP_PARTS: ScrollParts = [
    ("key", 531),
    ("app_stage_block", 117),
    ("far_ui_invert_row", 2900),
    ("far_ui_shift_rows", 13801),
    ("sections_row", 41089),
    ("far_ui_clear_rows", 1600),
    ("sections_title", 19581),
    ("the whole draw with the driver", 80138),
    ("the rest of the draw and its driver", 1050),
    ("blit", 66178),
];

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_the_parts_of_an_in_view_move_and_of_a_scroll_in_the_worst_view_cost_this() {
    let mut p = Probe::open(RING);
    let view = parts(&mut p, 123 + 4, DOWN_CODE, &IN_VIEW_CALLS);
    let up = parts(&mut p, 123 + 3, UP_CODE, &IN_VIEW_CALLS);
    let scroll = parts(&mut p, 123 + 5, DOWN_CODE, &SCROLL_CALLS);
    let scroll_up = parts(&mut p, 123, UP_CODE, &SCROLL_CALLS);
    let mut pins = Vec::new();
    for (name, v, want) in [
        ("in view DOWN", &view, &IN_VIEW_DOWN_PARTS[..]),
        ("in view UP", &up, &IN_VIEW_UP_PARTS[..]),
        ("scroll DOWN", &scroll, &SCROLL_DOWN_PARTS[..]),
        ("scroll UP", &scroll_up, &SCROLL_UP_PARTS[..]),
    ] {
        assert_eq!(v.len(), want.len(), "{name}: the parts");
        for ((got_name, got), (want_name, print)) in v.iter().zip(want.iter()) {
            assert_eq!(got_name, want_name, "{name}: the order of the parts");
            pins.push(Pin::new(
                &format!("view 123 {name}, {got_name}"),
                *got,
                *print,
                0,
            ));
        }
    }
    pinned(&pins);
}
