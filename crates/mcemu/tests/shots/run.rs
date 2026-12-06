//! A script run on the smallest build of the app, the one with no library: how a run fails and what a
//! run writes. `make -C app` needs SPASM, which the default suite has.

use crate::built;
use crate::rig::*;
use std::path::PathBuf;

/// The plain app written as `metacalc.8xk` beside its `metacalc.lab`, in a directory of its own.
fn app(name: &str) -> PathBuf {
    install(name, built::plain())
}

fn without(labels: &str, name: &str) -> String {
    labels
        .lines()
        .filter(|l| {
            !l.split_once(" = ")
                .is_some_and(|(key, _)| key.eq_ignore_ascii_case(name))
        })
        .map(|l| format!("{l}\n"))
        .collect()
}

fn assert_failed(ran: &Ran, line: usize, message: &str) {
    let prefix = format!("{}:{line}: {message}", ran.script.display());
    assert!(
        ran.out.stderr.starts_with(&prefix),
        "stderr is {:?}, which does not start {prefix:?}",
        ran.out.stderr
    );
    assert_eq!(ran.out.code, 1, "{}", ran.out.stderr);
    assert_eq!(ran.out.stdout, "");
    assert_eq!(ran.after, ran.before, "the output directory");
}

#[test]
fn a_limit_too_small_for_the_first_settle_fails_on_its_line_and_writes_nothing() {
    let app = app("limit-app");
    for kept in [false, true] {
        let ran = run_script("limit", "limit 1000\nshot a\n", &app, &[], kept);
        assert_failed(&ran, 2, "the app never settled in 1000 T-states: at ");
        assert!(
            ran.out.stderr.trim_end().ends_with("on page 69"),
            "{}",
            ran.out.stderr
        );
    }
}

#[test]
fn a_limit_hit_after_valid_shots_writes_none_of_them() {
    let app = app("late-limit-app");
    let text = "shot libs\nf3\nshot about\nclear\nlimit 1000\nshot never after 1 idle\n";
    let ran = run_script("late-limit", text, &app, &[], false);
    assert_failed(
        &ran,
        6,
        "the app never reached scr_idle in 1000 T-states: at ",
    );
    assert_eq!(ran.after, None);
}

#[test]
fn the_app_leaving_fails_on_the_line_of_the_key_that_left() {
    let app = app("leave-app");
    let ran = run_script("leave", "shot libs\nclear\nshot gone\n", &app, &[], false);
    assert_failed(&ran, 2, "the app left to the home screen");
    assert_eq!(ran.after, None);
}

#[test]
fn a_label_file_without_a_label_the_run_needs_fails_on_the_line_that_needs_it() {
    let app = app("labels-app");
    let labels = built::plain().labels.clone();
    for (missing, text, line) in [
        ("app_wait", "shot a\n", 1),
        ("scr_idle", "shot a\nenter\nshot b after 1 idle\n", 3),
    ] {
        let dir = scratch(&format!("labels-{missing}"));
        let file = dir.join("some.lab");
        std::fs::write(&file, without(&labels, missing)).unwrap();
        let ran = run_script(
            &format!("labels-{missing}-run"),
            text,
            &app,
            &["--labels", file.to_str().unwrap()],
            false,
        );
        assert_failed(&ran, line, &format!("the label file has no {missing}"));
    }
    let ran = run_script(
        "labels-gone",
        "shot a\n",
        &app,
        &["--labels", "/nonexistent/x.lab"],
        false,
    );
    assert_eq!(ran.out.code, 1);
    assert!(
        ran.out.stderr.contains("/nonexistent/x.lab"),
        "{}",
        ran.out.stderr
    );
    assert_eq!(ran.after, None);
}

#[test]
fn a_label_line_with_a_value_that_is_not_an_address_is_skipped_not_a_panic() {
    let app = app("bad-label-app");
    let labels = without(&built::plain().labels, "app_wait");
    for bad in ["$zz", "", "$12345", "\u{e9}1", "1234", "$"] {
        let dir = scratch("bad-label");
        let file = dir.join("bad.lab");
        std::fs::write(&file, format!("{labels}app_wait = {bad}\n")).unwrap();
        let ran = run_script(
            "bad-label-run",
            "shot a\n",
            &app,
            &["--labels", file.to_str().unwrap()],
            false,
        );
        assert_failed(&ran, 1, "the label file has no app_wait\n");
        assert!(
            !ran.out.stderr.contains("panicked"),
            "{bad:?}: {}",
            ran.out.stderr
        );
    }
}

#[test]
fn a_label_outside_the_page_in_bank_a_is_refused_and_one_at_either_end_is_taken_as_an_address() {
    let app = app("range-label-app");
    let labels = built::plain().labels.clone();
    let run_with = |name: &str, label: &str, value: &str, text: &str| {
        let dir = scratch(&format!("range-{name}-{value}"));
        let file = dir.join("range.lab");
        std::fs::write(
            &file,
            format!("{}{label} = ${value}\n", without(&labels, label)),
        )
        .unwrap();
        run_script(
            &format!("range-{name}-{value}-run"),
            text,
            &app,
            &["--labels", file.to_str().unwrap()],
            false,
        )
    };
    for (label, text, line) in [
        ("app_wait", "shot a\n", 1),
        ("scr_idle", "shot a\nenter\nshot b after 1 idle\n", 3),
    ] {
        for value in ["3FFF", "8000", "0000", "FFFF"] {
            let ran = run_with(label, label, value, text);
            let message = format!(
                "the label {label} is ${value}, outside the app's page at 4000h to 7FFFh\n"
            );
            assert_failed(&ran, line, &message);
            assert!(
                !ran.out.stderr.contains("panicked"),
                "{label} {value}: {}",
                ran.out.stderr
            );
        }
    }
    for value in ["4000", "7FFF"] {
        let ran = run_with("app_wait", "app_wait", value, "limit 1000\nshot a\n");
        assert_failed(&ran, 2, "the app never settled in 1000 T-states: at ");
        assert!(
            ran.out.stderr.trim_end().ends_with("on page 69"),
            "{value}: {}",
            ran.out.stderr
        );
        assert!(
            !ran.out.stderr.contains("outside the app's page"),
            "{value}: taken as an address: {}",
            ran.out.stderr
        );
    }
    for value in ["4000", "7FFF"] {
        let text = "f3\nlimit 1000\nshot b after 1 idle\n";
        let ran = run_with("scr_idle", "scr_idle", value, text);
        assert_failed(
            &ran,
            3,
            "the app never reached scr_idle in 1000 T-states: at ",
        );
    }
}

/// The size of the PNG in `bytes`, from its IHDR.
fn size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap());
    (at(16), at(20))
}

/// The byte the PNG writer gives a lit pixel, which its stored blocks keep as they are.
const INK: u8 = 0x14;

fn names(files: &Option<Vec<(String, Vec<u8>)>>) -> Vec<&str> {
    files
        .as_ref()
        .expect("the output directory is there")
        .iter()
        .map(|(n, _)| n.as_str())
        .collect()
}

#[test]
fn a_count_stops_at_the_entry_after_the_release_and_an_app_at_rest_before_it_fails_at_once() {
    let app = app("count-app");
    let ran = run_script("count-one", "f3\nshot a after 1 idle\n", &app, &[], false);
    assert_eq!(ran.out.code, 0, "{}", ran.out.stderr);
    let settled = run_script("count-settled", "f3\nshot a\n", &app, &[], false);
    assert_eq!(settled.out.code, 0, "{}", settled.out.stderr);
    assert!(
        ran.after == settled.after,
        "the first entry shows the settled screen"
    );
    let cases = [
        ("count-two", "f3\nshot a after 2 idle\n", 2, 1, 2),
        (
            "count-limit",
            "f3\nlimit 50000000\n# n\n\nshot a after 3 idle\n",
            5,
            1,
            3,
        ),
        ("count-ignored", "down\nshot a after 1 idle\n", 2, 0, 1),
        (
            "count-second",
            "f3\nshot a\ndown\nshot b after 1 idle\n",
            4,
            0,
            1,
        ),
    ];
    for (name, text, line, seen, wanted) in cases {
        for kept in [false, true] {
            let ran = run_script(name, text, &app, &[], kept);
            let message = format!(
                "the app settled after {seen} of {wanted} entries of scr_idle since the key's release"
            );
            assert_failed(&ran, line, &format!("{message}\n"));
        }
    }
}

#[test]
fn a_run_writes_one_png_per_shot_at_the_scale_asked_for() {
    let app = app("write-app");
    let text = "shot libs\nf3\nshot about\nclear\nshot back after 1 idle\n";
    for (extra, scale) in [
        (vec![], 4),
        (vec!["--scale", "2"], 2),
        (vec!["--scale", "1"], 1),
        (vec!["--scale", "16"], 16),
    ] {
        let ran = run_script(&format!("write-{scale}"), text, &app, &extra, false);
        assert_eq!(ran.out.code, 0, "{}", ran.out.stderr);
        assert_eq!(names(&ran.after), ["about.png", "back.png", "libs.png"]);
        let want: Vec<String> = ["libs", "about", "back"]
            .iter()
            .map(|n| format!("{n}.png"))
            .collect();
        let printed: Vec<&str> = ran.out.stdout.lines().collect();
        assert_eq!(printed.len(), 3, "{}", ran.out.stdout);
        for (line, name) in printed.iter().zip(&want) {
            assert!(line.ends_with(&format!("/out/{name}")), "{line}");
        }
        let (w, h) = (100 * scale, 68 * scale);
        for (name, bytes) in ran.after.as_ref().unwrap() {
            assert_eq!(size(bytes), (w, h), "{name} at scale {scale}");
        }
    }
}

#[test]
fn the_shots_of_a_run_are_the_screens_the_app_drew() {
    let app = app("screens-app");
    let ran = run_script("screens", "shot libs\nf3\nshot about\n", &app, &[], true);
    assert_eq!(ran.out.code, 0, "{}", ran.out.stderr);
    let files = ran.after.unwrap();
    let get = |n: &str| &files.iter().find(|(f, _)| f == n).expect(n).1;
    assert_eq!(files.len(), 3, "the file that was there stays");
    assert_ne!(
        get("libs.png"),
        get("about.png"),
        "F3 opened another screen"
    );
    for (name, floor) in [("libs.png", 22_000), ("about.png", 17_000)] {
        let ink = get(name).iter().filter(|&&b| b == INK).count();
        println!("{name}: {ink} ink bytes");
        assert!(
            ink > floor,
            "{name} has {ink} ink bytes: the screen is blank"
        );
    }
    assert_eq!(get("keep.txt"), b"mine");
}

#[test]
fn a_shot_that_cannot_be_written_leaves_the_output_directory_as_it_was() {
    let app = app("blocked-app");
    let text = "shot a\nf3\nshot b\nclear\nshot c after 1 idle\n";
    for blocked in ["a", "b", "c"] {
        let ran = run_script_with("blocked", text, &app, &[], |out| {
            std::fs::create_dir_all(out.join(format!("{blocked}.png"))).unwrap();
            for other in ["a", "b", "c"].iter().filter(|o| **o != blocked) {
                std::fs::write(out.join(format!("{other}.png")), b"mine").unwrap();
            }
            std::fs::write(out.join("keep.txt"), b"mine").unwrap();
        });
        let mut held: Vec<String> = ["a", "b", "c"]
            .iter()
            .map(|o| {
                let dir = if *o == blocked { "/" } else { "" };
                format!("{o}.png{dir}")
            })
            .collect();
        held.push("keep.txt".into());
        held.sort();
        assert_eq!(names(&ran.before), held, "{blocked}: the setup");
        assert_eq!(ran.out.code, 1, "{blocked}: {}", ran.out.stderr);
        assert!(
            ran.out
                .stderr
                .contains(&format!("{blocked}.png is a directory")),
            "{}",
            ran.out.stderr
        );
        assert_eq!(ran.out.stdout, "");
        assert_eq!(ran.after, ran.before, "{blocked}: the output directory");
    }
}

#[test]
fn a_temporary_left_by_a_killed_run_does_not_stop_the_next_run() {
    let app = app("stale-app");
    let clean = run_script("stale-clean", "shot a\nf3\nshot b\n", &app, &[], false);
    assert_eq!(clean.out.code, 0, "{}", clean.out.stderr);
    let stale = |temp: &str| {
        run_script_with("stale", "shot a\nf3\nshot b\n", &app, &[], |out| {
            std::fs::create_dir(out).unwrap();
            std::fs::write(out.join(temp), vec![0xAA; 200_000]).unwrap();
        })
    };
    for temp in [".a.png.tmp", ".b.png.tmp"] {
        let ran = stale(temp);
        assert_eq!(
            ran.before.as_ref().map(Vec::len),
            Some(1),
            "{temp}: planted"
        );
        assert_eq!(ran.out.code, 0, "{temp}: {}", ran.out.stderr);
        assert!(
            ran.after == clean.after,
            "{temp}: the PNGs are the clean run's"
        );
    }
}
