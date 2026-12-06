//! The shots of the sample against the host model, pixel for pixel, and what makes a run repeat.

use crate::built;
use crate::model;
use crate::pic::{self, HEIGHT, WIDTH};
use crate::rig::*;
use std::path::Path;
use std::sync::OnceLock;

type Files = Vec<(String, Vec<u8>)>;

const SCALE: usize = 4;
/// The candidates the Try screen has drawn when scr_idle has been entered three times since F4.
const FILLED: usize = 2;
/// The pixel rows of the title and of the third candidate row.
const TITLE: std::ops::Range<usize> = 1..8;
const THIRD: std::ops::Range<usize> = 41..48;

fn sample_text() -> String {
    std::fs::read_to_string(Path::new(SAMPLE)).unwrap()
}

/// The sample run on prop under `name`: the PNGs it wrote, by file name.
fn run_sample(name: &str) -> Files {
    let app = install(&format!("{name}-app"), built::shipped("prop"));
    let ran = run_script(name, &sample_text(), &app, &[], false);
    assert_eq!(ran.out.code, 0, "{}", ran.out.stderr);
    ran.after.expect("the output directory is there")
}

fn first_run() -> &'static Files {
    static RUN: OnceLock<Files> = OnceLock::new();
    RUN.get_or_init(|| run_sample("oracle"))
}

fn png<'a>(files: &'a Files, name: &str) -> &'a [u8] {
    &files
        .iter()
        .find(|(n, _)| *n == format!("{name}.png"))
        .unwrap_or_else(|| panic!("no {name}.png"))
        .1
}

/// The pixel rows where `a` and `b` differ.
fn differing_rows(a: &[bool], b: &[bool]) -> Vec<usize> {
    assert_eq!((a.len(), b.len()), (WIDTH * HEIGHT, WIDTH * HEIGHT));
    (0..HEIGHT)
        .filter(|&y| a[y * WIDTH..(y + 1) * WIDTH] != b[y * WIDTH..(y + 1) * WIDTH])
        .collect()
}

fn drawn(what: &str, got: &[bool], want: &[bool]) {
    let rows = differing_rows(got, want);
    assert!(
        rows.is_empty(),
        "{what}: the pixel rows {rows:?} differ from the model's"
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib>"]
fn every_shot_of_the_sample_is_the_models_frame_for_the_same_keys() {
    let lines = mcemu::script::parse(&sample_text()).expect("the sample parses");
    let frames = model::frames(built::shipped("prop"), &lines, FILLED);
    let names: Vec<&str> = frames.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 9, "the sample's shots: {names:?}");
    let files = first_run();
    let mut want: Vec<String> = names.iter().map(|n| format!("{n}.png")).collect();
    want.sort();
    assert_eq!(
        files.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
        want
    );
    let mut before: Option<&Vec<bool>> = None;
    for (name, frame) in &frames {
        let got = pic::screen(png(files, name), SCALE);
        let lit = got.iter().filter(|&&p| p).count();
        println!("{name}: {lit} lit pixels");
        assert!(lit > 100, "{name} is blank");
        drawn(name, &got, frame);
        if let Some(prior) = before {
            assert_ne!(prior, frame, "{name} is the screen before it");
        }
        before = Some(frame);
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib>"]
fn the_filling_shot_differs_from_the_settled_one_in_the_title_and_the_third_candidate_row() {
    let files = first_run();
    let at = |name: &str| pic::screen(png(files, name), SCALE);
    let (filling, goal) = (at("try-filling"), at("try-goal"));
    let want: Vec<usize> = TITLE.chain(THIRD).collect();
    assert_eq!(differing_rows(&filling, &goal), want, "the app's two shots");
    let lines = mcemu::script::parse(&sample_text()).expect("the sample parses");
    let built = built::shipped("prop");
    let in_model = |rows: usize| {
        let frames = model::frames(built, &lines, rows);
        let get = |n: &str| frames.iter().find(|(f, _)| f == n).unwrap().1.clone();
        (get("try-filling"), get("try-goal"))
    };
    for rows in 0..=3 {
        let (shown, settled) = in_model(rows);
        let same = differing_rows(&filling, &shown).is_empty();
        assert_eq!(
            same,
            rows == FILLED,
            "the app's shot against {rows} candidates"
        );
        assert_eq!(
            differing_rows(&settled, &goal),
            [],
            "the model's settled screen"
        );
    }
    let (shown, settled) = in_model(FILLED);
    assert_eq!(
        differing_rows(&shown, &settled),
        want,
        "the model's two frames"
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib>"]
fn two_runs_of_the_sample_write_the_same_bytes() {
    let first = first_run();
    let second = run_sample("oracle-again");
    assert_eq!(first.len(), 9);
    assert_eq!(
        first.iter().map(|(n, _)| n).collect::<Vec<_>>(),
        second.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    for ((name, a), (_, b)) in first.iter().zip(&second) {
        assert!(a == b, "{name} differs between the runs");
    }
}
