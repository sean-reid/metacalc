//! What the sections screen costs on the reference OS at 6 MHz, ignored in the default run: a move with
//! its frame by title and by position, the draw broken down by call, opening the screen and the jump.

use crate::app::*;
use crate::list_real::RING;
use crate::list_rig::*;
use crate::realos::BASE;
use crate::sections_rig::KIND_SECTIONS;
use crate::shellrig::KIND_LIST;
use crate::theorem_rig::lib_of;
use mcemu::{Reached, Regs};

pub const MOVE_BUDGET: u32 = 300_000;

/// The sections screen of a stage on the reference OS, with the machine at rest and its frame's address.
pub struct Probe {
    pub list: Lister,
    pub frame: u16,
    pub len: usize,
}

impl Probe {
    /// The list of `stage` opened at its first assertion and F5 pressed.
    pub fn open(stage: usize) -> Probe {
        let mut list = Lister::on_rom(stage);
        list.open_on_rom();
        Probe::on_sections(list)
    }

    /// The sections screen opened from `list`, which shows an assertion list.
    pub fn on_sections(mut list: Lister) -> Probe {
        let at = list.open_sections();
        list.run.shell.at_rest();
        let stack = list.run.shell.app.label("SCR_STACK");
        let frame = stack + 16 * (list.run.depth() as u16 - 1);
        Probe {
            list,
            frame,
            len: at.len,
        }
    }

    pub fn app(&mut self) -> &mut App {
        &mut self.list.run.shell.app
    }

    /// Writes the cursor and the first title shown into the frame.
    pub fn put(&mut self, cursor: usize, top: usize) {
        let (c, t) = ((cursor as u16).to_le_bytes(), (top as u16).to_le_bytes());
        let frame = self.frame;
        self.app().poke(frame + 2, &[c[0], c[1], t[0], t[1]]);
    }

    /// The cursor and the first title shown in the frame.
    pub fn at(&mut self) -> (usize, usize) {
        let frame = self.frame;
        let b = self.app().peek(frame + 2, 4);
        (
            usize::from(u16::from_le_bytes([b[0], b[1]])),
            usize::from(u16::from_le_bytes([b[2], b[3]])),
        )
    }

    /// sections_key for scancode-code `code`, called as scr_key calls it with scr_patch 0: its status and
    /// T-states.
    pub fn key(&mut self, code: u8) -> (u8, u32) {
        let frame = self.frame;
        let app = self.app();
        let patch = app.label("scr_patch");
        app.poke(patch, &[0]);
        let key = app.label("sections_key");
        let done = app.timed(
            BASE,
            key,
            In {
                a: code,
                hl: frame,
                ..In::default()
            },
        );
        (done.status(), done.tstates)
    }

    /// scr_draw and ui_blit of the screen on top.
    pub fn frame_cost(&mut self) -> (u32, u32) {
        let app = self.app();
        let draw = app.label("scr_draw");
        let draw = app.timed(BASE, draw, In::default()).tstates;
        let blit = app
            .timed(BASE, app.label("far_ui_blit"), In::default())
            .tstates;
        (draw, blit)
    }

    /// The order the calls of one frame are made in: the name's cut and the title bar, then for each of
    /// `rows` rows the read, the glyph conversion, the cut and the row, then the keys.
    pub fn profile(&mut self, rows: usize) -> Vec<(String, u32)> {
        let mut order = vec!["far_ui_clear", "far_ui_truncate", "far_ui_title"];
        for _ in 0..rows {
            order.extend([
                "far_lib_title",
                "ll_glyph",
                "far_ui_truncate",
                "far_ui_list_row",
            ]);
        }
        order.push("far_ui_soft_keys");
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
            if name == "far_ui_soft_keys" {
                assert_eq!(app.m.run_to(BASE, stop, 5_000_000), Reached::Target);
                out.push((name.to_string(), app.m.clock().wrapping_sub(c0)));
                break;
            }
            let ret = app.m.read_ram(sp, 2);
            let ret = u16::from_le_bytes([ret[0], ret[1]]);
            assert_eq!(
                app.m.run_to(BASE, ret, 5_000_000),
                Reached::Target,
                "{name} returns"
            );
            out.push((name.to_string(), app.m.clock().wrapping_sub(c0)));
        }
        let total = app.m.clock().wrapping_sub(start);
        out.push(("total (with the driver)".into(), total));
        app.m.out_port(0x06, BASE);
        out
    }
}

/// The text of title `n` of `stage` as the row shows it: its characters, its width in pixels, and the
/// width after the indent and the cut at 48 characters.
pub fn row_of(built: &Built, n: usize) -> (usize, usize, u8) {
    let lib = lib_of(built);
    let t = &lib.titles()[n];
    let shown: String = t.text.chars().take(48).collect();
    (
        t.text.chars().count(),
        mcui::canvas::text_width(&shown),
        t.depth,
    )
}

pub const SCR_REDRAW: u8 = 1;
pub const UP_CODE: u8 = 1;
pub const DOWN_CODE: u8 = 2;
pub const LEFT_CODE: u8 = 3;
pub const RIGHT_CODE: u8 = 4;
const OPEN_BUDGET: u32 = 1_800_000;

/// Where a key leaves the cursor and the first title shown: one or six titles, clamped, the first title
/// moving as little as it must.
fn after(cursor: usize, top: usize, code: u8, len: usize) -> (usize, usize) {
    let c = match code {
        UP_CODE => cursor.saturating_sub(1),
        LEFT_CODE => cursor.saturating_sub(6),
        DOWN_CODE => (cursor + 1).min(len - 1),
        _ => (cursor + 6).min(len - 1),
    };
    let t = if c < top {
        c
    } else if c >= top + 6 {
        c - 5
    } else {
        top
    };
    (c, t)
}

/// Pinned costs: asserted within 1% above and 2% below, every figure printed first, and printed as
/// source lines when one is missing or moved.
fn pinned(pins: &[(&str, u32)], measured: &[(String, u32)]) {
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

/// A move with its frame at the first, middle and last title of each stage, in T-states, as measured: the
/// row moves redraw part of the screen, the page moves all of it.
const MOVE_PINS: &[(&str, u32)] = &[
    ("stage 0 first row on", 57401),
    ("stage 0 first page on", 309064),
    ("stage 0 middle row back", 59876),
    ("stage 0 middle page back", 299310),
    ("stage 0 middle row on", 60979),
    ("stage 0 middle page on", 315003),
    ("stage 0 last row back", 60964),
    ("stage 0 last page back", 315609),
    ("stage 1 first row on", 57127),
    ("stage 1 first page on", 308790),
    ("stage 1 middle row back", 60572),
    ("stage 1 middle page back", 323967),
    ("stage 1 middle row on", 60685),
    ("stage 1 middle page on", 322837),
    ("stage 1 last row back", 60700),
    ("stage 1 last page back", 327897),
    ("stage 2 first row on", 57878),
    ("stage 2 first page on", 309541),
    ("stage 2 middle row back", 61608),
    ("stage 2 middle page back", 313036),
    ("stage 2 middle row on", 61716),
    ("stage 2 middle page on", 323562),
    ("stage 2 last row back", 62552),
    ("stage 2 last page back", 292851),
];

/// Opening the screen from the stage's last assertion: scr_key (F5, the push and the enter), the first
/// draw and the blit.
const OPEN_PINS: &[(&str, u32)] = &[
    ("opening stage 0", 383093),
    ("opening stage 1", 387662),
    ("opening stage 2", 341112),
];

/// ENTER on the sections screen with the list's first frame, under each kind, from the first, middle and
/// last title of ring's stage.
const JUMP_PINS: &[(&str, u32)] = &[
    ("jump all first", 229113),
    ("jump all middle", 248115),
    ("jump all last", 252581),
    ("jump theorems first", 286690),
    ("jump theorems middle", 324237),
    ("jump theorems last", 331966),
    ("jump axioms first", 289154),
    ("jump axioms middle", 341550),
    ("jump axioms last", 332867),
    ("jump unchecked first", 584580),
    ("jump unchecked middle", 659125),
    ("jump unchecked last", 670981),
];

/// The slowest frame of ring's stage drawn in full: Down from the cursor four rows into a view whose
/// first title is the one that makes the six rows costliest, with the draw forced to draw everything,
/// 339,023 T-states for the key and the frame. It is over MOVE_BUDGET, which a move should fit, so it is
/// pinned at what it measures.
const WORST_MOVE_OVER_THE_BUDGET: u32 = 339_023;
/// The first title of that view.
const WORST_MOVE_FIRST_TITLE: usize = 123;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_10_of_the_24_moves_with_their_frame_cost_more_than_50_ms_and_cost_this_at_the_first_middle_and_last_title_of_each_stage()
 {
    let mut measured = Vec::new();
    for stage in 0..3 {
        let mut p = Probe::open(stage);
        let n = p.len;
        for (place, cursor, codes) in [
            ("first", 0, [DOWN_CODE, RIGHT_CODE]),
            ("middle", n / 2, [UP_CODE, LEFT_CODE]),
            ("middle", n / 2, [DOWN_CODE, RIGHT_CODE]),
            ("last", n - 1, [UP_CODE, LEFT_CODE]),
        ] {
            let top = cursor.saturating_sub(2).min(n - 6);
            for code in codes {
                let (key, draw, blit) = p.moved(cursor, top, code);
                let by = if code == UP_CODE || code == DOWN_CODE {
                    "row"
                } else {
                    "page"
                };
                let dir = if code == UP_CODE || code == LEFT_CODE {
                    "back"
                } else {
                    "on"
                };
                println!(
                    "ROM stage {stage} {place} {by} {dir}: key {key}, draw {draw}, blit {blit}"
                );
                measured.push((
                    format!("stage {stage} {place} {by} {dir}"),
                    key + draw + blit,
                ));
            }
        }
    }
    pinned(MOVE_PINS, &measured);
    for (name, got) in &measured {
        println!(
            "ROM {name}: {got} against {MOVE_BUDGET}: {}",
            if *got > MOVE_BUDGET { "over" } else { "within" }
        );
    }
    let over = measured
        .iter()
        .filter(|(_, got)| *got > MOVE_BUDGET)
        .count();
    assert_eq!(
        (measured.len(), over),
        (24, MOVES_OVER_THE_BUDGET),
        "moves measured, and moves over {MOVE_BUDGET} T-states, which is 50 ms at 6 MHz"
    );
}

/// How many of the 24 moves cost more than MOVE_BUDGET, 50 ms at 6 MHz.
const MOVES_OVER_THE_BUDGET: usize = 10;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_the_slowest_full_frame_on_ring_is_over_the_budget_and_costs_this() {
    let mut p = Probe::open(RING);
    let n = p.len;
    let mut costs = Vec::new();
    for top in 0..=n - 6 {
        let (key, draw, blit) = p.moved_full(top + 4, top, DOWN_CODE);
        costs.push((key + draw + blit, top));
    }
    let (worst, at) = *costs.iter().max().unwrap();
    let best = costs.iter().map(|c| c.0).min().unwrap();
    println!(
        "ROM ring, a row move with the view's first title anywhere: {best} to {worst} (first title {at}) against {MOVE_BUDGET}"
    );
    assert_eq!(at, WORST_MOVE_FIRST_TITLE);
    assert!(worst > MOVE_BUDGET, "the slowest move is over the budget");
    within(
        "the slowest move on ring",
        worst,
        WORST_MOVE_OVER_THE_BUDGET,
    );
    let over = costs.iter().filter(|c| c.0 > MOVE_BUDGET).count();
    println!(
        "ROM ring: {over} of {} first titles are over the budget",
        costs.len()
    );
    let built = p.list.built;
    for i in at..at + 6 {
        let (chars, px, depth) = row_of(built, i);
        println!(
            "ROM worst frame, title {i}: depth {depth}, {chars} characters, {px} pixels of the first 48"
        );
    }
    p.put(at + 4, at);
    let profile = p.profile(6);
    for (name, t) in &profile {
        println!("ROM profile {name}: {t}");
    }
    let (_, blit) = p.frame_cost();
    let of = |name: &str, from: usize| -> u32 {
        profile[..profile.len() - 1]
            .iter()
            .enumerate()
            .filter(|(i, (n, _))| n == name && *i >= from)
            .map(|(_, (_, t))| t)
            .sum()
    };
    let (clear, name_cut, title_bar) = (profile[0].1, profile[1].1, profile[2].1);
    let keys = of("far_ui_soft_keys", 0);
    let (reads, glyphs, cuts, rows) = (
        of("far_lib_title", 3),
        of("ll_glyph", 3),
        of("far_ui_truncate", 3),
        of("far_ui_list_row", 3),
    );
    let own = worst - (blit + clear + name_cut + title_bar + keys + reads + glyphs + cuts + rows);
    println!(
        "ROM worst move {worst} = blit {blit} + clear {clear} + title bar {} (name cut {name_cut}, far_ui_title {title_bar}) + soft keys {keys} + six far_ui_list_row {rows} + six far_lib_title {reads}; what the screen adds itself {}: the glyph conversion {glyphs}, the six cuts {cuts}, the rest {own} (key, name and count, indent, loop)",
        name_cut + title_bar,
        glyphs + cuts + own
    );
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_opening_the_screen_from_the_last_assertion_of_each_stage_fits_its_budget() {
    let mut measured = Vec::new();
    for stage in 0..3 {
        let mut list = Lister::on_rom(stage);
        list.open_on_rom();
        list.jump_to_the_end();
        list.run.shell.at_rest();
        let frame = list.frame_bytes();
        let last = u16::from_le_bytes([frame[2], frame[3]]);
        assert_eq!(
            usize::from(last) + 1,
            list.built.stages[stage].end,
            "the cursor is on the stage's last assertion"
        );
        let app = &mut list.run.shell.app;
        let titles_for = app.label("far_lib_title_for");
        let push = app.timed(
            BASE,
            titles_for,
            In {
                hl: last,
                ..In::default()
            },
        );
        assert_eq!(push.status(), 0);
        let n = usize::from(push.regs.hl) + 1;
        assert_eq!(
            n,
            crate::sections_rig::title_counts(list.built)[stage],
            "stage {stage}: the model's count"
        );
        assert_eq!(n, [18, 39, 167][stage], "stage {stage}: the titles it has");
        let key = app.label("scr_key");
        let opened = app.timed(
            BASE,
            key,
            In {
                a: 11,
                ..In::default()
            },
        );
        assert_eq!(opened.status(), 1, "F5 pushed and the screen is entered");
        assert_eq!(list.run.depth(), 3);
        assert_eq!(list.run.top_kind(), KIND_SECTIONS);
        let mut p = Probe {
            list,
            frame: 0,
            len: n,
        };
        let blits = p.list.run.blits();
        let (draw, blit) = p.frame_cost();
        assert_eq!(p.list.run.blits(), blits + 1, "one frame blitted");
        let total = opened.tstates + draw + blit;
        println!(
            "ROM stage {stage}: {n} titles, lib_title_for of the push {} T-states, scr_key {}, draw {draw}, blit {blit}: {total} against {OPEN_BUDGET}",
            push.tstates, opened.tstates
        );
        assert!(total < OPEN_BUDGET);
        measured.push((format!("opening stage {stage}"), total));
    }
    pinned(OPEN_PINS, &measured);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_the_jump_with_the_lists_frame_fits_its_budget_under_each_kind() {
    use crate::sections_depth::{ROM, Table};
    let mut measured = Vec::new();
    for (name, kind, table) in [
        ("all", mcui::Kind::All, Table::None),
        ("theorems", mcui::Kind::Theorems, Table::None),
        ("axioms", mcui::Kind::Axioms, Table::None),
        ("unchecked", mcui::Kind::Unchecked, Table::Marks),
    ] {
        for place in ["first", "middle", "last"] {
            let mut list = (ROM.list)(kind, table);
            list.open_sections();
            let n = list.sections().len;
            let t = match place {
                "first" => 0,
                "middle" => n / 2,
                _ => n - 1,
            };
            list.goto_title(t);
            list.run.shell.at_rest();
            let app = &mut list.run.shell.app;
            let key = app.label("scr_key");
            let jumped = app.timed(
                BASE,
                key,
                In {
                    a: 5,
                    ..In::default()
                },
            );
            assert_eq!(jumped.status(), 1, "ENTER pops to the list");
            assert_eq!(list.run.depth(), 2);
            assert_eq!(list.run.top_kind(), KIND_LIST);
            let mut p = Probe {
                list,
                frame: 0,
                len: n,
            };
            let blits = p.list.run.blits();
            let (draw, blit) = p.frame_cost();
            assert_eq!(p.list.run.blits(), blits + 1, "one frame blitted");
            let total = jumped.tstates + draw + blit;
            println!(
                "ROM jump under {name} from the {place} title: scr_key {}, draw {draw}, blit {blit}: {total} against {OPEN_BUDGET}",
                jumped.tstates
            );
            assert!(total < OPEN_BUDGET);
            measured.push((format!("jump {name} {place}"), total));
        }
    }
    pinned(JUMP_PINS, &measured);
}

/// The push and the jump where the kind shows nothing, with their frames, on ring's stage: scr_key, the draw
/// and the blit.
const NOTHING_PUSH: u32 = 404_685;
const NOTHING_JUMP: u32 = 746_323;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_where_the_kind_shows_nothing_the_push_and_the_jump_cost_this() {
    use crate::sections_depth::{ROM, Table};
    use crate::ui_support::same_frame;
    let mut list = (ROM.list)(mcui::Kind::Unchecked, Table::AllChecked);
    assert!(
        list.items().is_empty(),
        "every assertion is checked, so the list shows none"
    );
    list.run.shell.at_rest();
    let before = list.list_frame();
    assert_eq!(before[2..6], [0; 4], "the list has no cursor");
    let app = &mut list.run.shell.app;
    let key = app.label("scr_key");
    let pushed = app.timed(
        BASE,
        key,
        In {
            a: 11,
            ..In::default()
        },
    );
    assert_eq!(pushed.status(), 1, "F5 pushes the screen");
    assert_eq!(list.run.depth(), 3);
    assert_eq!(list.run.top_kind(), KIND_SECTIONS);
    assert_eq!(
        list.list_frame()[2..6],
        [0; 4],
        "the push lands on title 0 with the first title 0"
    );
    list.ui.press(mcui::Key::F5);
    list.log.push(mcui::Key::F5);
    let mut p = Probe {
        list,
        frame: 0,
        len: 0,
    };
    let blits = p.list.run.blits();
    let (draw, blit) = p.frame_cost();
    assert_eq!(p.list.run.blits(), blits + 1, "one frame blitted");
    same_frame("the push", &p.list.run.frame(), &p.list.shown());
    let push = pushed.tstates + draw + blit;
    println!(
        "ROM F5 where the kind shows nothing: scr_key {}, draw {draw}, blit {blit}: {push}",
        pushed.tstates
    );
    let app = &mut p.list.run.shell.app;
    let jumped = app.timed(
        BASE,
        key,
        In {
            a: 5,
            ..In::default()
        },
    );
    assert_eq!(jumped.status(), 1, "ENTER pops to the list");
    assert_eq!(p.list.run.depth(), 2);
    assert_eq!(p.list.run.top_kind(), KIND_LIST);
    assert_eq!(
        p.list.list_frame(),
        before,
        "the jump left the list as it was"
    );
    p.list.ui.press(mcui::Key::Enter);
    p.list.log.push(mcui::Key::Enter);
    let blits = p.list.run.blits();
    let (draw, blit) = p.frame_cost();
    assert_eq!(p.list.run.blits(), blits + 1, "one frame blitted");
    let jump = jumped.tstates + draw + blit;
    println!(
        "ROM the jump where the kind shows nothing: scr_key {}, draw {draw}, blit {blit}: {jump}",
        jumped.tstates
    );
    within("the push", push, NOTHING_PUSH);
    within("the jump", jump, NOTHING_JUMP);
}
