//! Every fault a script can have, checked on the binary with no app: the file named for the app does
//! not exist, so a run that got as far as reading it would exit 1, not 2.

use crate::rig::*;
use std::path::Path;

const NO_APP: &str = "/nonexistent/metacalc.8xk";

/// A script, the line the fault is on and what it says.
const FAULTS: [(&str, &str, usize, &str); 26] = [
    (
        "unknown-key",
        "f1\nshot a\nF9\n",
        3,
        "unknown key or step F9",
    ),
    (
        "unknown-step",
        "# keys\nwait 5\n",
        2,
        "unknown key or step wait",
    ),
    ("no-name", "f1\nshot\n", 2, "shot needs a name"),
    (
        "upper-name",
        "shot Libs\n",
        1,
        "bad shot name Libs: use a-z, 0-9 and -",
    ),
    (
        "underscore-name",
        "shot a_b\n",
        1,
        "bad shot name a_b: use a-z, 0-9 and -",
    ),
    (
        "dot-name",
        "enter\nshot a.png\n",
        2,
        "bad shot name a.png: use a-z, 0-9 and -",
    ),
    (
        "duplicate",
        "shot one\nenter\nshot two\nenter\nshot one after 2 idle\n",
        5,
        "shot name one is already used on line 1",
    ),
    ("zero-count", "enter\nf1 0\n", 2, "a count is at least 1"),
    (
        "zero-after",
        "shot a after 0 idle\n",
        1,
        "a count is at least 1",
    ),
    ("zero-limit", "limit 0\n", 1, "a count is at least 1"),
    ("bad-count", "down x\n", 1, "bad count x"),
    ("negative-count", "down -1\n", 1, "bad count -1"),
    ("no-limit", "limit\n", 1, "limit needs a number of T-states"),
    (
        "key-trailing",
        "f1 2 3\n",
        1,
        "unexpected 3 after the count",
    ),
    (
        "name-trailing",
        "enter\nshot a b\n",
        2,
        "unexpected b after the name",
    ),
    (
        "idle-trailing",
        "shot a after 2 idle now\n",
        1,
        "unexpected now after idle",
    ),
    (
        "limit-trailing",
        "limit 5 6\n",
        1,
        "unexpected 6 after the limit",
    ),
    ("after-no-idle", "shot a after 2\n", 1, "after takes N idle"),
    ("after-no-count", "shot a after\n", 1, "after takes N idle"),
    (
        "huge-limit",
        "limit 2147483648\n",
        1,
        "a limit is at most 2147483647 T-states",
    ),
    (
        "huge-limit-late",
        "enter\nlimit 99999999999\n",
        2,
        "bad count 99999999999",
    ),
    (
        "after-first",
        "shot a after 1 idle\n",
        1,
        "after N idle goes on the line after a key",
    ),
    (
        "after-a-shot",
        "enter\nshot a\nshot b after 1 idle\n",
        3,
        "after N idle goes on the line after a key",
    ),
    (
        "after-limit-only",
        "shot a\nlimit 5\nshot b after 1 idle\n",
        3,
        "after N idle goes on the line after a key",
    ),
    (
        "huge-count",
        "down 99999999999\n",
        1,
        "bad count 99999999999",
    ),
    (
        "repeat-past-999",
        "enter\ndown 1000\n",
        2,
        "a count is at most 999",
    ),
];

fn assert_fault(case: &str, ran: &Ran, line: usize, message: &str) {
    let want = format!("{}:{line}: {message}\n", ran.script.display());
    assert_eq!(ran.out.stderr, want, "{case}: the message");
    assert_eq!(ran.out.code, 2, "{case}: the exit code");
    assert_eq!(ran.out.stdout, "", "{case}: nothing on stdout");
    assert_eq!(ran.after, ran.before, "{case}: the output directory");
}

#[test]
fn every_script_fault_names_its_line_and_exits_2_leaving_a_directory_that_is_not_there_absent() {
    for (case, text, line, message) in FAULTS {
        let ran = run_script(case, text, Path::new(NO_APP), &[], false);
        assert_eq!(ran.after, None, "{case}: the directory was made");
        assert_fault(case, &ran, line, message);
    }
}

#[test]
fn every_script_fault_leaves_a_directory_that_is_there_as_it_was() {
    for (case, text, line, message) in FAULTS {
        let ran = run_script(&format!("{case}-kept"), text, Path::new(NO_APP), &[], true);
        assert_eq!(
            ran.after.as_deref(),
            Some(&[("keep.txt".to_string(), b"mine".to_vec())][..]),
            "{case}: the file that was there"
        );
        assert_fault(case, &ran, line, message);
    }
}

#[test]
fn a_fault_after_valid_steps_still_stops_everything() {
    let text = "shot first\nenter\nshot second\nf1\nshot third\nbogus\n";
    let ran = run_script("late", text, Path::new(NO_APP), &[], false);
    assert_fault("late", &ran, 6, "unknown key or step bogus");
    assert_eq!(ran.after, None);
}

#[test]
fn comments_blank_lines_case_and_the_key_names_of_the_walks_parse() {
    let text = "# the walk\n\n  F2  # find\nmath\nALPHA\n1\nx^2\nX^-1\nsin\nprgm\n(\n)\nmul\nf4 3\n2nd\nmode\nshot a-1 # first\nf2 # key\n\n# note\nlimit 2147483647\nshot b after 2 idle\n";
    let ran = run_script("grammar", text, Path::new(NO_APP), &[], false);
    assert_eq!(ran.out.code, 1, "{}", ran.out.stderr);
    assert!(
        ran.out.stderr.contains(NO_APP),
        "the run reached the app file: {}",
        ran.out.stderr
    );
    assert!(
        !ran.out.stderr.contains(".shots:"),
        "the script has no fault: {}",
        ran.out.stderr
    );
    assert_eq!(ran.after, None);
}

#[test]
fn a_repeat_of_999_parses_and_the_run_goes_on_to_the_app() {
    let ran = run_script(
        "repeat-999",
        "down 999\nshot a\n",
        Path::new(NO_APP),
        &[],
        false,
    );
    assert_eq!(ran.out.code, 1, "{}", ran.out.stderr);
    assert!(
        ran.out.stderr.contains(NO_APP),
        "the run reached the app file: {}",
        ran.out.stderr
    );
    assert_eq!(ran.after, None);
}

#[test]
fn a_script_with_no_shot_line_is_refused_before_anything_runs() {
    for (case, text) in [
        ("empty", ""),
        ("comments", "# nothing\n\n  # here\n"),
        ("keys", "enter\nf1 3\nlimit 5\n"),
        ("shot-in-a-comment", "enter\n# shot a\n"),
    ] {
        for kept in [false, true] {
            let ran = run_script(
                &format!("no-shot-{case}"),
                text,
                Path::new(NO_APP),
                &[],
                kept,
            );
            let want = format!(
                "mcemu-shots: {}: the script has no shot line\n",
                ran.script.display()
            );
            assert_eq!(ran.out.stderr, want, "{case}: the message");
            assert_eq!(ran.out.code, 2, "{case}: the exit code");
            assert_eq!(ran.out.stdout, "", "{case}: nothing on stdout");
            assert_eq!(ran.after, ran.before, "{case}: the output directory");
            assert_eq!(ran.after.is_some(), kept, "{case}: the directory");
        }
    }
}
