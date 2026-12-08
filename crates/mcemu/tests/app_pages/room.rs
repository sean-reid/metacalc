//! The room each code page has, printed by the build and checked here, and the build's refusal
//! of a page that runs over.

use crate::app::*;
use std::path::Path;
use std::process::Command;

const PAGE: u32 = 16384;

#[test]
fn every_code_page_fits_and_the_build_says_how_much_it_uses() {
    for (name, built) in [("plain", plain()), ("with a library", with_library())] {
        assert_eq!(built.used.len(), 5, "{name}: one line for each code page");
        for (page, used) in built.used.iter().enumerate() {
            println!("{name}: code page {page} uses {used} of {PAGE} bytes");
            assert!(*used > 0 && *used <= PAGE, "{name}: page {page}: {used}");
        }
    }
}

/// Assembles pages.inc with `lines` after it, as the app's own include path does.
fn assemble(name: &str, lines: &str) -> Result<(), String> {
    assemble_with(name, "pages.inc", lines, &[])
}

/// Assembles the include `first` with `lines` after it and the `-D` defines, as the app's own
/// include path does.
fn assemble_with(name: &str, first: &str, lines: &str, defines: &[&str]) -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pages-room-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("room.z80");
    std::fs::write(&source, format!("#include \"{first}\"\n{lines}\n")).unwrap();
    let spasm = std::env::var_os("SPASM").unwrap_or_else(|| "spasm".into());
    let run = Command::new("sh")
        .arg(root.join("scripts/spasm.sh"))
        .args(defines.iter().map(|d| format!("-D{d}")))
        .arg("-I")
        .arg(root.join("app/src"))
        .arg(&source)
        .arg(dir.join("room.bin"))
        .env("SPASM", spasm)
        .output()
        .expect("the assembler runs");
    let text =
        String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
    if run.status.success() {
        Ok(())
    } else {
        Err(text)
    }
}

#[test]
fn a_page_of_exactly_16384_bytes_builds_and_one_byte_more_does_not() {
    assemble("full", ".org 4000h\n.fill 4000h, 0\nAPP_PAGE_END(1)").expect("a full page builds");
    let over = assemble("over", ".org 4000h\n.fill 4001h, 0\nAPP_PAGE_END(1)")
        .expect_err("an overfull page");
    assert!(over.contains("a code page is over 16384 bytes"), "{over}");
    let filled =
        assemble("fill", ".org 4000h\n.fill 4001h, 0\nAPP_PAGE_FILL(1)").expect_err("filling too");
    assert!(
        filled.contains("a code page is over 16384 bytes"),
        "{filled}"
    );
}

#[test]
fn the_pages_are_refused_out_of_order() {
    assemble("order", "APP_PAGE(1)\nAPP_PAGE(2)").expect("in order");
    let late = assemble("late", "APP_PAGE(2)").expect_err("page 2 first");
    assert!(late.contains("not assembled in order"), "{late}");
    let twice = assemble("twice", "APP_PAGE(1)\nAPP_PAGE(1)").expect_err("page 1 twice");
    assert!(twice.contains("not assembled in order"), "{twice}");
}

#[test]
fn the_last_page_must_leave_96_bytes_for_the_signature() {
    assemble("last-ok", ".org 4000h\n.fill 3FA0h, 0\nAPP_PAGE_LAST(2)").expect("16288 bytes fit");
    let over = assemble("last-over", ".org 4000h\n.fill 3FA1h, 0\nAPP_PAGE_LAST(2)")
        .expect_err("16289 bytes spill the signature to a fourth page");
    assert!(over.contains("leaves no room for the signature"), "{over}");
    // With a library after it the last page may run to its end.
    assemble("end-full", ".org 4000h\n.fill 4000h, 0\nAPP_PAGE_END(2)").expect("full page");
}

#[test]
fn app_buf_refuses_every_region_it_could_overlap_and_the_end_of_bank_b() {
    let go =
        |name: &str, at: &str| assemble_with(name, "ram_map.inc", "", &[&format!("APP_BUF={at}")]);
    go("buf-default", "$8806").expect("the default place");
    for (at, want) in [
        ("$85F0", "APP_BUF and UI_VARS overlap"),
        ("$8800", "APP_BUF and FM_SCRATCH overlap"),
        ("$9250", "APP_BUF and UI_FRAME overlap"),
        ("$9780", "APP_BUF and KD_SCRATCH overlap"),
        ("$9897", "APP_BUF and FAR_VARS overlap"),
        ("$9AC0", "APP_BUF and LIB_STATE overlap"),
        ("$BF80", "APP_BUF runs past bank B"),
    ] {
        let why = go(&format!("buf-{}", &at[1..]), at).expect_err(want);
        assert!(why.contains(want), "{at}: {why}");
    }
}

#[test]
fn the_far_entries_are_the_same_bytes_on_the_entry_page_and_the_draw_page() {
    for built in [plain(), with_library()] {
        let pages = mcemu::decode_app(&built.file).unwrap();
        let (start, end) = (built.label("far_table"), built.label("far_table_end"));
        let at = usize::from(start - 0x4000)..usize::from(end - 0x4000);
        assert!(end > start, "a table of stubs");
        assert_eq!(pages[0][at.clone()], pages[1][at], "the reader's stubs");
    }
}

#[test]
fn the_app_carries_the_label_order_routines_and_nothing_in_it_sets_lib_no_find() {
    for built in [plain(), with_library()] {
        for name in ["lib_find_range", "lib_find_walk", "lib_find_copy"] {
            let at = built.label(name);
            assert!(
                (0x4000..0x8000).contains(&at),
                "{name} is in a code page: {at:04X}"
            );
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut seen = 0;
    for dir in ["app", "app/src", "scr", "scripts"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            seen += 1;
            for define in ["LIB_NO_FIND", "LIB_NO_TYPECODES"] {
                assert!(
                    !text.contains(define),
                    "{} sets {define}",
                    entry.path().display()
                );
            }
        }
    }
    assert!(seen > 50, "the app's sources were read: {seen} files");
}

#[test]
fn a_font_directory_without_font_inc_stops_the_build() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("pages-no-font");
    std::fs::create_dir_all(&dir).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let spasm = std::env::var_os("SPASM").unwrap_or_else(|| "spasm".into());
    let run = Command::new("make")
        .arg("-C")
        .arg(&source)
        .arg(format!("SPASM={}", spasm.to_string_lossy()))
        .arg(format!("BUILD={}/build", dir.display()))
        .arg(format!("FONT={}", dir.display()))
        .arg("app")
        .output()
        .expect("make runs");
    assert!(!run.status.success(), "the build went on");
    let text = String::from_utf8_lossy(&run.stderr);
    assert!(text.contains("font.inc is missing"), "{text}");
}

/// The public routines of the reader and of the proof walk are the ones their headers list, and
/// each is in far_reader.inc three times: a stub, an alias for fm's calls and its removal. The 26
/// that fm does not call are there a fourth time, in FAR_CUT. lib_typecodes, which only the engine calls, has its stub on the
/// kernel page, a cut line and a removal, and no entry in far_reader.inc. The nine routines fm calls come first
/// in the three lists, in one order, and are the only ones with a stub on the draw page, which
/// `#ifndef FAR_ON_DRAW` ends; they are the lib_ and pw_ names the source of fm/ and ui/ calls.
#[test]
fn the_far_entries_of_the_reader_are_the_routines_its_header_lists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let far = std::fs::read_to_string(root.join("app/src/far_reader.inc")).unwrap();
    for (file, prefix) in [("lib/lib.z80", "lib_"), ("pw/pw.z80", "pw_")] {
        let header = std::fs::read_to_string(root.join(file)).unwrap();
        let mut listed: Vec<&str> = header
            .lines()
            .filter_map(|l| l.strip_prefix(";   "))
            .filter(|l| l.starts_with(prefix))
            .filter_map(|l| l.split_whitespace().next())
            .collect();
        listed.sort_unstable();
        assert!(!listed.is_empty(), "{file} lists no routine");
        if file == "lib/lib.z80" {
            assert!(listed.contains(&ENGINE_ONLY), "{file} lists {ENGINE_ONLY}");
            listed.retain(|n| *n != ENGINE_ONLY);
            let name = ENGINE_ONLY;
            let kernel = std::fs::read_to_string(root.join("app/src/page_kernel.inc")).unwrap();
            let stub = format!("eg_{name}:\n\tFAR_JUMP_DATA({name})");
            assert!(
                kernel.contains(&stub),
                "page_kernel.inc lacks the stub of {name}"
            );
            assert!(
                !far.contains(&format!("FAR_DATA_ENTRY({name}")),
                "far_reader.inc has an entry for {name}"
            );
        }
        for name in &listed {
            for line in [
                format!("FAR_DATA_ENTRY({name}, far_{name})"),
                format!("#define {name} far_{name}"),
                format!("#undef {name}"),
            ] {
                assert!(
                    far.lines().any(|l| l == line),
                    "far_reader.inc lacks `{line}`"
                );
            }
        }
        let entries = far
            .lines()
            .filter(|l| l.starts_with(&format!("FAR_DATA_ENTRY({prefix}")))
            .count();
        assert_eq!(
            entries,
            listed.len(),
            "an entry for a routine {file} does not list"
        );
    }
    far_reader_lists_keep_the_nine(&root, &far);
}

/// The routine of the reader that only the engine calls.
const ENGINE_ONLY: &str = "lib_typecodes";

/// The routines fm calls, in the order far_reader.inc lists them first.
const FM_CALLS: [&str; 9] = [
    "lib_read",
    "lib_symbol_counts",
    "lib_conclusion",
    "lib_hypothesis",
    "lib_glyphs",
    "lib_syntax_count",
    "lib_tree",
    "lib_arities",
    "lib_shapes",
];

/// The lines of the section of far_reader.inc that opens at `#ifdef <name>` and runs to the next
/// `#ifdef FAR_` line.
fn far_section<'a>(far: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("#ifdef {name}");
    let lines: Vec<&str> = far.lines().collect();
    let start = lines
        .iter()
        .position(|l| *l == open)
        .unwrap_or_else(|| panic!("no {open}"));
    lines[start + 1..]
        .iter()
        .take_while(|l| !l.starts_with("#ifdef FAR_"))
        .copied()
        .collect()
}

/// The names `prefix name ...` lines of a section carry: the word after `prefix`.
fn names_after<'a>(lines: &[&'a str], prefix: &str) -> Vec<&'a str> {
    lines
        .iter()
        .filter_map(|l| l.strip_prefix(prefix))
        .filter_map(|l| {
            l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
        })
        .collect()
}

/// The lib_ and pw_ names that the code lines of the .inc and .z80 files of `dirs` use.
fn reader_names_used(root: &Path, dirs: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for dir in dirs {
        let mut files: Vec<_> = std::fs::read_dir(root.join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("inc" | "z80")))
            .collect();
        files.sort();
        assert!(!files.is_empty(), "{dir} has no source");
        for file in files {
            for line in std::fs::read_to_string(&file).unwrap().lines() {
                let code = line.split(';').next().unwrap();
                for word in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                    if word.starts_with("lib_") || word.starts_with("pw_") {
                        found.push(word.to_string());
                    }
                }
            }
        }
    }
    found
}

/// The first nine stub lines are the nine names fm calls, in the same order in the alias and the
/// removal sections; every other name has a cut line; the nine and the cut names are exactly the
/// stub lines; and fm's and the canvas's source calls those nine.
fn far_reader_lists_keep_the_nine(root: &Path, far: &str) {
    let stub_lines = far_section(far, "FAR_STUBS");
    let stubs = names_after(&stub_lines, "FAR_DATA_ENTRY(");
    let ninth = stub_lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("FAR_DATA_ENTRY("))
        .map(|(i, _)| i)
        .nth(8)
        .expect("the ninth stub line");
    assert_eq!(
        stub_lines[ninth + 1],
        "#ifndef FAR_ON_DRAW",
        "the draw page's stubs end after the ninth"
    );
    assert_eq!(
        stubs.len(),
        35,
        "the reader's 30 routines and the proof walk's 5"
    );
    assert_eq!(
        stubs[..9],
        FM_CALLS,
        "the first nine stubs are the nine fm calls"
    );
    let aliases = names_after(&far_section(far, "FAR_ALIASES"), "#define ");
    assert_eq!(aliases.len(), 35);
    assert_eq!(aliases[..9], FM_CALLS, "the first nine aliases");
    let mut removals = names_after(&far_section(far, "FAR_UNALIASES"), "#undef ");
    assert_eq!(removals.len(), 36, "the 35 and the engine's name, last");
    assert_eq!(removals.pop(), Some(ENGINE_ONLY));
    assert_eq!(removals[..9], FM_CALLS, "the first nine removals");

    let cut_section = far_section(far, "FAR_CUT");
    let mut cut = names_after(&cut_section, "#define ");
    assert_eq!(
        cut.len(),
        27,
        "one cut line for each of the 26 other names and the engine's"
    );
    cut.retain(|n| *n != ENGINE_ONLY);
    assert_eq!(cut.len(), 26, "the engine's name has a cut line of its own");
    assert!(
        cut_section.iter().any(|l| *l
            == format!("#define {ENGINE_ONLY} no_far_entry_for_{ENGINE_ONLY}_on_the_draw_page")),
        "FAR_CUT lacks the line of {ENGINE_ONLY}"
    );
    for name in &stubs[9..] {
        let line = format!("#define {name} no_far_entry_for_{name}_on_the_draw_page");
        assert!(
            cut_section.iter().any(|l| *l == line),
            "FAR_CUT lacks `{line}`"
        );
    }
    for name in &cut {
        assert!(!FM_CALLS.contains(name), "{name} is called by fm and cut");
        assert!(
            stubs[9..].contains(name),
            "{name} is cut and has no stub line"
        );
    }
    let mut both: Vec<&str> = FM_CALLS.iter().chain(cut.iter()).copied().collect();
    let mut all = stubs.clone();
    both.sort_unstable();
    all.sort_unstable();
    assert_eq!(both, all, "the nine and the cut names are the stub lines");

    let mut used: Vec<String> = reader_names_used(root, &["fm", "ui"])
        .into_iter()
        .filter(|w| stubs.contains(&w.as_str()))
        .collect();
    used.sort_unstable();
    used.dedup();
    let mut nine: Vec<String> = FM_CALLS.iter().map(|s| s.to_string()).collect();
    nine.sort_unstable();
    assert_eq!(used, nine, "the reader routines fm/ and ui/ call");
}

#[test]
fn libpage_and_appstatus_must_lie_inside_kd_scratch() {
    let go = |name: &str, size: &str| {
        assemble_with(
            name,
            "equates.inc",
            "",
            &[&format!("KD_SCRATCH_SIZE={size}")],
        )
    };
    go("kd-2", "2").expect("libPage and appStatus fit in two bytes");
    let why = go("kd-1", "1").expect_err("appStatus is the second byte");
    assert!(why.contains("must lie inside KD_SCRATCH"), "{why}");
}

/// The far call's code is 93 bytes from FAR_CALL, the length crates/mcsend/tests/tifile.rs compares
/// on the pages of its fixture.
#[test]
fn the_far_call_is_93_bytes_long() {
    let built = plain();
    assert_eq!(built.label("far_end") - built.label("far_jump"), 93);
}

#[test]
fn the_sentinel_must_lie_inside_save_screen_and_face_the_same_offset_of_the_frame() {
    let go = |name: &str, at: &str| {
        assemble_with(name, "equates.inc", "", &[&format!("APP_SENTINEL={at}")])
    };
    go("sentinel-first", "$86EC").expect_err("UI_VARS is there");
    go("sentinel-default", "$89EB").expect("the last byte of saveSScreen");
    for at in ["$86EB", "$89EC", "$9000"] {
        let why = go(&format!("sentinel-{}", &at[1..]), at).expect_err(at);
        assert!(
            why.contains("APP_SENTINEL in ram_map.inc must lie inside saveSScreen"),
            "{at}: {why}"
        );
    }
    let built = plain();
    let offset = built.label("APP_SENTINEL") - built.label("saveSScreen");
    assert_eq!(
        offset,
        built.label("APP_SENTINEL_FRAME") - built.label("UI_FRAME")
    );
    assert!(offset < built.label("SAVE_SCREEN_SIZE"));
}

/// `make -C app` for `target` with a workspace file holding `toml`, on the font the tests share.
fn make_with_toml(name: &str, toml: &str, target: &str) -> std::process::Output {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pages-version-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Cargo.toml");
    std::fs::write(&file, toml).unwrap();
    let spasm = std::env::var_os("SPASM").unwrap_or_else(|| "spasm".into());
    Command::new("make")
        .arg("-C")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app"))
        .arg(format!("SPASM={}", spasm.to_string_lossy()))
        .arg(format!("BUILD={}/build", dir.display()))
        .arg(format!("FONT={}/ui_font", env!("OUT_DIR")))
        .arg(format!("WORKSPACE_TOML={}", file.display()))
        .arg(target)
        .output()
        .expect("make runs")
}

#[test]
fn a_version_that_is_not_a_plain_line_stops_the_app_build_but_not_make_clean() {
    for (name, toml) in [
        ("beta", "[workspace.package]\nversion = \"1.0.0-beta\"\n"),
        (
            "comment",
            "[workspace.package]\nversion = \"1.0.0\" # next\n",
        ),
        ("single", "[workspace.package]\nversion = '1.0.0'\n"),
        ("short", "[workspace.package]\nversion = \"1.0\"\n"),
        ("missing", "[workspace.package]\nedition = \"2024\"\n"),
        (
            "elsewhere",
            "[package]\nversion = \"1.0.0\"\n[workspace.package]\n",
        ),
    ] {
        let app = make_with_toml(name, toml, "app");
        let text = String::from_utf8_lossy(&app.stderr).into_owned();
        assert!(!app.status.success(), "{name}: the build went on");
        assert!(
            text.contains("is not a line version = \"major.minor.patch\""),
            "{name}: {text}"
        );
        let clean = make_with_toml(name, toml, "clean");
        assert!(clean.status.success(), "{name}: make clean failed");
    }
}

#[test]
fn a_plain_version_line_builds_the_app() {
    let toml = "[workspace.package]\nedition = \"2024\"\nversion = \"12.0.345\"\n";
    let app = make_with_toml("plain", toml, "app");
    assert!(
        app.status.success(),
        "{}",
        String::from_utf8_lossy(&app.stderr)
    );
}
