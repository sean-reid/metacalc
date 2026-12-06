//! The command line: what --help says and which faults of the arguments exit 2.

use crate::rig::*;

#[test]
fn help_exits_0_and_prints_the_usage_the_grammar_and_the_exit_codes() {
    for flag in ["--help", "-h"] {
        let out = run(&[flag]);
        assert_eq!(out.code, 0, "{flag}");
        assert_eq!(out.stderr, "", "{flag}");
        for part in [
            "usage: mcemu-shots [--scale N] [--labels FILE] APP.8xk SCRIPT OUTDIR",
            "KEY N",
            "shot NAME after N idle",
            "limit T",
            "fixed limits that limit does not change",
            "Exit codes:",
            "SCRIPT:LINE: message",
            "so 100x68 LCD pixels, each SCALE pixels square",
            "KEY N          tap it N times, N from 1 to 999",
            "KEYS in crates/mcemu/src/drive.rs",
            "restores what it replaced where it can",
        ] {
            assert!(out.stdout.contains(part), "{flag}: help lacks {part:?}");
        }
    }
}

#[test]
fn a_fault_in_the_arguments_exits_2_with_the_usage_and_makes_nothing() {
    let dir = scratch("usage");
    let script = dir.join("a.shots");
    std::fs::write(&script, "shot a\n").unwrap();
    let out_dir = dir.join("out");
    let (script, out_dir) = (script.to_str().unwrap(), out_dir.to_str().unwrap());
    let cases: [(&[&str], &str); 8] = [
        (&[], "expected APP.8xk SCRIPT OUTDIR, got 0 arguments"),
        (
            &["a.8xk", script],
            "expected APP.8xk SCRIPT OUTDIR, got 2 arguments",
        ),
        (&["a.8xk", script, out_dir, "extra"], "got 4 arguments"),
        (
            &["--bogus", "a.8xk", script, out_dir],
            "unknown option --bogus",
        ),
        (
            &["--scale", "0", "a.8xk", script, out_dir],
            "bad scale 0: use 1 to 16",
        ),
        (
            &["--scale", "17", "a.8xk", script, out_dir],
            "bad scale 17: use 1 to 16",
        ),
        (
            &["--scale", "x", "a.8xk", script, out_dir],
            "bad scale x: use 1 to 16",
        ),
        (&["--labels"], "--labels needs a file"),
    ];
    for (args, message) in cases {
        let out = run(args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.stderr.contains(message), "{args:?}: {}", out.stderr);
        assert!(
            out.stderr.contains("usage: mcemu-shots"),
            "{args:?}: {}",
            out.stderr
        );
        assert_eq!(out.stdout, "", "{args:?}");
        assert!(!std::path::Path::new(out_dir).exists(), "{args:?}");
    }
}

#[test]
fn a_script_that_cannot_be_read_is_a_run_fault_exiting_1_without_the_usage() {
    let dir = scratch("unreadable");
    let missing = dir.join("none.shots");
    let out_dir = dir.join("out");
    let out = run(&[
        "a.8xk",
        missing.to_str().unwrap(),
        out_dir.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 1, "{}", out.stderr);
    assert!(
        out.stderr.starts_with(&format!(
            "mcemu-shots: {}: No such file or directory",
            missing.display()
        )),
        "{}",
        out.stderr
    );
    assert!(!out.stderr.contains("usage:"), "{}", out.stderr);
    assert_eq!(out.stdout, "");
    assert!(!out_dir.exists());
}
