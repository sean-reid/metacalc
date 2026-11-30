//! A library of assertions built row by row for the Dist screen's scroll: filler rows of one pair each above
//! and below a row of a chosen shape, so that a scroll enters that row from either side, and the helpers the
//! scroll tests share.

use crate::app::*;
use crate::dist_lib::{Case, EXTRA, all_pairs, block, exact_row, rows_for};
use crate::dist_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use mcui::Key;
use std::sync::OnceLock;

type Pair = (&'static str, &'static str);

/// Variables 41 columns wide: any two make a pair of 86, which fits a row and leaves no room for the
/// smallest pair after it.
pub const FILL_A: [&str; 5] = ["WWWWWWW", "WWWWWWM", "WWWWWWm", "WWWWWWw", "WWWWWWN"];
pub const FILL_B: [&str; 5] = ["WWWWWMW", "WWWWWMM", "WWWWWMm", "WWWWWMw", "WWWWWMN"];
/// Tokens one column wide, which make pairs of 6.
pub const THIN: [&str; 5] = ["!", "'", ".", "i", ":"];
/// The filler rows above the row of a shape, and the first of the shape's rows.
pub const ABOVE: usize = 6;

pub const FIVE: &str = "dmfive";
pub const ONE_PAIR: &str = "dmone";
pub const FULL_ROW: &str = "dmfull";
pub const EXACT: &str = "dmexact";
pub const OVER: &str = "dmover";
pub const TEN: &str = "dmten";
pub const LONG_FIRST_127: &str = "dmlfa";
pub const LONG_FIRST_128: &str = "dmlfb";
pub const LONG_SECOND_127: &str = "dmlsa";
pub const LONG_SECOND_128: &str = "dmlsb";

pub fn long_a() -> &'static str {
    static NAME: OnceLock<&'static str> = OnceLock::new();
    NAME.get_or_init(|| Box::leak("i".repeat(127).into_boxed_str()))
}

pub fn long_b() -> &'static str {
    static NAME: OnceLock<&'static str> = OnceLock::new();
    NAME.get_or_init(|| Box::leak("i".repeat(128).into_boxed_str()))
}

/// The variables of the shapes: the first 14 of the other tests' extra names.
fn shape_names() -> Vec<&'static str> {
    EXTRA[..14].to_vec()
}

/// The pairs of the shapes' row, ordered as the packer sorts a list.
pub fn pool() -> Vec<Pair> {
    all_pairs(&shape_names())
}

/// The shape row's pairs for each shape.
pub fn shape(label: &str) -> Vec<Pair> {
    let pool = pool();
    match label {
        FIVE => Vec::new(),
        ONE_PAIR => vec![pool[0]],
        FULL_ROW => {
            let mut row = Vec::new();
            for &p in &pool {
                row.push(p);
                if rows_for(&row).len() == 2 {
                    row.pop();
                    break;
                }
            }
            row
        }
        EXACT => exact_row(&pool, 94, 5).expect("pairs that end a row on column 94"),
        OVER => exact_row(&pool, 95, 5).expect("pairs one column past a row"),
        TEN => all_pairs(&THIN),
        _ => panic!("no shape {label}"),
    }
}

/// The pairs of a long token's assertion: the one pair, with the long variable first or second.
pub fn long_pair(label: &str) -> Pair {
    match label {
        LONG_FIRST_127 => (long_a(), "b"),
        LONG_FIRST_128 => (long_b(), "b"),
        LONG_SECOND_127 => ("a", long_a()),
        LONG_SECOND_128 => ("a", long_b()),
        _ => panic!("no long pair {label}"),
    }
}

fn fill(names: &[&'static str]) -> Vec<Pair> {
    all_pairs(names)[..ABOVE].to_vec()
}

/// An assertion: six filler rows, the shape's pairs, six filler rows.
fn surrounded(label: &str, middle: Vec<Pair>) -> Case {
    let mut pairs = fill(&FILL_A);
    pairs.extend(middle);
    pairs.extend(fill(&FILL_B));
    Case {
        label: label.into(),
        pairs,
    }
}

pub fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    for label in [ONE_PAIR, FULL_ROW, EXACT, OVER, TEN] {
        out.push(surrounded(label, shape(label)));
    }
    for label in [
        LONG_FIRST_127,
        LONG_FIRST_128,
        LONG_SECOND_127,
        LONG_SECOND_128,
    ] {
        out.push(surrounded(label, vec![long_pair(label)]));
    }
    let pool = pool();
    let mut five = Vec::new();
    for &p in &pool {
        five.push(p);
        if rows_for(&five).len() == 6 {
            five.pop();
            break;
        }
    }
    out.push(Case {
        label: FIVE.into(),
        pairs: five,
    });
    out
}

/// The variables in declaration order: the filler above, the shapes', the long tokens' and the thin ones,
/// then the filler below, so that a list sorted by id is the filler above, the shape and the filler below.
fn variables() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = FILL_A.to_vec();
    all.extend(shape_names());
    all.extend(["a", long_a(), long_b(), "b"]);
    all.extend(THIN);
    all.extend(FILL_B);
    all
}

pub fn library() -> Vec<u8> {
    let names = variables();
    let mut src = format!("$v {} $.\n", names.join(" "));
    for (i, v) in names.iter().enumerate() {
        src += &format!("dmf{i} $f wff {v} $.\n");
    }
    for case in cases() {
        src += &block(&case, 0);
    }
    crate::fixture::custom(&src)
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("dist-more", &library()))
}

/// The Dist screen of `label` scrolled down to first row `top`, every frame checked.
pub fn scrolled_to(built: &'static Built, label: &str, top: usize) -> Walker {
    let mut walker = dist_of(built, label);
    for step in 1..=top {
        assert!(press(&mut walker, DOWN, Key::Down), "Down to {step}");
    }
    assert_eq!(model_top(&walker), top);
    walker
}

/// A frame of this thread's counts by the mask the blit sent, for the Dist screen.
pub fn dist_masks(partial: usize, full: usize) -> std::collections::BTreeMap<u8, usize> {
    let mut want = std::collections::BTreeMap::new();
    if partial > 0 {
        want.insert(0x7E, partial);
    }
    if full > 0 {
        want.insert(0xFF, full);
    }
    want
}

/// Asserts the frames of the Dist screen counted since the last reset are `partial` of 7Eh and `full` of
/// FFh, and that every frame of the thread, the theorem screen's included, had a model pair before and
/// after it and a forced full draw.
#[track_caller]
pub fn assert_walk(what: &str, partial: usize, full: usize) {
    assert_eq!(
        crate::frame_rig::mask_counts_of(KIND_DIST),
        dist_masks(partial, full),
        "{what}: frames of the Dist screen by mask"
    );
    let all = crate::frame_rig::thread_counts();
    println!("{what}: {all:?}");
    assert!(
        all.frames >= partial + full,
        "{what}: the theorem screen's frames too"
    );
    assert_eq!(
        all.forced, all.frames,
        "{what}: every frame had a forced full draw"
    );
    assert_eq!(
        all.bounded, all.frames,
        "{what}: every frame had a model pair"
    );
}

/// The width of the line of pair widths `row`.
pub fn line(row: &[usize]) -> usize {
    row.iter().sum::<usize>() + 3 * (row.len() - 1)
}

/// The model's library and its rows for `label`.
pub fn layout_of(label: &str) -> (mcui::data::Lib, Vec<Vec<usize>>) {
    let lib = lib_of(built());
    let rows = rows_of(&lib, index_of(&lib, label));
    (lib, rows)
}

/// The thread's counts after walks that armed `armed` refusals, each reached before its frame was checked,
/// so that the forced draw is off for that one frame and no other, and `unpaired` frames the test declared
/// no model pair for: the Dist screen's frames were `partial` of 7Eh and `full` of FFh.
#[track_caller]
pub fn assert_refused(what: &str, (armed, unpaired): (usize, usize), partial: usize, full: usize) {
    assert_eq!(
        crate::frame_rig::mask_counts_of(KIND_DIST),
        dist_masks(partial, full),
        "{what}: frames of the Dist screen by mask"
    );
    let all = crate::frame_rig::thread_counts();
    println!("{what}: {all:?}");
    assert_eq!(
        all.frames - all.forced,
        armed,
        "{what}: the forced draw is off for the frame each refusal decided and no other"
    );
    assert_eq!(
        all.frames - all.bounded,
        unpaired,
        "{what}: the model pair is missing for the frames the test declared none for"
    );
}
