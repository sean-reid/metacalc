//! Probes of the parts of a theorem move: the dearest press of each kind traced by routine, and the unit
//! costs of the calls a cursor pass would make. Ignored in the default run.

use crate::app::*;
use crate::list_real::RING;
use crate::profile::*;
use crate::realos::BASE;
use crate::theorem_mirror::Mirror;
use crate::theorem_probe::{Press, kind_of, rom_walk, shape};
use crate::theorem_real::{Rom, measure, picks};
use crate::theorem_rig::*;
use mcui::Key;
use std::collections::BTreeMap;

const WIDTH: usize = 92;

fn code(key: Key) -> u8 {
    match key {
        Key::Up => 1,
        Key::Down => 2,
        Key::Left => 3,
        Key::Right => 4,
        Key::Enter => 5,
        Key::F1 => 7,
        other => panic!("{other:?}"),
    }
}

/// Routines of a trace worth a line each: calls, inclusive T-states and own.
const KEY_PARTS: [&str; 16] = [
    "theorem_key",
    "theorem_select",
    "theorem_finish",
    "theorem_followed",
    "theorem_folded_bits",
    "theorem_drawn",
    "theorem_recount",
    "theorem_store",
    "far_fm_step",
    "far_fm_folded",
    "far_fm_fold",
    "far_fm_nodes",
    "far_fm_span",
    "far_fm_select",
    "far_fm_rows",
    "fo_effective",
];

const DRAW_PARTS: [&str; 24] = [
    "theorem_draw",
    "theorem_statement",
    "far_fm_draw",
    "fm_draw",
    "far_fm_pass",
    "fm_pass",
    "fo_fresh",
    "theorem_seat",
    "theorem_part",
    "far_fm_cursor",
    "far_fm_select",
    "far_ui_clear",
    "far_ui_title",
    "far_ui_soft_keys",
    "far_ui_marker",
    "cu_prepare",
    "fo_effective",
    "cu_end",
    "cu_rect",
    "fy_window",
    "ly_scan",
    "ly_draw",
    "dw_flush",
    "ui_invert",
];

fn parts(what: &str, p: &Profile, names: &[&str]) {
    println!(
        "PARTS {what}: {} T-states, {} far calls ({} T-states in far code)",
        p.total, p.far_calls, p.far_own
    );
    for name in names {
        if let Some((calls, incl, own)) = p.by_name.get(*name) {
            println!("PARTS {what}:   {name:24} {calls:4} calls {incl:8} inclusive {own:8} own");
        }
    }
}

/// The three assertions whose moves are traced: the study's worst, then ring's largest by nodes.
fn traced(lib: &mcui::data::Lib, end: usize) -> Vec<usize> {
    let mut out = vec![
        (0..end)
            .find(|&n| lib.label(n) == "df-rng")
            .expect("ring has df-rng"),
    ];
    for n in picks(lib, end) {
        if out.len() < 3 && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

#[test]
#[ignore = "probe: needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn probe_the_parts_of_a_theorem_move() {
    let mut rom = Rom::open(RING);
    let lib = lib_of(rom.list.built);
    let end = rom.list.pos().len;
    let names = Names::of(rom.list.built);
    for n in traced(&lib, end) {
        let walk = rom_walk(n, &mut rom, &lib, true);
        println!("TRACED {}: {} keys", walk.label, walk.log.len());
        let mut targets: BTreeMap<String, &Press> = BTreeMap::new();
        for p in walk.presses.iter().filter(|p| p.answer == 1) {
            let mut tags = vec![kind_of(p)];
            if p.before.scroll == p.after.scroll && !matches!(p.key, Key::Enter | Key::F1) {
                tags.push(format!(
                    "cursor only, old {} new {}",
                    shape(p.before),
                    shape(p.after)
                ));
            }
            for tag in tags {
                let slot = targets.entry(tag).or_insert(p);
                if p.spent > slot.spent {
                    *slot = p;
                }
            }
        }
        for (tag, p) in targets {
            let what = format!("{} {tag} #{} {:?}", walk.label, p.index, p.key);
            rom.open_at(n);
            for &key in &walk.log[..p.index] {
                rom.press(key);
            }
            let frame = rom.stack + 32;
            let app = &mut rom.list.run.shell.app;
            let before = app.frame();
            let t = trace(
                app,
                app.label("theorem_key"),
                In {
                    a: code(p.key),
                    hl: frame,
                    ..In::default()
                },
            );
            assert_eq!(t.status, 1, "{what}: the key redraws");
            let key = profile(&names, &t);
            parts(&format!("{what} key"), &key, &KEY_PARTS);
            let t = trace(app, app.label("scr_draw"), In::default());
            let draw = profile(&names, &t);
            parts(&format!("{what} draw"), &draw, &DRAW_PARTS);
            let blit = app.timed(BASE, app.label("far_ui_blit"), In::default());
            let after = app.frame();
            let changed = (0..8).fold(0u8, |m, r| {
                m | u8::from(before[r * 96..(r + 1) * 96] != after[r * 96..(r + 1) * 96]) << r
            });
            println!(
                "PARTS {what}: key {} + draw {} + blit {} = {}; rows changed {changed:02X}",
                key.total,
                draw.total,
                blit.tstates,
                key.total + draw.total + blit.tstates
            );
            assert!(
                (key.total + draw.total).abs_diff(p.split.0 + p.split.1) < 150,
                "{what}: the trace costs what the walk measured"
            );
        }
    }
}

#[test]
#[ignore = "probe: needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn probe_the_dearest_cursor_only_move_by_routine() {
    let mut rom = Rom::open(RING);
    let lib = lib_of(rom.list.built);
    let end = rom.list.pos().len;
    let names = Names::of(rom.list.built);
    let n = (0..end)
        .find(|&n| lib.label(n) == "df-ring")
        .expect("ring has df-ring");
    let walk = rom_walk(n, &mut rom, &lib, true);
    let p = walk
        .presses
        .iter()
        .filter(|p| p.answer == 1 && p.before.scroll == p.after.scroll)
        .filter(|p| !matches!(p.key, Key::Enter | Key::F1))
        .max_by_key(|p| p.spent)
        .expect("a cursor only move");
    println!(
        "DEAREST df-ring #{} {:?}: {:?} -> {:?}, spent {}",
        p.index, p.key, p.before, p.after, p.spent
    );
    assert_eq!((p.index, p.key), (181, Key::Up));
    assert_eq!(p.spent, 179_312);
    rom.open_at(n);
    for &key in &walk.log[..p.index] {
        rom.press(key);
    }
    let frame = rom.stack + 32;
    let app = &mut rom.list.run.shell.app;
    let t = trace(
        app,
        app.label("theorem_key"),
        In {
            a: code(p.key),
            hl: frame,
            ..In::default()
        },
    );
    assert_eq!(t.status, 1, "the key redraws");
    let key = profile(&names, &t);
    parts("DEAREST key", &key, &KEY_PARTS);
    let t = trace(app, app.label("scr_draw"), In::default());
    let draw = profile(&names, &t);
    parts("DEAREST draw", &draw, &DRAW_PARTS);
    let blit = app.timed(BASE, app.label("far_ui_blit"), In::default());
    println!(
        "DEAREST: key {} + draw {} + blit {}",
        key.total, draw.total, blit.tstates
    );
    assert!((key.total + draw.total).abs_diff(p.split.0 + p.split.1) < 150);
}

/// A call on the entry page timed on its own: a far stub, with its arguments.
fn call(rom: &mut Rom, what: &str, label: &str, a: u8, bc: u16, de: u16) -> Done {
    let app = &mut rom.list.run.shell.app;
    let at = app.label(label);
    let done = measure(
        app,
        at,
        In {
            a,
            bc,
            de,
            ..In::default()
        },
    );
    println!(
        "UNIT {what}: {} T-states, status {}",
        done.tstates,
        done.status()
    );
    done
}

#[test]
#[ignore = "probe: needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn probe_the_unit_costs_of_a_theorem_screen() {
    let mut rom = Rom::open(RING);
    let lib = lib_of(rom.list.built);
    let end = rom.list.pos().len;
    let n = (0..end)
        .find(|&n| lib.label(n) == "df-rng")
        .expect("ring has df-rng");
    rom.open_at(n);
    for n in traced(&lib, end) {
        let (starts, rows) = Mirror::new(&lib, n).starts();
        let nodes: Vec<usize> = lib.statement(n).all().iter().map(|e| e.len()).collect();
        println!(
            "UNIT {}: statements start at rows {starts:?}, {rows} rows, nodes {nodes:?}",
            lib.label(n)
        );
    }
    let width = WIDTH as u16;
    let select = call(
        &mut rom,
        "far_fm_select, the conclusion",
        "far_fm_select",
        0,
        0,
        0xFF,
    );
    assert_eq!(select.status(), 0, "the conclusion is selected");
    call(
        &mut rom,
        "far_fm_select, statement 0",
        "far_fm_select",
        0,
        0,
        0,
    );
    call(
        &mut rom,
        "far_fm_select, the conclusion",
        "far_fm_select",
        0,
        0,
        0xFF,
    );
    call(&mut rom, "far_fm_cursor, node 3", "far_fm_cursor", 3, 0, 0);
    call(&mut rom, "far_fm_cursor, none", "far_fm_cursor", 0xFF, 0, 0);
    call(&mut rom, "far_fm_folded, node 3", "far_fm_folded", 0, 0, 3);
    call(
        &mut rom,
        "far_fm_step, node 3 first child",
        "far_fm_step",
        0,
        0,
        (1 << 8) | 3,
    );
    call(
        &mut rom,
        "far_fm_span, node 3",
        "far_fm_span",
        0,
        0,
        (width << 8) | 3,
    );
    call(
        &mut rom,
        "far_fm_rows, kept width",
        "far_fm_rows",
        0,
        0,
        width << 8,
    );
    call(
        &mut rom,
        "far_fm_rows, width 93 so that nothing is kept",
        "far_fm_rows",
        0,
        0,
        93 << 8,
    );
    call(
        &mut rom,
        "far_fm_rows, width 60",
        "far_fm_rows",
        0,
        0,
        60 << 8,
    );
    // A pass over the whole conclusion with no line in the window: fy_window and ly_scan for each
    // line, and cu_prepare when a cursor is set.
    let walk = |rom: &mut Rom, row: u16| {
        let app = &mut rom.list.run.shell.app;
        let at = app.label("far_fm_draw");
        let done = measure(
            app,
            at,
            In {
                bc: (100 << 8) | 101,
                de: (width << 8) | 3,
                hl: row,
                ..In::default()
            },
        );
        println!(
            "UNIT far_fm_draw, no line in the window, row {row}: {} T-states",
            done.tstates
        );
        done.tstates
    };
    call(&mut rom, "far_fm_cursor, none", "far_fm_cursor", 0xFF, 0, 0);
    let nothing = walk(&mut rom, 200);
    let whole = walk(&mut rom, 1);
    assert!(
        nothing < whole,
        "a pass over six lines costs more than none"
    );
    for node in [3u8, 63] {
        call(
            &mut rom,
            &format!("far_fm_cursor, node {node}"),
            "far_fm_cursor",
            node,
            0,
            0,
        );
        walk(&mut rom, 1);
        call(
            &mut rom,
            &format!("far_fm_folded, node {node}"),
            "far_fm_folded",
            0,
            0,
            u16::from(node),
        );
    }
    call(
        &mut rom,
        "far_ui_invert, x 0 y 9 width 2 height 7",
        "far_ui_invert",
        0,
        9,
        (2 << 8) | 7,
    );
    let marker = |rom: &mut Rom, row: u8| {
        call(
            rom,
            &format!("far_ui_marker, row {row}"),
            "far_ui_marker",
            row,
            0,
            0,
        )
    };
    marker(&mut rom, 3);
    marker(&mut rom, 9);
    for (x, y, w) in [(4u16, 8u16, 92u16), (4, 8, 20), (2, 56, 94)] {
        call(
            &mut rom,
            &format!("far_ui_invert, x {x} y {y} width {w}"),
            "far_ui_invert",
            0,
            (x << 8) | y,
            (w << 8) | 8,
        );
    }
    let dirty = rom.list.run.shell.app.label("ui_dirty");
    let mut blit = Vec::new();
    for mask in 0..=u8::MAX {
        rom.list.run.shell.app.poke(dirty, &[mask]);
        let done = call(
            &mut rom,
            &format!("BLIT {mask:02X}"),
            "far_ui_blit",
            0,
            0,
            0,
        );
        blit.push(done.tstates);
    }
    assert!(blit[0x00] < blit[0x02] && blit[0x02] < blit[0x7E] && blit[0x7E] < blit[0xFF]);
    assert!((13_000..15_000).contains(&blit[0x02]), "one row");
}
