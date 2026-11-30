//! fm_drop writes the variables the store keeps and FM_SYMF besides the session's, on the mark
//! FM_OWNED and on FM_WALKED, and nothing on a refusal but the session and the open mark.

use crate::fixture;
use crate::put::*;
use crate::putwatch::*;
use crate::rig::*;
use crate::support::*;

const NOT_OPEN: u8 = 1;

fn constant(fm: &Fm, name: &str) -> u16 {
    fm.rig.label(name)
}

fn drops_what_header_says(mark: &str, walk: u8) {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    for c in callers() {
        let mut fm = holding(&bytes, &parts, c);
        fm.mark(mark);
        let what = format!("drop on {mark}");
        let (nw, tokens) = (fm.memory("FV_NW", 1)[0], fm.word("FV_NTOK"));
        assert_eq!(usize::from(nw), parts.len());
        assert_ne!(tokens, 0);
        assert!(fm.memory("FM_SYMF", 256).iter().any(|&b| b & 0x80 != 0));
        let w = watch(&mut fm, c, "FM_DROP", junk());
        the_callers_own(&w, &fm, c, 0, &what);
        assert_eq!(w.out.bc >> 8, 0, "{what}: B");
        let allowed = [
            session(&fm),
            store_vars(&fm),
            vec![var(&fm, "FM_SYMF", 256)],
        ]
        .concat();
        assert_no_stray(&w, &fm, &allowed, &what);
        for r in store_vars(&fm).iter().chain([&var(&fm, "FM_SYMF", 256)]) {
            assert!(w.changed_in(r), "{what}: {} was not written", r.name);
        }
        assert!(!w.wrote(&var(&fm, "FV_OPEN", 2)), "{what}: the open mark");
        assert_eq!(
            fm.memory("FV_OPEN", 2),
            constant(&fm, "FM_OPEN_MAGIC").to_le_bytes()
        );
        assert_eq!(fm.ready(), constant(&fm, "FM_OWNED"), "{what}: the mark");
        assert_eq!(fm.memory("FV_WALK", 1), [walk], "{what}: fv_walk");
        assert_eq!(fm.word("FV_TRE"), constant(&fm, "FM_TREES"));
        assert_eq!(fm.word("FV_TOKP"), constant(&fm, "FM_TOKENS"));
        assert_eq!(fm.word("FV_HDR"), constant(&fm, "FV_NOHDR"));
        assert_eq!(fm.memory("FV_NOHDR", 8), [0; 8]);
        assert_eq!(fm.memory("FV_LAST", 1), [0xFF]);
        assert_eq!(fm.memory("FV_CURN", 1), [0xFF]);
        assert_eq!(fm.memory("FM_SYMF", 256), vec![0; 256]);
        for var in ["FV_NW", "FV_NHYPS", "FV_COUNT", "FV_NTOK", "FV_NUSED"] {
            assert_eq!(fm.memory(var, 1), [0], "{what}: {var}");
        }
    }
}

#[test]
fn fm_drop_on_the_owned_mark_writes_the_store_variables_and_the_width_cache_only() {
    drops_what_header_says("FM_OWNED", 0);
}

#[test]
fn fm_drop_on_the_walked_mark_writes_the_same_and_sets_the_walk_byte() {
    drops_what_header_says("FM_WALKED", 1);
}

#[test]
fn fm_drop_refuses_a_closed_fm_and_writes_nothing_but_the_session_and_the_open_mark() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let label = |name: &str| u16::try_from(constant_of(WITH_FM.labels, name)).unwrap();
    let (ready, owned, walked) = (label("READY_MAGIC"), label("FM_OWNED"), label("FM_WALKED"));
    // The open mark cleared under each mark fm's session treats as its own, and each stranger.
    let cases: [(&str, u16, bool); 6] = [
        ("owned, never opened", owned, true),
        ("walked, never opened", walked, true),
        ("a stranger 0", 0, false),
        ("a stranger 5AA5", 0x5AA5, false),
        ("the kernel's ready mark", ready, false),
        ("one past the walk's", walked + 1, false),
    ];
    let mut seen = 0;
    for (what, mark, cleared) in cases {
        for c in callers() {
            let mut fm = holding(&bytes, &parts, c);
            if cleared {
                seed(&mut fm, "FV_OPEN", &[0, 0]);
            }
            fm.set_word("KV_READY", mark);
            let before = store(&mut fm);
            let symf = fm.memory("FM_SYMF", 256);
            let w = watch(&mut fm, c, "FM_DROP", junk());
            the_callers_own(&w, &fm, c, NOT_OPEN, what);
            assert_eq!(w.out.bc >> 8, 0, "{what}: B");
            let allowed = [session(&fm), vec![var(&fm, "FV_OPEN", 2)]].concat();
            assert_no_stray(&w, &fm, &allowed, what);
            assert_eq!(fm.memory("FV_OPEN", 2), [0, 0], "{what}: fm is closed");
            assert_eq!(fm.ready(), constant(&fm, "FM_OWNED"), "{what}: the mark");
            let after = store(&mut fm);
            assert_eq!(
                (&after.headers, &after.tokens, &after.trees, &after.rows),
                (&before.headers, &before.tokens, &before.trees, &before.rows),
                "{what}"
            );
            assert_eq!(fm.memory("FM_SYMF", 256), symf, "{what}: the width cache");
            assert_eq!(fm.memory("FV_NW", 1)[0] as usize, parts.len(), "{what}");
            seen += 1;
        }
    }
    assert_eq!(seen, 6 * 8);
}

#[test]
fn fm_drop_clears_every_byte_of_the_width_cache_including_the_last() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    for c in callers() {
        let mut fm = holding(&bytes, &parts, c);
        seed(&mut fm, "FM_SYMF", &[0x77; 256]);
        assert_eq!(fm.memory("FM_SYMF", 256), vec![0x77; 256], "seeded");
        let w = watch(&mut fm, c, "FM_DROP", junk());
        assert_eq!(w.out.status(), 0);
        let after = fm.memory("FM_SYMF", 256);
        let left = after.iter().filter(|&&b| b != 0).count();
        assert_eq!(
            left, 0,
            "{left} bytes of the width cache survive, the last is {:#x}",
            after[255]
        );
    }
}
