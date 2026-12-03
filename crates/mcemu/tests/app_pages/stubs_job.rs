//! The check job on the app's page 3: its stubs to the store and the reader, its extent against the
//! image the same sources assemble to at that origin, and the calls its sources make.

use crate::app::*;
use crate::realos::BASE;
use crate::stubs::JOB_PLACED;
use std::collections::BTreeSet;

/// The stubs standing on the kernel page for the check job, `ckfar_<routine>`, and the far entry
/// each goes through: the store is on the entry page, the reader on the data page.
const JOB_STUBS: [(&str, &str); 11] = [
    ("store_has", "far_page0"),
    ("store_open", "far_page0"),
    ("store_get_next", "far_page0"),
    ("store_count_ends", "far_page0"),
    ("store_count_to", "far_page0"),
    ("store_set_next", "far_page0"),
    ("store_next_zero", "far_page0"),
    ("store_all_ones", "far_page0"),
    ("store_set", "far_page0"),
    ("lib_read", "far_page2"),
    ("lib_assertion_count", "far_page2"),
];

/// The kernel entries the job calls on its own page.
const KERNEL_ENTRIES: [&str; 6] = [
    "kernel_reset",
    "kernel_init",
    "kernel_crc_begin",
    "kernel_crc_chunk",
    "kernel_verify",
    "kernel_refs",
];

pub fn source(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// Every stub of the check job on the kernel page loads its routine and jumps to the far entry of the
/// routine's page.
#[test]
fn every_stub_of_the_check_job_loads_its_routine_and_jumps_to_that_routines_page() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let page3 = &pages[usize::from(BASE - KERNEL_PAGE)];
    let listed = source("far_job.inc")
        .lines()
        .filter(|l| l.starts_with("FAR_ENTRY_ENTRY(") || l.starts_with("FAR_DATA_ENTRY("))
        .count();
    assert_eq!(listed, JOB_STUBS.len(), "a stub for every line of the list");
    let ours = built
        .labels
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .filter(|(key, _)| key.to_ascii_lowercase().starts_with("ckfar_"))
        .count();
    assert_eq!(
        ours,
        JOB_STUBS.len(),
        "the labels the job's stubs are named by"
    );
    for (routine, far) in JOB_STUBS {
        let at = usize::from(built.label(&format!("ckfar_{routine}")) - 0x4000);
        let [t0, t1] = built.label(routine).to_le_bytes();
        let [j0, j1] = built.label(far).to_le_bytes();
        assert_eq!(
            page3[at..at + 7],
            [0xDD, 0x21, t0, t1, 0xC3, j0, j1],
            "ckfar_{routine}"
        );
    }
}

/// The job's whole extent on page 3, from check_begin to check_job_end, is the bytes the same
/// sources assemble to at the same origin. That shows the page places the job where its own
/// addresses say, with the padding, include order and macro state it assumes; the job's code is
/// the same source in both, so the compare says nothing about what the code does.
#[test]
fn the_check_job_on_page_3_is_the_bytes_its_sources_assemble_to_at_that_origin() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let start = usize::from(built.label("check_begin") - 0x4000);
    let end = usize::from(built.label("check_job_end") - 0x4000);
    assert!(end - start > 600, "the job is {} bytes", end - start);
    let page = |n: u8| &pages[usize::from(BASE - n)][start..end];
    assert_eq!(page(KERNEL_PAGE), &JOB_PLACED[start..end], "page 3");
    assert_ne!(page(DATA_PAGE), &JOB_PLACED[start..end], "the data page");
    assert!(
        JOB_PLACED[start..end].iter().any(|&b| b != 0),
        "the image has the job"
    );
}

/// The instruction of a line of source: the text after a leading `label:` and before a comment.
pub fn instruction(line: &str) -> &str {
    let code = line.split(';').next().unwrap().trim();
    match code.split_once(':') {
        Some((name, rest)) if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
            rest.trim()
        }
        _ => code,
    }
}

/// The label a line of source defines, if it does.
pub fn defined(line: &str) -> Option<&str> {
    let name = line.split(';').next().unwrap().split_once(':')?.0.trim();
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then_some(name)
}

/// Lines of the job's two files (file, line number, the reason) allowed to jump through a register,
/// restart or make a bcall. None is.
const ALLOWED_JUMPS: [(&str, usize, &str); 0] = [];

/// The job takes no jump it cannot name and no call off its page but through its stubs. In
/// check.inc and check_step.inc, with a leading `label:` stripped, mnemonics in any case and comment
/// text skipped, a `jp (hl)`, `jp (ix)`, `jp (iy)`, `rst` or bcall fails unless ALLOWED_JUMPS lists
/// its line. Every other call, jump and djnz names a label of those two files, a ckfar stub or a
/// kernel entry, and the build's label file puts that label on page 3's range, 4000h to 7FFFh and
/// inside the bytes the page uses, or in RAM, 8000h and up.
#[test]
fn the_check_job_calls_nothing_off_its_page_but_through_its_stubs() {
    let built = with_library();
    let files = [
        ("check.inc", source("check.inc")),
        ("check_step.inc", source("check_step.inc")),
    ];
    let text = format!("{}{}", files[0].1, files[1].1);
    let labels: BTreeSet<&str> = text.lines().filter_map(defined).collect();
    let stubs: BTreeSet<String> = JOB_STUBS.iter().map(|s| format!("ckfar_{}", s.0)).collect();
    let page3_end = 0x4000 + built.used[usize::from(BASE - KERNEL_PAGE)] as u16;
    let mut scanned = 0;
    let mut through_stubs = BTreeSet::new();
    for (file, body) in &files {
        for (n, line) in body.lines().enumerate() {
            let code = instruction(line).to_ascii_lowercase();
            let mut words = code.split_whitespace();
            let Some(op) = words.next() else { continue };
            let operands: String = words.collect();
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
            let named = labels.contains(target)
                || stubs.contains(target)
                || KERNEL_ENTRIES.contains(&target);
            assert!(
                named,
                "{file}:{}: `{code}` is not a label of the job, a stub or a kernel entry",
                n + 1
            );
            let at = built
                .try_label(target)
                .unwrap_or_else(|| panic!("{file}:{}: the build has no label {target}", n + 1));
            assert!(
                (0x4000..page3_end).contains(&at) || at >= 0x8000,
                "{file}:{}: `{code}` goes to {at:04X}, outside page 3's {page3_end:04X} bytes and RAM",
                n + 1
            );
            if stubs.contains(target) {
                through_stubs.insert(target.to_string());
            }
        }
    }
    assert!(scanned > 60, "{scanned} calls and jumps scanned");
    assert_eq!(through_stubs, stubs, "the job calls every stub it has");
    for entry in KERNEL_ENTRIES {
        assert!(
            text.contains(&format!("call {entry}")),
            "the job calls {entry}"
        );
        assert!(
            built.label(entry) > 0x4000,
            "{entry} is an address on the kernel's page"
        );
    }
}
