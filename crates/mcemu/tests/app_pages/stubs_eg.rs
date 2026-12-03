//! The Try page's stubs into the engine, the wrappers they call on the kernel page and the engine's entries the
//! wrappers jump to, and the stubs between the entry page and page 4, against bytes the test states.

use crate::app::*;
use crate::realos::BASE;
use crate::stubs::ROUTINE_BYTES;

/// The engine's entries the Try screen calls, by the name after `eg_`, written here and not read from the app.
pub const ENTRIES: [&str; 16] = [
    "start",
    "open",
    "replay",
    "undo",
    "save",
    "restore",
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
];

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
fn the_apps_engine_stubs_and_wrappers_are_the_sixteen_of_the_list() {
    let built = with_library();
    let mut want: Vec<String> = ENTRIES.iter().map(|e| e.to_string()).collect();
    want.sort_unstable();
    assert_eq!(named(built, "tyf_eg_"), want, "the stubs of page 4");
    assert_eq!(named(built, "tyw_eg_"), want, "the wrappers of page 3");
    for name in ENTRIES {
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
    for name in ENTRIES {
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

/// The two reader stubs of page 4 load their routine and go through far_page2.
#[test]
fn page_4s_two_reader_stubs_load_their_routine_and_go_through_far_page2() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    for (stub_name, routine) in [
        ("tyf_lib_record", "lib_record"),
        ("tyf_lib_symbol_counts", "lib_symbol_counts"),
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
            (0x4000..0x4000 + built.used[usize::from(TRY_PAGE_INDEX)] as u16).contains(&routine_at),
            "{routine} is on page 4's bytes"
        );
    }
}

/// Where page 4's byte count is among the build's, in the order pages.inc assembles them.
const TRY_PAGE_INDEX: usize = 4;
