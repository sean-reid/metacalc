//! The Dist screen of the shipped assertion with the most rows in pred and in ring, through the reference OS:
//! every key, and the frames by kind. prop has no pair, so it has no screen. No shipped screen scrolls, so
//! every frame of it is full and UP and DOWN stay.

use crate::app::*;
use crate::dist_more::dist_masks;
use crate::dist_rig::*;
use crate::dist_screens::{IGNORED, ignores};
use crate::list_real::{PROP, RING};
use crate::list_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use mcui::Key;

const PRED: usize = 1;

/// The shipped build's list of `stage`, open on the reference OS, with the model beside it.
fn walker(stage: usize) -> Walker {
    let mut list = Lister::on_rom(stage);
    list.open_on_rom();
    let mut walker = Walker::new(list, stage, shipped_staged());
    walker.gap = 600_000;
    walker.mirrored = false;
    walker
}

/// The assertion of the stage's own range with the most rows, and its rows: the first of them when several tie.
fn widest(lib: &mcui::data::Lib, from: usize, to: usize) -> (usize, usize) {
    let mut best = (from, rows_of(lib, from).len());
    for n in from + 1..to {
        let rows = rows_of(lib, n).len();
        if rows > best.1 {
            best = (n, rows);
        }
    }
    best
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_the_widest_dist_screen_of_pred_and_of_ring_is_the_models_and_no_key_scrolls_it()
 {
    crate::frame_rig::reset_mask_counts();
    let built = shipped_staged();
    let lib = lib_of(built);
    let ends: Vec<usize> = built.stages.iter().map(|s| s.end).collect();
    assert_eq!(ends.len(), 3, "prop, pred and ring");
    assert!(ends[PROP] < ends[PRED] && ends[PRED] < ends[RING]);
    let with_pairs =
        |from: usize, to: usize| (from..to).filter(|&n| !lib.dist(n).is_empty()).count();
    assert_eq!(
        with_pairs(0, ends[PROP]),
        0,
        "prop has no assertion with a pair"
    );
    assert!(with_pairs(ends[PROP], ends[PRED]) > 0, "pred has some");
    assert!(with_pairs(ends[PRED], ends[RING]) > 0, "ring has some");
    let mut opened = 0;
    for (stage, name, from, to) in [
        (PRED, "pred", ends[0], ends[1]),
        (RING, "ring", ends[1], ends[2]),
    ] {
        let (n, rows) = widest(&lib, from, to);
        let pairs = lib.dist(n).len();
        println!(
            "ROM shell: {name}: {} has {pairs} pairs over {rows} rows, the most of its {} assertions",
            lib.label(n),
            to - from
        );
        assert!(
            rows > 0 && rows <= 6,
            "{name}: {rows} rows fit the screen: nothing scrolls"
        );
        assert!(
            (from..to).all(|m| rows_of(&lib, m).len() <= rows),
            "{name}: none has more"
        );
        let mut w = walker(stage);
        w.goto(n);
        w.hold_preview();
        w.open();
        open_dist(&mut w);
        opened += 1;
        assert_eq!(app_rows(&mut w), rows, "{name}");
        assert_eq!(
            ignores(&mut w),
            IGNORED.len(),
            "{name}: every key that stays"
        );
        for (scan, key) in [(DOWN, Key::Down), (UP, Key::Up)] {
            assert!(!press(&mut w, scan, key), "{name}: {scan:02X} stays");
        }
        assert_eq!(model_top(&w), 0, "{name}: the first row never moved");
        assert_eq!(
            w.var("scr_patch"),
            0,
            "{name}: no scroll asked for a partial draw"
        );
        leave(&mut w);
    }
    assert_eq!(opened, 2);
    assert_eq!(
        crate::frame_rig::mask_counts_of(KIND_DIST),
        dist_masks(0, opened),
        "the Dist frames by mask: each screen's own, full"
    );
    let all = crate::frame_rig::thread_counts();
    println!("ROM shell, the widest Dist screens: {all:?}");
    assert_eq!(all.forced, all.frames, "every frame had a forced full draw");
    assert_eq!(all.bounded, all.frames, "and a model pair");
}
