//! The Dist screen's row table at its boundary: assertions of exactly 23, 24 and 25 rows, each once with its
//! last row of one pair and once with it as full as the pairs allow. The table the enter writes is the model's
//! row starts, with the entry after the last row only below 24 rows and no byte written past the 24 entries,
//! every key is the model's from every first row, and every scroll reads the pairs the rule says: the
//! entering row's, and for a row from 23 on the pairs of the rows from 23 and the first of the row after.

use crate::app::*;
use crate::dist_every_key::every_key;
use crate::dist_lib::{self, Case, all_pairs, rows_for, variables};
use crate::dist_more::{assert_walk, dist_masks};
use crate::dist_rig::*;
use crate::dist_table::{ENTRIES, entries_of, opened};
use crate::dist_watch::raw_writes;
use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_rig::*;
use mcui::Key;
use std::sync::OnceLock;

/// The assertions: the label, its rows, and whether its last row holds one pair.
pub const EDGES: [(&str, usize, bool); 6] = [
    ("dme23a", 23, true),
    ("dme23b", 23, false),
    ("dme24a", 24, true),
    ("dme24b", 24, false),
    ("dme25a", 25, true),
    ("dme25b", 25, false),
];

/// The pairs of an assertion of `rows` rows: a prefix of every pair of the first 24 variables, the shortest
/// that makes the rows, or the longest.
fn pairs_for(rows: usize, short: bool) -> Vec<(&'static str, &'static str)> {
    let pool = all_pairs(&variables()[..24]);
    let at = |n: usize| rows_for(&pool[..n]).len();
    let first = (1..=pool.len())
        .find(|&n| at(n) == rows)
        .expect("a prefix of the pool has that many rows");
    if short {
        return pool[..first].to_vec();
    }
    let last = (first..=pool.len())
        .take_while(|&n| at(n) == rows)
        .last()
        .unwrap();
    pool[..last].to_vec()
}

pub fn library() -> Vec<u8> {
    let cases: Vec<Case> = EDGES
        .iter()
        .map(|&(label, rows, short)| Case {
            label: label.into(),
            pairs: pairs_for(rows, short),
        })
        .collect();
    crate::fixture::custom(&dist_lib::source(&cases))
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("dist-edge", &library()))
}

/// The pairs of each row of `label` by the model, with the precondition that the rows and the last row's
/// pairs are what the fixture names.
fn rows_of_edge(label: &str, rows: usize, short: bool) -> Vec<usize> {
    let lib = lib_of(built());
    let lens: Vec<usize> = rows_of(&lib, index_of(&lib, label))
        .iter()
        .map(Vec::len)
        .collect();
    assert_eq!(lens.len(), rows, "{label}: rows");
    assert_eq!(
        *lens.last().unwrap() == 1,
        short,
        "{label}: the last row holds one pair or more: {lens:?}"
    );
    lens
}

#[test]
fn the_table_after_the_enter_is_the_models_with_the_entry_after_the_last_row_below_24_rows_only() {
    for &(label, rows, short) in &EDGES {
        let lens = rows_of_edge(label, rows, short);
        let lib = lib_of(built());
        let rows_model = rows_of(&lib, index_of(&lib, label));
        let want = entries_of(&rows_model);
        assert_eq!(want.len(), rows + 1);
        assert_eq!(*want.last().unwrap(), lens.iter().sum::<usize>());
        let (enter, table, mut walker) = opened(built(), label);
        let app = &walker.list.run.shell.app;
        let (first, note) = (app.label("DV_TABLE"), app.label("DV_NOTE"));
        assert_eq!(note, first + 2 * ENTRIES as u16);
        assert_eq!(walker.var16("DV_NPAIRS"), *want.last().unwrap(), "{label}");
        let held = rows.min(ENTRIES);
        let model: Vec<u16> = want[..ENTRIES.min(want.len())]
            .iter()
            .map(|&e| e as u16)
            .collect();
        assert_eq!(
            table, model,
            "{label}: the 24 entries, the 24th the pair count at 23 rows"
        );
        if rows == 23 {
            assert_eq!(
                table[23] as usize, want[23],
                "{label}: entry [23] is the pair count"
            );
        } else {
            assert_eq!(
                table[23] as usize, want[23],
                "{label}: entry 23 is row 23's first pair"
            );
            assert!(
                table[23] as usize != *want.last().unwrap(),
                "{label}: entry 23 is not the pair count"
            );
        }
        let mut seen: Vec<u16> = enter
            .iter()
            .filter(|w| (first..note + 1).contains(&w.1))
            .map(|w| w.1)
            .collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(
            seen,
            (first..first + 2 * ENTRIES as u16).collect::<Vec<_>>(),
            "{label}: the enter wrote the 48 bytes of the 24 entries and no byte at DV_NOTE ({held} rows noted)"
        );
        leave(&mut walker);
    }
}

/// The pairs the draw after a scroll that enters `row` of `lens` takes: the row's own below row 23, from
/// row 23 on the rows from 23 to it and the first pair of the row after it.
fn taken(lens: &[usize], row: usize) -> usize {
    if row < 23 {
        return lens[row];
    }
    lens[23..=row].iter().sum::<usize>() + usize::from(row + 1 < lens.len())
}

/// One scroll, the draw watched: the pairs it took from the reader, from the writes of dist_next to DV_IDA.
fn scroll(walker: &mut Walker, label: &str, down: bool) -> usize {
    let (scan, key) = if down {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    };
    walker.list.run.press(scan);
    raw_writes(walker, "dist_key");
    let (writes, ..) = raw_writes(walker, "dist_draw");
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(key);
    walker.list.log.push(key);
    let want = walker.list.shown();
    walker
        .list
        .run
        .shell
        .check_frame(label, Some(&want), Mask::Exact(0x7E));
    let ida = walker.list.run.shell.app.label("DV_IDA");
    writes.iter().filter(|w| w.addr == ida).count()
}

#[test]
fn every_scroll_takes_the_pairs_the_rule_says_with_the_frame_the_models() {
    crate::frame_rig::reset_mask_counts();
    let (mut moves, mut opens) = (0, 0);
    let mut entered = Vec::new();
    for &(label, rows, short) in &EDGES {
        let lens = rows_of_edge(label, rows, short);
        let last = rows - 6;
        let mut walker = dist_of(built(), label);
        opens += 1;
        for before in 0..last {
            let row = before + 6;
            let got = scroll(&mut walker, label, true);
            assert_eq!(got, taken(&lens, row), "{label}: down into row {row}");
            moves += 1;
            if row >= 21 {
                entered.push((rows, "down", row, row + 1 < rows));
            }
        }
        for before in (1..=last).rev() {
            let row = before - 1;
            let got = scroll(&mut walker, label, false);
            assert_eq!(got, taken(&lens, row), "{label}: up into row {row}");
            moves += 1;
            assert!(
                row < 21,
                "{label}: no up scroll of this assertion enters row 21 or later"
            );
        }
        leave(&mut walker);
    }
    assert_eq!(
        entered,
        [
            (23, "down", 21, true),
            (23, "down", 22, false),
            (23, "down", 21, true),
            (23, "down", 22, false),
            (24, "down", 21, true),
            (24, "down", 22, true),
            (24, "down", 23, false),
            (24, "down", 21, true),
            (24, "down", 22, true),
            (24, "down", 23, false),
            (25, "down", 21, true),
            (25, "down", 22, true),
            (25, "down", 23, true),
            (25, "down", 24, false),
            (25, "down", 21, true),
            (25, "down", 22, true),
            (25, "down", 23, true),
            (25, "down", 24, false),
        ],
        "the entering rows from 21 on, and whether the row after is there"
    );
    println!("edges: {moves} scrolls");
    assert_eq!(opens, 6);
    assert_eq!(
        crate::frame_rig::mask_counts_of(KIND_DIST),
        dist_masks(moves, opens),
        "the Dist frames by mask: a scroll each way is partial, the opens are full"
    );
}

#[test]
fn every_key_from_every_first_row_is_the_models_at_23_24_and_25_rows() {
    crate::frame_rig::reset_mask_counts();
    let (mut partial, mut full) = (0, 0);
    for &(label, rows, short) in &EDGES {
        rows_of_edge(label, rows, short);
        let last = rows - 6;
        let walked = every_key(built(), label, rows);
        assert_eq!(
            walked.partial,
            2 * last + last * (last + 1) / 2,
            "{label}: a move each way from each first row, and the first rows by keys for CLEAR"
        );
        assert_eq!(
            walked.full,
            1 + last + 1,
            "{label}: the open and one a CLEAR's open"
        );
        partial += walked.partial;
        full += walked.full;
    }
    assert_walk("23, 24 and 25 rows", partial, full);
}
