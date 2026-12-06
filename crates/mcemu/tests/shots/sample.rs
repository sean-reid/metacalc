//! The sample script on the prop library: what the checked-in a1i walk writes. The libraries come
//! from MC_LIBRARIES, which CI builds for the jobs that need them.

use crate::built;
use crate::rig::*;
use std::path::{Path, PathBuf};

fn prop() -> PathBuf {
    install("sample-app", built::shipped("prop"))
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
