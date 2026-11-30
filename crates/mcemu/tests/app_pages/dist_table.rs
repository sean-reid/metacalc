//! The Dist screen's row table at its end: the 24 entries the enter notes, the entry after the last row when
//! there are fewer than 24, no byte written past the note, and scrolls whose entering row is the last the
//! table holds, the first past it and the ones after, down and up, and out to the far end of 276 rows.

use crate::app::*;
use crate::dist_lib::{self, ALL, SCROLL, SEVEN, SIX};
use crate::dist_more::*;
use crate::dist_real::DistRom;
use crate::dist_rig::*;
use crate::dist_rows::{self, ROWS};
use crate::dist_watch::{names, set, watched};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use mcui::Key;

pub const ENTRIES: usize = 24;

/// The pairs before each row of the model's layout, then the pair count: the table's entries.
pub fn entries_of(rows: &[Vec<usize>]) -> Vec<usize> {
    let mut at = 0;
    let mut out: Vec<usize> = rows
        .iter()
        .map(|r| {
            at += r.len();
            at - r.len()
        })
        .collect();
    out.push(at);
    out
}

/// F2 on the theorem screen of `label` with the enter and the draw watched: the writes of the enter, the
/// table as the machine holds it, and the first row's frame left as the model's.
pub fn opened(built: &'static Built, label: &str) -> (Vec<(String, u16, bool)>, Vec<u16>, Walker) {
    let n = index_of(&lib_of(built), label);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker.list.run.press(F2);
    watched(&mut walker, "theorem_key");
    let text = walker.list.run.shell.app.label("APP_TEXT");
    let size = usize::from(walker.list.run.shell.app.label("APP_TEXT_SIZE"));
    walker.list.run.m().load_ram(text, &vec![0xA5; size]);
    let enter = watched(&mut walker, "dist_enter");
    let table = {
        let app = &walker.list.run.shell.app;
        let at = app.label("DV_TABLE");
        let ret = walker.list.run.peek(at, 2 * ENTRIES);
        ret.chunks(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect()
    };
    watched(&mut walker, "dist_draw");
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::F2);
    walker.list.log.push(Key::F2);
    (enter, table, walker)
}

#[test]
fn the_table_after_the_enter_is_the_models_row_starts_and_one_entry_past_the_last_row() {
    let dist = dist_lib::built();
    let more = built();
    let mut fewer = 0;
    let mut more_rows = 0;
    for (built, label) in [
        (dist, SIX),
        (dist, SEVEN),
        (dist, SCROLL),
        (more, FIVE),
        (more, ONE_PAIR),
        (more, TEN),
        (dist, ALL),
    ] {
        let lib = lib_of(built);
        let rows = rows_of(&lib, index_of(&lib, label));
        let want = entries_of(&rows);
        let (enter, table, mut walker) = opened(built, label);
        let note = walker.list.run.shell.app.label("DV_NOTE");
        let end = walker.list.run.shell.app.label("DV_END");
        let first = walker.list.run.shell.app.label("DV_TABLE");
        assert_eq!(end, note + 1, "{label}: the note ends the table's room");
        assert_eq!(
            note,
            first + 2 * ENTRIES as u16,
            "{label}: the note follows 24 entries"
        );
        let pairs = walker.var16("DV_NPAIRS");
        assert_eq!(
            pairs,
            *want.last().unwrap(),
            "{label}: the model's pair count"
        );
        let held = rows.len().min(ENTRIES - 1) + 1;
        let model: Vec<u16> = want[..held.min(want.len())]
            .iter()
            .map(|&e| e as u16)
            .collect();
        if rows.len() < ENTRIES {
            fewer += 1;
            assert_eq!(
                table[..=rows.len()],
                model[..],
                "{label}: entries 0 to [rows]"
            );
            assert_eq!(
                table[rows.len()] as usize,
                pairs,
                "{label}: entry [rows] is the pair count"
            );
            assert!(
                table[rows.len() + 1..].iter().all(|&e| e == 0xA5A5),
                "{label}: no entry after [rows] is written: {table:04X?}"
            );
        } else {
            more_rows += 1;
            assert_eq!(table[..], model[..ENTRIES], "{label}: the 24 entries");
        }
        assert!(
            table[..held.min(ENTRIES)].iter().all(|&e| e <= 230),
            "{label}: 23 rows of at most 10 pairs come before an entry: {table:?}"
        );
        let mut seen: Vec<u16> = enter
            .iter()
            .filter(|w| (first..end).contains(&w.1))
            .map(|w| w.1)
            .collect();
        seen.sort_unstable();
        seen.dedup();
        let wrote = 2 * held.min(ENTRIES);
        assert_eq!(
            seen.len(),
            wrote,
            "{label}: the enter wrote {wrote} bytes of the table"
        );
        assert!(
            enter.iter().all(|w| w.0 != "APP_TEXT" || w.1 < note),
            "{label}: no byte at or past the note is written by the enter"
        );
        assert_eq!(
            names(&enter),
            set(&["APP_TEXT", "FM_SCRATCH", "FAR_VARS", "LIB_STATE"]),
            "{label}: regions"
        );
        leave(&mut walker);
    }
    assert_eq!((fewer, more_rows), (6, 1));
}

/// The entering row of a scroll from first row `top`, down or up.
fn entering(top: usize, down: bool) -> usize {
    if down { top + 5 } else { top }
}

#[test]
fn scrolls_whose_entering_row_is_22_23_24_and_25_are_the_models_down_and_up() {
    crate::frame_rig::reset_mask_counts();
    let built = dist_lib::built();
    let (mut partial, mut full) = (0, 0);
    for row in [22usize, 23, 24, 25] {
        for down in [true, false] {
            let before = if down { row - 5 - 1 } else { row + 1 };
            let mut walker = scrolled_to(built, ALL, before);
            let moved = if down {
                press(&mut walker, DOWN, Key::Down)
            } else {
                press(&mut walker, UP, Key::Up)
            };
            assert!(moved);
            let after = model_top(&walker);
            assert_eq!(entering(after, down), row, "row {row}, down {down}");
            leave(&mut walker);
            partial += before + 1;
            full += 1;
        }
    }
    assert_walk("the table's end", partial, full);
}

#[test]
fn a_walk_to_the_far_end_of_276_rows_and_back_is_the_models_with_a_partial_frame_each() {
    crate::frame_rig::reset_mask_counts();
    let built = dist_rows::built();
    let lib = lib_of(built);
    let rows = rows_of(&lib, index_of(&lib, ROWS)).len();
    assert_eq!(rows, 276);
    let last = last_of(rows);
    let mut walker = dist_of(built, ROWS);
    for step in 1..=last {
        assert!(press(&mut walker, DOWN, Key::Down), "Down {step}");
    }
    assert_eq!(model_top(&walker), last);
    assert!(!press(&mut walker, DOWN, Key::Down), "the end");
    for step in (0..last).rev() {
        assert!(press(&mut walker, UP, Key::Up), "Up to {step}");
    }
    assert!(!press(&mut walker, UP, Key::Up), "the start");
    leave(&mut walker);
    assert_walk("the far end", 2 * last, 1);
}

const KEY_UP: u8 = 1;
const KEY_DOWN: u8 = 2;

/// Down from the first row that enters row 22, 23, 24 and 25 of 47 rows, up into row 24, and down into row
/// 23 and into the last row of 276, on the reference OS, in T-states with the frame.
const COSTS: [(&str, u32); 7] = [
    ("Down into row 22", 189_284),
    ("Down into row 23", 199_648),
    ("Down into row 24", 281_311),
    ("Down into row 25", 349_248),
    ("Up into row 24", 280_769),
    ("Down into row 23 of 276", 117_268),
    ("Down into row 275 of 276", 3_929_710),
];

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_the_scrolls_at_and_past_the_tables_end_are_pinned() {
    let mut got = Vec::new();
    let mut dist = DistRom::new(dist_lib::built(), 0);
    let lib = lib_of(dist_lib::built());
    let n = index_of(&lib, ALL);
    dist.open(n);
    for (name, code, from) in [
        ("Down into row 22", KEY_DOWN, 16),
        ("Down into row 23", KEY_DOWN, 17),
        ("Down into row 24", KEY_DOWN, 18),
        ("Down into row 25", KEY_DOWN, 19),
        ("Up into row 24", KEY_UP, 25),
    ] {
        dist.show_row(from);
        dist.redraw();
        let (answer, cost) = dist.press(code);
        assert_eq!(answer, 1, "{name}");
        got.push((name, cost.key + cost.draw + cost.blit));
    }
    let mut far = DistRom::new(dist_rows::built(), 0);
    let lib = lib_of(dist_rows::built());
    let n = index_of(&lib, ROWS);
    far.open(n);
    far.show_row(17);
    far.redraw();
    let (answer, cost) = far.press(KEY_DOWN);
    assert_eq!(answer, 1);
    got.push(("Down into row 23 of 276", cost.key + cost.draw + cost.blit));
    let last = last_of(276);
    far.show_row(last - 1);
    far.redraw();
    let (answer, cost) = far.press(KEY_DOWN);
    assert_eq!(answer, 1);
    got.push(("Down into row 275 of 276", cost.key + cost.draw + cost.blit));
    for (name, total) in &got {
        println!(
            "ROM, {name}: {total} T-states ({:.1} ms)",
            f64::from(*total) / 6000.0
        );
    }
    for ((name, total), (want, pinned)) in got.iter().zip(COSTS) {
        assert_eq!(*name, want);
        assert!(*total > 100_000, "{name}: the row is drawn");
        within(name, *total, pinned);
    }
}
