//! The Try page's stubs into the engine, the wrappers they call on the kernel page and the engine's entries the
//! wrappers jump to, and the stubs between the entry page and page 4, against bytes the test states.

use crate::app::*;
use crate::realos::BASE;
use crate::stubs::ROUTINE_BYTES;
use crate::stubs_job::{defined, source};
use crate::stubs_scan::SCANNED;

/// The engine's entries the Try screen calls, by the name after `eg_`, written here and not read from the app.
pub const ENTRIES: [&str; 20] = [
    "start",
    "open",
    "replay",
    "undo",
    "save",
    "restore",
    "apply",
    "close",
    "log_start",
    "log_append",
    "log_screen",
    "following",
    "goal",
    "hyp",
    "counts",
    "resolve",
    "unbound",
    "try",
    "row",
    "row_of",
];

/// The engine's entries that have a stub and a wrapper and that no screen calls yet.
pub const UNCALLED: [&str; 1] = ["finish"];

/// The word the wrappers load IX from: TRY_VARS (89CBh) and 2.
pub const TY_BASE: u16 = 0x89CD;

/// The engine assembled with the kernel and the check job before it, from the same sources and the same origin as the
/// app's page 3 (tests/routines/eg_placed.z80).
pub const EG_PLACED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/eg_placed.bin"));

/// `ld ix, target` and `jp via`.
pub fn stub(target: u16, via: u16) -> [u8; 7] {
    let [t0, t1] = target.to_le_bytes();
    let [v0, v1] = via.to_le_bytes();
    [0xDD, 0x21, t0, t1, 0xC3, v0, v1]
}

/// The labels of the build that start with `prefix`, lower case, with the prefix cut.
fn named(built: &Built, prefix: &str) -> Vec<String> {
    let mut found: Vec<String> = built
        .labels
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .filter_map(|(key, _)| {
            key.to_ascii_lowercase()
                .strip_prefix(prefix)
                .map(String::from)
        })
        .collect();
    found.sort_unstable();
    found
}

/// Every stub and wrapper the app has is on the list, and every name of the list has a stub, a wrapper and an entry.
#[test]
fn the_apps_engine_stubs_and_wrappers_are_those_of_the_lists() {
    let built = with_library();
    let mut want: Vec<String> = ENTRIES
        .iter()
        .chain(&UNCALLED)
        .map(|e| e.to_string())
        .collect();
    want.sort_unstable();
    assert_eq!(named(built, "tyf_eg_"), want, "the stubs of page 4");
    assert_eq!(named(built, "tyw_eg_"), want, "the wrappers of page 3");
    for name in ENTRIES.iter().chain(&UNCALLED) {
        for label in [
            format!("tyf_eg_{name}"),
            format!("tyw_eg_{name}"),
            format!("eg_{name}"),
        ] {
            assert!(
                built.try_label(&label).is_some(),
                "the build has no {label}"
            );
        }
    }
    assert_eq!(built.label("TY_BASE"), TY_BASE, "TY_BASE");
}

/// A stub is `ld ix, its wrapper` and `jp far_page3` on page 4, a wrapper `ld ix, (TY_BASE)` and `jp` the entry of its
/// name on page 3, and the entry's first bytes are the engine assembled alone.
#[test]
fn each_engine_stub_loads_its_wrapper_which_loads_ix_and_jumps_to_its_entry() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let page = |n: u8| &pages[usize::from(BASE - n)];
    let [b0, b1] = TY_BASE.to_le_bytes();
    for name in ENTRIES.iter().chain(&UNCALLED) {
        let at = |label: String| usize::from(built.label(&label) - 0x4000);
        let from = at(format!("tyf_eg_{name}"));
        let wrapper = built.label(&format!("tyw_eg_{name}"));
        assert_eq!(
            page(TRY_PAGE)[from..from + 7],
            stub(wrapper, built.label("far_page3")),
            "tyf_eg_{name}"
        );
        let from = at(format!("tyw_eg_{name}"));
        let [e0, e1] = built.label(&format!("eg_{name}")).to_le_bytes();
        assert_eq!(
            page(KERNEL_PAGE)[from..from + 7],
            [0xDD, 0x2A, b0, b1, 0xC3, e0, e1],
            "tyw_eg_{name}"
        );
        let from = at(format!("eg_{name}"));
        let own = &EG_PLACED[from..from + ROUTINE_BYTES];
        assert_ne!(own, [0; ROUTINE_BYTES], "eg_{name} has code in the image");
        assert_eq!(
            &page(KERNEL_PAGE)[from..from + ROUTINE_BYTES],
            own,
            "eg_{name} on the kernel page is the bytes of the engine assembled alone"
        );
        assert_ne!(
            &page(DATA_PAGE)[from..from + ROUTINE_BYTES],
            own,
            "eg_{name}'s address on the data page is other code"
        );
    }
}

/// The two stubs of far_eg.inc that reach the data page, the reader's record and the goal's token builder, load their
/// routine and go through far_page2.
#[test]
fn page_4s_record_and_token_builder_stubs_load_their_routine_and_go_through_far_page2() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    for (stub_name, routine) in [
        ("tyf_lib_record", "lib_record"),
        ("tyf_try_tokens", "try_tokens"),
    ] {
        let at = usize::from(built.label(stub_name) - 0x4000);
        assert_eq!(
            pages[usize::from(BASE - TRY_PAGE)][at..at + 7],
            stub(built.label(routine), built.label("far_page2")),
            "{stub_name}"
        );
    }
}

/// The six stubs of the entry page that go to page 4 load their routine and go through far_page4: the four of a
/// screen's table, ts_close and the Try notice's text.
#[test]
fn the_entry_pages_six_stubs_into_page_4_load_their_routine_and_go_through_far_page4() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let listed = [
        ("try_enter_far", "try_enter"),
        ("try_draw_far", "try_draw"),
        ("try_key_far", "try_key"),
        ("try_idle_far", "try_idle"),
        ("far_ts_close", "ts_close"),
        ("far_try_notice_text", "try_notice_text"),
    ];
    for (stub_name, routine) in listed {
        let at = usize::from(built.label(stub_name) - 0x4000);
        assert_eq!(
            pages[0][at..at + 7],
            stub(built.label(routine), built.label("far_page4")),
            "{stub_name}"
        );
        let routine_at = built.label(routine);
        assert!(
            (0x4000..0x4000 + built.used[TRY_PAGE_INDEX] as u16).contains(&routine_at),
            "{routine} is on page 4's bytes"
        );
    }
}

/// Where page 4's byte count is among the build's, in the order pages.inc assembles them.
const TRY_PAGE_INDEX: usize = 4;

/// Every FAR_JUMP_ line of page 4's sources in the order the scan reads them, with the label before it, the macro's page
/// and the routine it names, written here and not read from the sources.
const FAR_JUMPS: [(&str, &str, &str); 58] = [
    ("ts_far_find", "ENTRY", "ts_os_find"),
    ("ts_far_enough", "ENTRY", "ts_os_enough"),
    ("ts_far_create", "ENTRY", "ts_os_create"),
    ("ts_far_delete", "ENTRY", "ts_os_delete"),
    ("ts_far_insert", "ENTRY", "ts_os_insert"),
    ("ts_far_cut", "ENTRY", "ts_os_cut"),
    ("tyf_ui_clear", "DRAW", "ui_clear"),
    ("tyf_ui_title", "DRAW", "ui_title"),
    ("tyf_ui_text", "DRAW", "ui_text"),
    ("tyf_ui_text_centered", "DRAW", "ui_text_centered"),
    ("tyf_ui_soft_keys", "DRAW", "ui_soft_keys"),
    ("tyf_ui_text_width", "DRAW", "ui_text_width"),
    ("tyf_ui_invert_row", "DRAW", "ui_invert_row"),
    ("tyf_ui_truncate", "DRAW", "ui_truncate"),
    ("tyf_ui_clear_rows", "DRAW", "ui_clear_rows"),
    ("tyf_ui_shift_rows", "DRAW", "ui_shift_rows"),
    ("tyf_fm_open", "DRAW", "fm_open"),
    ("tyf_fm_drop", "DRAW", "fm_drop"),
    ("tyf_fm_trim", "DRAW", "fm_trim"),
    ("tyf_fm_put", "DRAW", "fm_put"),
    ("tyf_fm_fit", "DRAW", "fm_fit"),
    ("tyf_fm_clip", "DRAW", "fm_clip"),
    ("tyf_fm_draw", "DRAW", "fm_draw"),
    ("tyf_fm_statement", "DRAW", "fm_statement"),
    ("tyf_lib_conclusion", "DATA", "lib_conclusion"),
    ("tyf_lib_symbol_name", "DATA", "lib_symbol_name"),
    ("tyf_label", "ENTRY", "list_label_text"),
    ("tyf_room", "ENTRY", "list_room"),
    ("tyf_dec", "ENTRY", "app_dec16"),
    ("tyf_push", "ENTRY", "screen_push_param"),
    ("tyf_store_get_own", "ENTRY", "store_get_own"),
    ("tyf_lib_assertion_count", "DATA", "lib_assertion_count"),
    ("tyf_ui_list_row", "DRAW", "ui_list_row"),
    ("tyf_eg_start", "KERNEL", "tyw_eg_start"),
    ("tyf_eg_open", "KERNEL", "tyw_eg_open"),
    ("tyf_eg_replay", "KERNEL", "tyw_eg_replay"),
    ("tyf_eg_undo", "KERNEL", "tyw_eg_undo"),
    ("tyf_eg_save", "KERNEL", "tyw_eg_save"),
    ("tyf_eg_restore", "KERNEL", "tyw_eg_restore"),
    ("tyf_eg_apply", "KERNEL", "tyw_eg_apply"),
    ("tyf_eg_close", "KERNEL", "tyw_eg_close"),
    ("tyf_eg_log_start", "KERNEL", "tyw_eg_log_start"),
    ("tyf_eg_log_append", "KERNEL", "tyw_eg_log_append"),
    ("tyf_eg_log_screen", "KERNEL", "tyw_eg_log_screen"),
    ("tyf_eg_following", "KERNEL", "tyw_eg_following"),
    ("tyf_eg_goal", "KERNEL", "tyw_eg_goal"),
    ("tyf_eg_hyp", "KERNEL", "tyw_eg_hyp"),
    ("tyf_eg_counts", "KERNEL", "tyw_eg_counts"),
    ("tyf_eg_resolve", "KERNEL", "tyw_eg_resolve"),
    ("tyf_eg_unbound", "KERNEL", "tyw_eg_unbound"),
    ("tyf_eg_try", "KERNEL", "tyw_eg_try"),
    ("tyf_eg_row", "KERNEL", "tyw_eg_row"),
    ("tyf_eg_row_of", "KERNEL", "tyw_eg_row_of"),
    ("tyf_eg_finish", "KERNEL", "tyw_eg_finish"),
    ("tyf_lib_record", "DATA", "lib_record"),
    ("tyf_lib_scan", "DATA", "lib_scan"),
    ("tyf_lib_pack", "DATA", "lib_pack"),
    ("tyf_try_tokens", "DATA", "try_tokens"),
];

/// The far entry each FAR_JUMP_ macro writes.
fn far_entry_of(kind: &str) -> &'static str {
    match kind {
        "ENTRY" => "far_page0",
        "DRAW" => "far_page1",
        "DATA" => "far_page2",
        "KERNEL" => "far_page3",
        other => panic!("{other} is no page 4 jump"),
    }
}

/// The FAR_JUMP_ lines of the sources of page 4 are the list's, line for line.
#[test]
fn the_far_jump_lines_of_page_4_are_the_list_written_here() {
    let mut found: Vec<(String, String, String)> = Vec::new();
    for file in SCANNED.into_iter().chain(["far_eg.inc"]) {
        let mut label = String::new();
        for line in source(file).lines() {
            let code = line.split(';').next().unwrap().trim();
            if let Some(rest) = code.strip_prefix("FAR_JUMP_") {
                let (kind, arg) = rest.split_once('(').unwrap();
                found.push((
                    label.clone(),
                    kind.to_string(),
                    arg.trim_end_matches(')').to_string(),
                ));
            } else if let Some(name) = defined(code) {
                label = name.to_string();
            }
        }
    }
    let listed: Vec<(String, String, String)> = FAR_JUMPS
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
    assert_eq!(found, listed, "the sources' lines and the list");
}

/// Each of them assembles to `ld ix, routine` and `jp` its macro's far entry.
#[test]
fn each_far_jump_of_page_4_loads_its_routine_and_jumps_to_its_macros_page() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let page = &pages[usize::from(BASE - TRY_PAGE)];
    for (label, kind, routine) in FAR_JUMPS {
        let at = usize::from(built.label(label) - 0x4000);
        assert_eq!(
            page[at..at + 7],
            stub(built.label(routine), built.label(far_entry_of(kind))),
            "{label}"
        );
    }
}
