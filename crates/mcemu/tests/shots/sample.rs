//! The sample script on the prop library: what the checked-in a1i walk writes. The libraries come
//! from MC_LIBRARIES, which CI builds for the jobs that need them.

use crate::built;
use crate::rig::*;
use std::path::{Path, PathBuf};

const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/shots/a1i.shots");

fn prop() -> PathBuf {
    let dir = scratch("sample-app");
    let prop = built::shipped("prop");
    std::fs::write(dir.join("metacalc.8xk"), &prop.file).unwrap();
    std::fs::write(dir.join("metacalc.lab"), &prop.labels).unwrap();
    dir.join("metacalc.8xk")
}

fn shot_names(text: &str) -> Vec<String> {
    mcemu::script::parse(text)
        .expect("the sample parses")
        .into_iter()
        .filter_map(|l| match l.step {
            mcemu::script::Step::Shot { name, .. } => Some(name),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib>"]
fn the_sample_writes_a_png_for_every_shot_and_no_two_are_the_same_screen() {
    let app = prop();
    let text = std::fs::read_to_string(SAMPLE).unwrap();
    let names = shot_names(&text);
    assert_eq!(names.len(), 9, "the sample's shots: {names:?}");
    let ran = run_script("sample", &text, &app, &[], false);
    assert_eq!(ran.out.code, 0, "{}", ran.out.stderr);
    let files = ran.after.expect("the output directory is there");
    let mut want: Vec<String> = names.iter().map(|n| format!("{n}.png")).collect();
    want.sort();
    assert_eq!(
        files.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
        want
    );
    for (i, (name, bytes)) in files.iter().enumerate() {
        assert!(bytes.len() > 100_000, "{name}: {} bytes", bytes.len());
        for (other, more) in &files[i + 1..] {
            assert_ne!(bytes, more, "{name} and {other} are one screen");
        }
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib>"]
fn a_count_below_the_one_already_reached_fails_on_its_line_and_writes_nothing() {
    let app = prop();
    let sample = Path::new(SAMPLE);
    let text = std::fs::read_to_string(sample)
        .unwrap()
        .replace("try-goal\n", "try-goal\nshot try-early after 2 idle\n");
    let ran = run_script("sample-past", &text, &app, &[], false);
    let line = text.lines().position(|l| l.contains("try-early")).unwrap() + 1;
    let want = format!(
        "{}:{line}: scr_idle was entered 3 times since the last key already\n",
        ran.script.display()
    );
    assert_eq!(ran.out.stderr, want);
    assert_eq!(ran.out.code, 1);
    assert_eq!(ran.after, None);
}
