//! Probes of what a key costs on the theorem screen and which rows of its frame it changes, on the
//! reference OS with ring: every key of the cost walk sorted into kinds, the parts of a move traced
//! by routine, and the unit costs of the calls a cursor pass would make. Ignored in the default run;
//! the figures are printed and the walk's totals are asserted.

use crate::list_real::RING;
use crate::shellrig::model;
use crate::theorem_mirror::Mirror;
use crate::theorem_real::{MOVE_BUDGET, Rom, model_at, picks};
use crate::theorem_rig::*;
use mcui::canvas::CONTENT_ROWS;
use mcui::{Key, State};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct At {
    pub s: usize,
    pub n: usize,
    pub scroll: usize,
    pub hidden: bool,
    pub folded: usize,
}

fn at_of(ui: &mcui::Ui) -> At {
    match ui.state() {
        State::Theorem {
            statement,
            node,
            scroll,
            folded,
            hidden,
            ..
        } => At {
            s: statement,
            n: node,
            scroll,
            hidden,
            folded,
        },
        other => panic!("{other:?}"),
    }
}

/// One key of a walk: what the model says before and after, what the app answered and spent.
pub struct Press {
    pub label: String,
    pub key: Key,
    pub answer: u8,
    pub before: At,
    pub after: At,
    pub rows_before: usize,
    pub rows_after: usize,
    pub spent: u32,
    pub split: (u32, u32, u32),
    /// The text rows the old cursor's pieces or marker lie on inside the window, and the new one's.
    pub old_rows: u8,
    pub new_rows: u8,
    /// The text rows where the model's frames before and after differ.
    pub diff: u8,
    /// Lines of the old and the new statement a pass would walk, and the lines the node is drawn on.
    pub walk: (usize, usize),
    pub index: usize,
}

#[derive(Default)]
pub struct Walk {
    pub presses: Vec<Press>,
    pub log: Vec<Key>,
    pub label: String,
}

fn row_bit(row: usize, scroll: usize) -> u8 {
    if (scroll..scroll + CONTENT_ROWS).contains(&row) {
        1 << (1 + row - scroll)
    } else {
        0
    }
}

/// The text rows of the window that the cursor at (s, n) is drawn on: the marker's row for node 0,
/// else the rows of the node's pieces.
fn cursor_rows(m: &Mirror, s: usize, n: usize, scroll: usize) -> u8 {
    let (starts, _) = m.starts();
    if n == 0 {
        return row_bit(starts[s], scroll);
    }
    let (top, bottom) = m.span(s, n);
    (top..bottom).fold(0, |mask, row| mask | row_bit(row, scroll))
}

/// The lines of statement s from its first to the last line of node n that a pass walks, cut at the
/// window's last row.
fn walked(m: &Mirror, s: usize, n: usize, scroll: usize) -> usize {
    if n == 0 {
        return 0;
    }
    let (starts, _) = m.starts();
    let (_, bottom) = m.span(s, n);
    bottom.min(scroll + CONTENT_ROWS).saturating_sub(starts[s])
}

fn row_mask(before: &[u8], after: &[u8]) -> u8 {
    (0..8).fold(0, |mask, r| {
        let range = r * 96..(r + 1) * 96;
        mask | u8::from(before[range.clone()] != after[range]) << r
    })
}

/// Presses `key` on the model and on the app and records what each did.
fn step(ui: &mut mcui::Ui, rom: &mut Rom, mirror: &mut Mirror, key: Key, walk: &mut Walk) {
    let before = at_of(ui);
    let frame_before = model::frame(ui);
    let (_, rows_before) = mirror.starts();
    let old_rows = cursor_rows(mirror, before.s, before.n, before.scroll);
    let old_walk = walked(mirror, before.s, before.n, before.scroll);
    ui.press(key);
    if matches!(key, Key::Enter | Key::F1) {
        mirror.toggle(before.s, before.n);
    }
    let after = at_of(ui);
    assert_eq!(
        mirror.folded(),
        after.folded,
        "the mirror's folds after {key:?}"
    );
    let (answer, spent) = rom.press(key);
    let frame = rom.frame();
    assert_eq!(
        (
            usize::from(frame[4]),
            usize::from(frame[5]),
            usize::from(u16::from_le_bytes([frame[6], frame[7]]))
        ),
        (after.s, after.n, after.scroll),
        "after {key:?}"
    );
    let frame_after = model::frame(ui);
    assert_eq!(
        answer == 1,
        frame_before != frame_after,
        "after {key:?}: the answer"
    );
    let (_, rows_after) = mirror.starts();
    walk.log.push(key);
    walk.presses.push(Press {
        label: walk.label.clone(),
        key,
        answer,
        before,
        after,
        rows_before,
        rows_after,
        spent,
        split: rom.last,
        old_rows,
        new_rows: cursor_rows(mirror, after.s, after.n, after.scroll),
        diff: row_mask(&frame_before, &frame_after),
        walk: (old_walk, walked(mirror, after.s, after.n, after.scroll)),
        index: walk.log.len() - 1,
    });
}

/// theorem_real's walk: every node of every statement, with ENTER to unfold a node the fit folded.
fn visit(ui: &mut mcui::Ui, rom: &mut Rom, mirror: &mut Mirror, walk: &mut Walk, both: bool) {
    loop {
        let (statement, node, folded) = {
            let a = at_of(ui);
            (a.s, a.n, a.hidden)
        };
        if folded {
            step(ui, rom, mirror, Key::Enter, walk);
            if both {
                step(ui, rom, mirror, Key::Enter, walk);
                step(ui, rom, mirror, Key::Enter, walk);
            }
        }
        step(ui, rom, mirror, Key::Down, walk);
        if at_of(ui).n != node {
            continue;
        }
        let ended = loop {
            let here = at_of(ui).n;
            if here == 0 {
                break true;
            }
            step(ui, rom, mirror, Key::Right, walk);
            if at_of(ui).n != here {
                break false;
            }
            step(ui, rom, mirror, Key::Up, walk);
        };
        if ended {
            if statement == 0 {
                return;
            }
            step(ui, rom, mirror, Key::Left, walk);
        }
    }
}

pub fn shape(a: At) -> &'static str {
    if a.n == 0 {
        "root"
    } else if a.hidden {
        "hidden"
    } else {
        "shown"
    }
}

pub fn kind_of(p: &Press) -> String {
    let (b, a) = (p.before, p.after);
    if matches!(p.key, Key::Enter | Key::F1) {
        return if p.answer == 1 {
            if a.folded > b.folded {
                "fold"
            } else {
                "unfold"
            }
            .into()
        } else {
            "fold that draws nothing".into()
        };
    }
    let moved = (b.s, b.n) != (a.s, a.n);
    if p.answer == 0 {
        return if moved {
            "stays, the drawn node is the same".into()
        } else {
            "stays, nothing moves".into()
        };
    }
    let how = if b.s != a.s {
        "to the next or previous statement"
    } else {
        match p.key {
            Key::Left | Key::Right => "to a sibling",
            Key::Down => "into a child",
            _ if a.n == 0 => "up to the root",
            _ => "up to the parent",
        }
    };
    if b.scroll == a.scroll {
        format!("cursor only, {how}")
    } else if moved {
        format!("moves and scrolls, {how}")
    } else {
        "scrolls by one, cursor kept".into()
    }
}

pub fn rom_walk(n: usize, rom: &mut Rom, lib: &mcui::data::Lib, both: bool) -> Walk {
    let mut ui = model_at(rom, RING, n);
    rom.open_at(n);
    let mut mirror = Mirror::new(lib, n);
    let mut walk = Walk {
        label: lib.label(n).to_string(),
        ..Walk::default()
    };
    visit(&mut ui, rom, &mut mirror, &mut walk, both);
    walk
}

pub fn stats(v: &[u32]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    let mut v = v.to_vec();
    v.sort_unstable();
    format!("{} / {} / {}", v[0], v[v.len() / 2], v[v.len() - 1])
}

#[test]
#[ignore = "probe: needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn probe_the_kinds_of_theorem_move_over_ring() {
    let mut rom = Rom::open(RING);
    let lib = lib_of(rom.list.built);
    let end = rom.list.pos().len;
    let mut all: Vec<Press> = Vec::new();
    for n in picks(&lib, end) {
        all.extend(rom_walk(n, &mut rom, &lib, false).presses);
    }
    let drew = |p: &&Press| p.answer == 1;
    let moves: Vec<&Press> = all
        .iter()
        .filter(drew)
        .filter(|p| !matches!(p.key, Key::Enter | Key::F1))
        .collect();
    let folds: Vec<&Press> = all
        .iter()
        .filter(drew)
        .filter(|p| matches!(p.key, Key::Enter | Key::F1))
        .collect();
    let over = |v: &[&Press]| v.iter().filter(|p| p.spent > MOVE_BUDGET).count();
    println!(
        "THEOREM moves {} over {}, folds {} over {}, keys pressed {}",
        moves.len(),
        over(&moves),
        folds.len(),
        over(&folds),
        all.len()
    );
    assert_eq!((moves.len(), over(&moves)), (4872, 249));
    assert_eq!((folds.len(), over(&folds)), (322, 134));

    let mut kinds: BTreeMap<String, Vec<&Press>> = BTreeMap::new();
    for p in &all {
        kinds.entry(kind_of(p)).or_default().push(p);
    }
    for (kind, v) in &kinds {
        let pick = |f: fn(&Press) -> u32| v.iter().map(|p| f(p)).collect::<Vec<u32>>();
        println!(
            "KIND {kind}: {} presses, {} over {MOVE_BUDGET}; total {}; key {}; draw {}; blit {}",
            v.len(),
            over(v),
            stats(&pick(|p| p.spent)),
            stats(&pick(|p| p.split.0)),
            stats(&pick(|p| p.split.1)),
            stats(&pick(|p| p.split.2)),
        );
    }
    let cursor_only: Vec<&Press> = moves
        .iter()
        .copied()
        .filter(|p| p.before.scroll == p.after.scroll)
        .collect();
    assert!(!cursor_only.is_empty());
    let mut shapes: BTreeMap<String, Vec<&Press>> = BTreeMap::new();
    let (mut within_mask, mut equal, mut none_old, mut none_new, mut shared) = (0, 0, 0, 0, 0);
    let mut by_rows: BTreeMap<u32, usize> = BTreeMap::new();
    for p in &cursor_only {
        shapes
            .entry(format!("old {} new {}", shape(p.before), shape(p.after)))
            .or_default()
            .push(p);
        let mask = p.old_rows | p.new_rows;
        within_mask += usize::from(p.diff & !mask == 0);
        equal += usize::from(p.diff == mask);
        none_old += usize::from(p.old_rows == 0);
        none_new += usize::from(p.new_rows == 0);
        shared += usize::from(p.old_rows & p.new_rows != 0);
        *by_rows.entry(mask.count_ones()).or_default() += 1;
        assert_eq!(
            p.rows_before, p.rows_after,
            "a cursor move keeps the line count"
        );
        assert_eq!(p.before.folded, p.after.folded, "and the folds");
    }
    println!(
        "CURSOR ONLY {}: diff inside the pieces' rows {within_mask}, equal {equal}, old rows none {none_old}, new rows none {none_new}, old and new share a row {shared}",
        cursor_only.len()
    );
    assert_eq!(
        within_mask,
        cursor_only.len(),
        "every changed row is a row of a piece"
    );
    println!("CURSOR ONLY rows in mask: {by_rows:?}");
    for (shape, v) in &shapes {
        let pick = |f: fn(&Press) -> u32| v.iter().map(|p| f(p)).collect::<Vec<u32>>();
        println!(
            "SHAPE {shape}: {} moves, {} over; total {}; key {}",
            v.len(),
            over(v),
            stats(&pick(|p| p.spent)),
            stats(&pick(|p| p.split.0)),
        );
    }
    for p in all.iter().filter(drew) {
        println!(
            "MOVE {} #{} {:?} | {:?} -> {:?} | rows {} -> {} | spent {} key {} draw {} blit {} | old {:02X} new {:02X} diff {:02X} | walk {:?} | {}",
            p.label,
            p.index,
            p.key,
            p.before,
            p.after,
            p.rows_before,
            p.rows_after,
            p.spent,
            p.split.0,
            p.split.1,
            p.split.2,
            p.old_rows,
            p.new_rows,
            p.diff,
            p.walk,
            kind_of(p)
        );
    }
}

#[test]
#[ignore = "probe: needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn probe_a_fold_and_an_unfold_over_ring() {
    let mut rom = Rom::open(RING);
    let lib = lib_of(rom.list.built);
    let end = rom.list.pos().len;
    let mut all: Vec<Press> = Vec::new();
    for n in picks(&lib, end) {
        all.extend(rom_walk(n, &mut rom, &lib, true).presses);
    }
    let mut kinds: BTreeMap<String, Vec<&Press>> = BTreeMap::new();
    for p in all.iter().filter(|p| matches!(p.key, Key::Enter | Key::F1)) {
        kinds.entry(kind_of(p)).or_default().push(p);
    }
    for (kind, v) in &kinds {
        let pick = |f: fn(&Press) -> u32| v.iter().map(|p| f(p)).collect::<Vec<u32>>();
        let over = v.iter().filter(|p| p.spent > MOVE_BUDGET).count();
        let same = v.iter().filter(|p| p.rows_before == p.rows_after).count();
        let scrolls = v
            .iter()
            .filter(|p| p.before.scroll != p.after.scroll)
            .count();
        println!(
            "FOLD {kind}: {} presses, {over} over {MOVE_BUDGET}, the line count kept {same}, the scroll changed {scrolls}; total {}; key {}; draw {}",
            v.len(),
            stats(&pick(|p| p.spent)),
            stats(&pick(|p| p.split.0)),
            stats(&pick(|p| p.split.1)),
        );
    }
    for (kind, v) in &kinds {
        for p in v {
            println!(
                "FOLDED {kind} {} #{} {:?} | rows {} -> {} | scroll {} -> {} | spent {} key {} draw {} blit {} | diff {:02X}",
                p.label,
                p.index,
                p.key,
                p.rows_before,
                p.rows_after,
                p.before.scroll,
                p.after.scroll,
                p.spent,
                p.split.0,
                p.split.1,
                p.split.2,
                p.diff
            );
        }
    }
    assert_eq!(kinds["unfold"].len(), 2 * 322);
    assert_eq!(kinds["fold"].len(), 322);
}
