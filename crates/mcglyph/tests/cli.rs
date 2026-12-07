use std::path::Path;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mcglyph"))
        .args(args)
        .output()
        .expect("mcglyph runs")
}

#[test]
fn z80_writes_the_glyph_table_include() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli-z80");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let inc = dir.join("font.inc");
    let out = run(&["z80", inc.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0));
    let text = std::fs::read_to_string(&inc).unwrap();
    assert_eq!(text, mcglyph::z80::fonts_include());
    assert!(text.contains("\nui_font:\n"));
    assert!(text.contains("\nui_key_font:\n"));
}

#[test]
fn other_arguments_print_the_usage_and_exit_2() {
    for args in [
        vec![],
        vec!["z80"],
        vec!["z80", "a", "b"],
        vec!["draw", "a.png"],
        vec!["-o", "a.png", "ph"],
    ] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8(out.stderr)
                .unwrap()
                .starts_with("usage: mcglyph z80"),
            "{args:?}"
        );
    }
}
