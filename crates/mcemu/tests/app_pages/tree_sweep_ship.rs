//! The Tree view's sweep (tree_sweep.rs) over the shipped libraries of `MC_LIBRARIES`. Every theorem the Try screen opens on, or a
//! sample of them, is replayed by the keys of a user, and at each goal the proof lands on the view is opened and every frame to the
//! settled one is the model's. At every third step of prop and pred and every fifth of ring, and at the last step of every proof,
//! the cursor also goes to open goals and Go lands on each, then back to the goal the step is taken on; at every sixth (ring: tenth)
//! step and the last the cursor first goes by pages over the whole tree, so every row is in a compared window. A goal is visited
//! the same on both OSes, so the counts are one set; the reference OS gets the sparser sample, which is as much as fits the cap.
//!
//! Ring's sample is every 8th theorem on the stub OS and every 32nd on the reference OS, and in both the largest trees: isring cut
//! after step 54 (the ellipsis row), tfrlem5, dfrecs3, rnglz (96 goals), addrid, ringnegl and mul02lem1. Prop and pred are whole on
//! the stub OS, every 2nd and every 5th theorem on the reference OS.

use crate::sweep_rig::Sweep;
use crate::tree_sweep::*;
use crate::try_proofs::plans;
use std::time::Instant;

const WALK: Walk = Walk {
    every: 3,
    goals: 4,
    tour: 6,
};
const RING_WALK: Walk = Walk {
    every: 5,
    goals: 4,
    tour: 10,
};
const BIG: &[(&str, Option<usize>)] = &[
    ("isring", Some(54)),
    ("tfrlem5", None),
    ("dfrecs3", None),
    ("rnglz", None),
    ("addrid", None),
    ("ringnegl", None),
    ("mul02lem1", None),
];

/// What a sweep must have done. The counts are exact, the rows of the biggest tree and the four totals over every tree opened
/// among them; each category in `floors` is present at least that often, a little under the count measured; a category not named
/// is absent from the library, and is asserted to be.
struct Want {
    theorems: usize,
    steps: usize,
    views: usize,
    gos: usize,
    biggest: usize,
    /// The rows of all the trees opened, those deeper than the eighth level, the ellipsis rows and those with an unknown.
    trees: [usize; 4],
    floors: &'static [(&'static str, usize)],
}

const CATEGORIES: [&str; 11] = [
    "rows",
    "open",
    "done",
    "partial",
    "deep",
    "ellipsis",
    "unknown_rows",
    "arrows",
    "scrolls",
    "pages",
    "unknown_landings",
];

fn count(seen: &Seen, category: &str) -> usize {
    match category {
        "rows" => seen.rows,
        "open" => seen.open,
        "done" => seen.done,
        "partial" => seen.partial,
        "deep" => seen.deep,
        "ellipsis" => seen.ellipsis,
        "unknown_rows" => seen.unknown_rows,
        "arrows" => seen.arrows,
        "scrolls" => seen.scrolls,
        "pages" => seen.pages,
        "unknown_landings" => seen.unknown_landings,
        other => panic!("no category {other}"),
    }
}

fn play(name: &'static str, real: bool, rule: &Sample, walk: &Walk, want: &Want) {
    let library = Sweep::shipped(name);
    let all = plans(&library, 0..100_000);
    let total = all.len();
    let picked = sample(all, rule);
    let start = Instant::now();
    let seen = sweep(&library, real, &picked, walk);
    println!(
        "{name} ({}): {} of {total} theorems, {seen:?}, {:?}",
        if real { "reference OS" } else { "stub OS" },
        picked.len(),
        start.elapsed()
    );
    assert_eq!(
        (seen.theorems, seen.steps, seen.views, seen.gos),
        (want.theorems, want.steps, want.views, want.gos),
        "{name}: theorems, steps, views, Gos"
    );
    assert_eq!(
        seen.theorems,
        picked.len(),
        "{name}: every theorem was played"
    );
    for category in CATEGORIES {
        let got = count(&seen, category);
        match want.floors.iter().find(|f| f.0 == category) {
            Some(&(_, floor)) => {
                assert!(floor > 0, "{name}: {category} is named, so it is present");
                assert!(got >= floor, "{name}: {category} {got} is under {floor}");
            }
            None => assert_eq!(got, 0, "{name}: {category} is absent from the library"),
        }
    }
    assert_eq!(
        seen.biggest, want.biggest,
        "{name}: the biggest tree opened"
    );
    assert_eq!(
        [
            seen.tree_rows,
            seen.tree_deep,
            seen.tree_ellipsis,
            seen.tree_unknown
        ],
        want.trees,
        "{name}: rows, rows deeper than 8, ellipsis rows and rows with an unknown over every tree opened"
    );
}

const PROP: [Want; 2] = [
    Want {
        theorems: 756,
        steps: 2474,
        views: 2638,
        gos: 1814,
        biggest: 14,
        trees: [8232, 0, 0, 2502],
        floors: &[
            ("rows", 14_800),
            ("open", 6_000),
            ("done", 3_800),
            ("partial", 4_900),
            ("unknown_rows", 3_300),
            ("arrows", 1_900),
            ("scrolls", 140),
            ("pages", 1),
            ("unknown_landings", 230),
        ],
    },
    Want {
        theorems: 382,
        steps: 1258,
        views: 1343,
        gos: 921,
        biggest: 14,
        trees: [4286, 0, 0, 1324],
        floors: &[
            ("rows", 7_600),
            ("open", 3_100),
            ("done", 2_000),
            ("partial", 2_500),
            ("unknown_rows", 1_750),
            ("arrows", 990),
            ("scrolls", 85),
            ("pages", 1),
            ("unknown_landings", 120),
        ],
    },
];

const PRED: [Want; 2] = [
    Want {
        theorems: 1125,
        steps: 4123,
        views: 4576,
        gos: 3028,
        biggest: 50,
        trees: [20123, 518, 0, 8515],
        floors: &[
            ("rows", 30_900),
            ("open", 11_600),
            ("done", 9_100),
            ("partial", 10_000),
            ("deep", 400),
            ("unknown_rows", 10_800),
            ("arrows", 3_600),
            ("scrolls", 790),
            ("pages", 135),
            ("unknown_landings", 670),
        ],
    },
    Want {
        theorems: 231,
        steps: 961,
        views: 1119,
        gos: 722,
        biggest: 50,
        trees: [7680, 518, 0, 3995],
        floors: &[
            ("rows", 9_100),
            ("open", 3_100),
            ("done", 3_050),
            ("partial", 2_950),
            ("deep", 400),
            ("unknown_rows", 4_100),
            ("arrows", 1_030),
            ("scrolls", 390),
            ("pages", 125),
            ("unknown_landings", 215),
        ],
    },
];

const RING: [Want; 2] = [
    Want {
        theorems: 388,
        steps: 3002,
        views: 3827,
        gos: 1936,
        biggest: 96,
        trees: [74040, 14118, 3, 39108],
        floors: &[
            ("rows", 48_800),
            ("open", 14_600),
            ("done", 20_400),
            ("partial", 13_600),
            ("deep", 9_200),
            ("ellipsis", 1),
            ("unknown_rows", 29_200),
            ("arrows", 5_300),
            ("scrolls", 3_800),
            ("pages", 1_700),
            ("unknown_landings", 1_000),
        ],
    },
    Want {
        theorems: 103,
        steps: 1133,
        views: 1596,
        gos: 823,
        biggest: 96,
        trees: [46265, 8420, 3, 21176],
        floors: &[
            ("rows", 25_000),
            ("open", 7_800),
            ("done", 11_100),
            ("partial", 6_000),
            ("deep", 5_200),
            ("ellipsis", 1),
            ("unknown_rows", 14_700),
            ("arrows", 2_850),
            ("scrolls", 2_250),
            ("pages", 1_150),
            ("unknown_landings", 490),
        ],
    },
];

fn prop(real: bool) {
    let rule = Sample {
        every: if real { 2 } else { 1 },
        longest: if real { 4 } else { 0 },
        named: &[],
    };
    play("prop", real, &rule, &WALK, &PROP[usize::from(real)]);
}

fn pred(real: bool) {
    let rule = Sample {
        every: if real { 5 } else { 1 },
        longest: if real { 6 } else { 0 },
        named: &[],
    };
    play("pred", real, &rule, &WALK, &PRED[usize::from(real)]);
}

fn ring(real: bool) {
    let rule = Sample {
        every: if real { 32 } else { 8 },
        longest: 0,
        named: BIG,
    };
    play("ring", real, &rule, &RING_WALK, &RING[usize::from(real)]);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_tree_stub() {
    prop(false);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_tree_real() {
    prop(true);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_tree_stub() {
    pred(false);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_tree_real() {
    pred(true);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_tree_stub() {
    ring(false);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_tree_real() {
    ring(true);
}
