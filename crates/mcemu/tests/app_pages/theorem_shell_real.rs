//! The reference ROM through the real shell: real keys from Libraries to a theorem and every key of the
//! screen after it, every frame compared with the model's pixels. These are the keys a person tries
//! on the calculator.

use crate::app::*;
use crate::list_real::{PROP, RING};
use crate::list_rig::*;
use crate::shellrig::*;
use crate::theorem_frames::{find, random_keys};
use crate::theorem_rig::*;
use mcui::Key;
use std::collections::BTreeMap;

/// The keys of the seeded walk on the reference OS, and the assertions a partial check settles.
const WALK: usize = 200;
const CHECKED: usize = 60;

/// The shipped build's list of `stage`, open on the reference OS, with the model beside it.
fn walker(stage: usize) -> Walker {
    let mut list = Lister::on_rom(stage);
    list.open_on_rom();
    let mut walker = Walker::new(list, stage, shipped_staged());
    walker.gap = 600_000;
    walker
}

/// The first assertion of prop, the first stage, the model's facts select.
fn in_prop(lib: &mcui::data::Lib, want: impl Fn(&Facts) -> bool) -> usize {
    (0..779)
        .find(|&i| want(&facts(lib, i)))
        .expect("prop has the assertion the test needs")
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_first_frame_of_each_kind_of_theorem_from_each_stage_of_the_shipped_list_is_the_models() {
    reset_kinds();
    let lib = lib_of(shipped_staged());
    let kinds = [
        (
            "no hypothesis",
            find(&lib, |f| f.hyps == 0 && !f.large && f.rows <= 6).0,
        ),
        (
            "hypotheses",
            find(&lib, |f| {
                f.hyps > 0 && f.hyps < 6 && !f.large && f.rows <= 6
            })
            .0,
        ),
        ("opens folded", find(&lib, |f| f.folded && !f.large).0),
        ("scrolls", find(&lib, |f| f.rows > 6 && !f.large).0),
    ];
    for stage in [PROP, 1, RING] {
        let mut w = walker(stage);
        for (name, n) in kinds {
            assert!(n < 779, "{name}: {n} is in every stage's list");
            w.goto(n);
            w.hold_preview();
            w.open();
            assert_eq!(
                u16::from_le_bytes([w.frame()[2], w.frame()[3]]),
                n as u16,
                "stage {stage}, {name}"
            );
            w.back();
            w.hold_preview();
        }
    }
    assert_theorem_walk(
        "the first frame of each kind of theorem from eac",
        (0, 0, 12),
        489,
        489,
    );
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn every_key_of_the_screen_on_a_scrolling_theorem_draws_the_models_frame_on_the_reference_os() {
    reset_kinds();
    let lib = lib_of(shipped_staged());
    let n = in_prop(&lib, |f| f.hyps >= 3 && f.rows > 6 && !f.large);
    let mut w = walker(PROP);
    w.goto(n);
    w.open();
    let mut changed = BTreeMap::new();
    crate::theorem_frames::run(&mut w, &random_keys(0x7EA1, WALK), &mut changed);
    println!("{changed:?}");
    crate::theorem_floors::assert_floors(
        &changed,
        [
            ("Up", 14, 14),
            ("Down", 14, 30),
            ("Left", 25, 12),
            ("Right", 22, 8),
            ("Enter", 10, 4),
            ("F1", 20, 11),
        ],
    );
    assert_theorem_walk(
        "every key of the screen on a scrolling theorem d",
        (80, 34, 1),
        266,
        152,
    );
}

/// The arrow keys Walker::goto presses from one row to another: Right or Left for each 5 rows and
/// Down or Up for the rest, one frame each. Where the check stopped decides how far the unchecked
/// theorem lies, so the walk's frames follow from the indices it found.
fn keys_to(from: usize, to: usize) -> usize {
    let rows = from.abs_diff(to);
    rows / 5 + rows % 5
}

/// The check is read every 60,000 T-states and stops at the first read with 60 assertions in. With prop's library as
/// built with the candidate order section that is 62 assertions, where main's library gave 61 under the same app.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn a_theorem_opened_after_a_check_of_prop_shows_the_marks_the_check_left() {
    reset_kinds();
    let lib = lib_of(shipped_staged());
    let mut list = Lister::on_rom(PROP);
    let started = std::time::Instant::now();
    let done = list.partial_check(CHECKED);
    println!(
        "the check of {done} assertions of prop took {:?}",
        started.elapsed()
    );
    assert!(
        (CHECKED..779).contains(&done),
        "a partial check: {done} of 779"
    );
    list.open_on_rom();
    let status = list.status.clone();
    let settled = |i: usize| status[i] != mcui::Status::Unchecked;
    let checked_theorem = (0..779)
        .find(|&i| lib.is_theorem(i) && settled(i))
        .expect("a theorem the check settled");
    let checked_axiom = (0..779)
        .find(|&i| !lib.is_theorem(i) && settled(i))
        .expect("an axiom the check settled");
    let unchecked = (0..779)
        .find(|&i| lib.is_theorem(i) && !settled(i))
        .expect("a theorem the check did not reach");
    assert_eq!(done, 62, "the check stopped after 62 assertions");
    assert_eq!(unchecked, 62, "the first assertion the check did not reach");
    let mut w = Walker::new(list, PROP, shipped_staged());
    w.gap = 600_000;
    let mut marks = Vec::new();
    let mut frames = 1;
    let mut cursor = 0;
    for n in [checked_axiom, checked_theorem, unchecked] {
        frames += keys_to(cursor, n) + 2;
        cursor = n;
        w.goto(n);
        w.hold_preview();
        w.open();
        assert_eq!(
            w.var("TV_TABLE"),
            1,
            "assertion {n}: the table is the library's"
        );
        let title = w.model_title();
        marks.push(title[0]);
        w.back();
        w.hold_preview();
    }
    println!(
        "the walk of {frames} frames over rows {checked_axiom}, {checked_theorem}, {unchecked}"
    );
    println!("title marks of the axiom, the checked theorem and the unchecked one: {marks:?}");
    let unchecked_mark = w.list.run.shell.app.label("UI_FONT_CH_3F") as u8;
    assert_ne!(marks[0], unchecked_mark, "the axiom's mark is the check's");
    assert_ne!(
        marks[1], unchecked_mark,
        "the theorem's mark is the check's"
    );
    assert_eq!(
        marks[2], unchecked_mark,
        "a theorem the check did not reach is unchecked"
    );
    assert_theorem_walk(
        "a theorem opened after a check of prop shows the",
        (0, 0, 3),
        frames,
        frames,
    );
}

/// The Try excursion in the middle of the walk draws 7 frames, 5 of them mid-scan, where main's drew 5, 3 of them mid-scan:
/// the 86 candidates of the theorem are found in section order, so the slices that find them and the frames they draw differ.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn fold_unfold_the_soft_keys_and_clear_are_the_models_on_the_reference_os() {
    reset_kinds();
    let lib = lib_of(shipped_staged());
    let n = in_prop(&lib, |f| f.folded && !f.large);
    let mut w = walker(PROP);
    w.goto(n);
    w.open();
    crate::theorem_keys::onto_a_folded_node(&mut w);
    assert!(w.press(ENTER, Key::Enter), "the fold is undone");
    assert!(w.press(F1, Key::F1), "and made again");
    w.excursion();
    assert!(!w.press(F5, Key::F5), "F5 does nothing");
    w.back();
    w.hold_preview();
    assert!(w.key(CLEAR, Key::Clear), "Libraries is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_LIBRARIES);
    assert_walk_checks(
        "fold unfold the soft keys and clear are the mode",
        (7, 2, 2),
        (168, 168, 167),
        154,
    );
}
