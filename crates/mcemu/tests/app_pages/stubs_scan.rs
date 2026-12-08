//! The calls the Try page's sources make and the names its wrappers use: page 4 calls nothing off its page but through
//! its stubs, and the kernel page's wrappers name nothing but TY_BASE and the engine's entries.

use crate::app::*;
use crate::stubs_eg::ENTRIES;
use crate::stubs_job::{defined, instruction, source};
use std::collections::BTreeSet;

/// The files of page 4's code that the scan reads, written here and not read from page_try.inc.
pub const SCANNED: [&str; 25] = [
    "try_session.inc",
    "try_walk.inc",
    "try_list.inc",
    "try_delete.inc",
    "screen_myproofs.inc",
    "screen_myproofs_open.inc",
    "screen_myproofs_del.inc",
    "try_vars.inc",
    "screen_try.inc",
    "screen_try_notice.inc",
    "screen_try_key.inc",
    "screen_try_step.inc",
    "screen_try_apply.inc",
    "screen_try_replay.inc",
    "screen_try_scan.inc",
    "screen_try_list.inc",
    "screen_try_marks.inc",
    "screen_try_draw.inc",
    "screen_try_hyps.inc",
    "screen_try_part.inc",
    "screen_try_tree.inc",
    "screen_try_tree_move.inc",
    "screen_try_goal.inc",
    "screen_try_finish.inc",
    "screen_try_strings.inc",
];

/// The file page_try.inc includes that holds the page's stubs, whose labels a call may name, and the far call, which
/// holds no call of the page's own.
const STUBS_FILE: &str = "far_eg.inc";
const FAR_CALL_FILE: &str = "farcall.inc";

/// The calls, jumps and djnz the scan follows in page 4's files.
const SCANNED_OPERANDS: usize = 650;

/// Lines (file, line number, the reason) allowed to jump through a register, restart or make a bcall. None is.
const ALLOWED_JUMPS: [(&str, usize, &str); 0] = [];

/// The files `#include`d by `file`.
fn includes(file: &str) -> Vec<String> {
    source(file)
        .lines()
        .filter_map(|l| l.trim().strip_prefix("#include \""))
        .map(|rest| rest.split('"').next().unwrap().to_string())
        .collect()
}

/// The files page_try.inc includes, and the files those include in turn, are the scanned ones, with the stubs' file
/// and the far call named.
#[test]
fn the_scanned_files_are_every_file_page_4_includes() {
    let mut reached: BTreeSet<String> = BTreeSet::new();
    let mut todo: Vec<String> = includes("page_try.inc");
    while let Some(file) = todo.pop() {
        if file == STUBS_FILE || file == FAR_CALL_FILE || !reached.insert(file.clone()) {
            continue;
        }
        todo.extend(includes(&file));
    }
    let scanned: BTreeSet<String> = SCANNED.iter().map(|f| f.to_string()).collect();
    assert_eq!(
        reached, scanned,
        "the files page_try.inc reaches, and the scanned ones"
    );
    assert!(includes("page_try.inc").iter().any(|f| f == STUBS_FILE));
    assert!(includes("page_try.inc").iter().any(|f| f == FAR_CALL_FILE));
}

/// Page 4 takes no jump it cannot name and calls nothing off its page but through its stubs. In the scanned files, with
/// a leading `label:` stripped, mnemonics in any case and comment text skipped, a `jp (hl)`, `jp (ix)`, `jp (iy)`
/// (with or without the space), `rst` or bcall fails unless ALLOWED_JUMPS lists its line, and so does a `ret` after a
/// `push` with no `pop` between. Every other call, jump and djnz names a label defined in
/// the scanned files or in far_eg.inc, and the build's label file puts that label inside the bytes page 4 uses.
#[test]
fn page_4_calls_nothing_off_its_page_but_through_its_stubs() {
    let built = with_library();
    let stub_text = source(STUBS_FILE);
    let bodies: Vec<(&str, String)> = SCANNED.iter().map(|f| (*f, source(f))).collect();
    let mut labels: BTreeSet<&str> = stub_text.lines().filter_map(defined).collect();
    for (_, body) in &bodies {
        labels.extend(body.lines().filter_map(defined));
    }
    let page4_end = 0x4000 + built.used[4] as u16;
    let (mut scanned, mut eg, mut reader) = (0, BTreeSet::new(), BTreeSet::new());
    let mut builder_calls = 0;
    for (file, body) in &bodies {
        let mut pushed: Option<usize> = None;
        for (n, line) in body.lines().enumerate() {
            let code = instruction(line).to_ascii_lowercase();
            let code = code.trim();
            let end = code
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(code.len());
            let (op, rest) = code.split_at(end);
            if op.is_empty() {
                continue;
            }
            let operands: String = rest.split_whitespace().collect();
            if op == "push" {
                pushed = Some(n + 1);
            } else if op == "pop" {
                pushed = None;
            } else if let ("ret", Some(at)) = (op, pushed) {
                assert!(
                    ALLOWED_JUMPS.iter().any(|a| (a.0, a.1) == (*file, n + 1)),
                    "{file}:{}: `{code}` returns with the push at line {at} not popped",
                    n + 1
                );
            }
            let loose = op == "rst"
                || op == "bcall"
                || op == "b_call"
                || (op == "jp" && matches!(operands.as_str(), "(hl)" | "(ix)" | "(iy)"));
            if loose {
                assert!(
                    ALLOWED_JUMPS.iter().any(|a| (a.0, a.1) == (*file, n + 1)),
                    "{file}:{}: `{code}` jumps where the scan cannot follow",
                    n + 1
                );
                continue;
            }
            if !matches!(op, "call" | "jp" | "jr" | "djnz") {
                continue;
            }
            let target = operands.rsplit(',').next().unwrap();
            scanned += 1;
            assert!(
                labels.contains(target),
                "{file}:{}: `{code}` names {target}, which is no label of page 4's files",
                n + 1
            );
            let at = built
                .try_label(target)
                .unwrap_or_else(|| panic!("{file}:{}: the build has no label {target}", n + 1));
            assert!(
                (0x4000..page4_end).contains(&at),
                "{file}:{}: `{code}` goes to {at:04X}, outside page 4's bytes up to {page4_end:04X}",
                n + 1
            );
            if let Some(name) = target.strip_prefix("tyf_eg_") {
                eg.insert(name.to_string());
            }
            if target == "tyf_try_tokens" {
                builder_calls += 1;
            }
            if target.starts_with("tyf_lib_") {
                reader.insert(target.to_string());
            }
        }
    }
    let called: BTreeSet<&str> = eg.iter().map(String::as_str).collect();
    println!("{scanned} calls and jumps, engine stubs called {called:?}, reader stubs {reader:?}");
    assert_eq!(scanned, SCANNED_OPERANDS, "the calls and jumps scanned");
    let all: BTreeSet<&str> = ENTRIES.into_iter().collect();
    assert_eq!(called, all, "the screen calls every engine stub");
    let readers: BTreeSet<String> = [
        "tyf_lib_assertion_count",
        "tyf_lib_conclusion",
        "tyf_lib_pack",
        "tyf_lib_record",
        "tyf_lib_scan",
        "tyf_lib_symbol_name",
    ]
    .map(String::from)
    .into();
    assert_eq!(reader, readers, "the reader stubs the screen calls");
    assert_eq!(builder_calls, 1, "the screen calls the token builder once");
}

/// eg_wrappers.inc is, for each name of the list in turn, `tyw_eg_<name>:`, `ld ix, (TY_BASE)` and `jp eg_<name>`, and
/// nothing else but comments.
#[test]
fn the_wrappers_file_names_nothing_but_ty_base_and_the_twenty_one_entries() {
    let text = source("eg_wrappers.inc");
    let mut code = text
        .lines()
        .map(|l| l.split(';').next().unwrap().trim())
        .filter(|l| !l.is_empty());
    for name in ENTRIES {
        assert_eq!(code.next(), Some(format!("tyw_eg_{name}:").as_str()));
        assert_eq!(
            code.next().map(str::to_ascii_lowercase),
            Some("ld ix, (ty_base)".to_string()),
            "{name}"
        );
        assert_eq!(
            code.next(),
            Some(format!("jp eg_{name}").as_str()),
            "{name}"
        );
    }
    assert_eq!(code.next(), None, "the file has no other line");
}
