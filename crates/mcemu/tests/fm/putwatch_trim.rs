//! fm_trim writes the counters of the store, fv_tre and the selection besides the session's, never
//! a node row, a token record, a header or a tree, and nothing at all on a refusal.

use crate::fixture;
use crate::put::*;
use crate::putwatch::*;
use crate::rig::*;
use crate::support::*;

const NOT_OPEN: u8 = 1;
const INDEX: u8 = 7;

fn trim_regs(e: u16) -> Regs {
    Regs { de: e, ..junk() }
}

/// What the header says a trim at `e` leaves, worked out from the headers and the trees as the
/// store holds them before the call: (token end, tokens, tree end, first free node row).
fn mirror(fm: &mut Fm, e: usize) -> (u16, u16, u16, u16) {
    let hdr = fm.memory("FM_HDR", 8 * 32);
    let word = |at: usize| u16::from_le_bytes([hdr[at], hdr[at + 1]]);
    let tokens = word(8 * e);
    let trees = fm.memory("FM_TREES", 0x300);
    let mut tre = fm.rig.label("FM_TREES");
    for _ in 0..e {
        let at = usize::from(tre - fm.rig.label("FM_TREES"));
        tre += 2 + u16::from_le_bytes([trees[at], trees[at + 1]]);
    }
    (
        tokens,
        (tokens - fm.rig.label("FM_TOKENS")) / 4,
        tre,
        word(8 * e + 4),
    )
}

#[test]
fn a_trim_at_each_index_writes_the_counters_and_the_selection_and_no_row_record_or_tree() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let mut cut = 0;
    for e in 0..parts.len() {
        for c in callers() {
            let mut fm = holding(&bytes, &parts, c);
            let what = format!("trim at {e}");
            let (tokp, ntok, tre, used) = mirror(&mut fm, e);
            let symf = fm.memory("FM_SYMF", 256);
            let w = watch(&mut fm, c, "FM_TRIM", trim_regs(e as u16));
            the_callers_own(&w, &fm, c, 0, &what);
            assert_eq!(usize::from(w.out.bc >> 8), e, "{what}: the statements left");
            let mut names = vec![
                ("FV_NW", 1),
                ("FV_NTOK", 2),
                ("FV_TOKP", 2),
                ("FV_NUSED", 2),
                ("FV_NHYPS", 1),
                ("FV_CURN", 1),
                ("FV_TRE", 2),
                ("FV_HDR", 2),
                ("FV_COUNT", 1),
                ("FV_GEN", 1),
            ];
            if e == 0 {
                names.extend([("FV_LAST", 1), ("FV_NOHDR", 8)]);
            } else {
                names.extend([("FV_K", 1), ("FV_TOK", 2)]);
            }
            let regions: Vec<Region> = names.iter().map(|&(n, l)| var(&fm, n, l)).collect();
            let allowed = [session(&fm), regions.clone()].concat();
            assert_no_stray(&w, &fm, &allowed, &what);
            for r in &regions {
                assert!(w.wrote(r), "{what}: {} was not written", r.name);
            }
            assert!(!w.wrote(&var(&fm, "FV_WALK", 1)), "{what}: fv_walk");
            assert!(!w.wrote(&var(&fm, "FV_OPEN", 2)), "{what}: the open mark");
            assert_eq!(w.wrote(&var(&fm, "FV_LAST", 1)), e == 0, "{what}: fv_last");
            assert!(
                !w.wrote(&var(&fm, "FM_SYMF", 256)),
                "{what}: the width cache"
            );
            assert_eq!(fm.memory("FM_SYMF", 256), symf);
            assert_eq!(fm.memory("FV_WALK", 1), [7], "{what}: fv_walk is kept");
            assert_eq!(fm.memory("FV_NW", 1), [e as u8], "{what}");
            assert_eq!(fm.word("FV_TOKP"), tokp, "{what}: the token end");
            assert_eq!(fm.word("FV_NTOK"), ntok, "{what}: the token count");
            assert_eq!(fm.word("FV_TRE"), tre, "{what}: the tree end");
            assert_eq!(fm.memory("FV_CURN", 1), [0xFF], "{what}: the cursor");
            let selected = if e == 0 {
                fm.rig.label("FV_NOHDR")
            } else {
                fm.rig.label("FM_HDR")
            };
            assert_eq!(fm.word("FV_HDR"), selected, "{what}: the selection");
            assert_eq!(fm.word("FV_NUSED"), if e == 0 { 0 } else { used }, "{what}");
            assert_eq!(fm.memory("FV_NHYPS", 1)[0], e.saturating_sub(1) as u8);
            if e == 0 {
                assert_eq!(fm.memory("FV_LAST", 1), [0xFF]);
                assert_eq!(fm.memory("FV_NOHDR", 8), [0; 8]);
            } else {
                assert_eq!(fm.memory("FV_LAST", 1), [0], "{what}: fv_last");
            }
            cut += 1;
        }
    }
    assert_eq!(cut, parts.len() * 8);
}

#[test]
fn a_trim_refused_for_its_index_or_its_store_writes_nothing_but_the_session() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let n = parts.len() as u16;
    let mut seen = 0;
    for c in callers() {
        for e in [n, n + 1, 31, 32, 0xFF] {
            let mut fm = holding(&bytes, &parts, c);
            let before = store(&mut fm);
            let w = watch(&mut fm, c, "FM_TRIM", trim_regs(e));
            the_callers_own(&w, &fm, c, INDEX, &format!("index {e}"));
            assert_eq!(w.out.bc >> 8, 0, "index {e}: B");
            let allowed = [session(&fm), vec![var(&fm, "FV_GEN", 1)]].concat();
            assert_no_stray(&w, &fm, &allowed, &format!("index {e}"));
            assert_eq!(store(&mut fm), before, "index {e}");
            seen += 1;
        }
        // An empty store has no index, and a store a load filled is not one of put statements.
        let mut fm = holding(&bytes, &parts, c);
        assert_eq!(fm.drop_all().status(), 0);
        let before = store(&mut fm);
        let w = watch(&mut fm, c, "FM_TRIM", trim_regs(0));
        the_callers_own(&w, &fm, c, INDEX, "an empty store");
        let allowed = [session(&fm), vec![var(&fm, "FV_GEN", 1)]].concat();
        assert_no_stray(&w, &fm, &allowed, "an empty store");
        assert_eq!(store(&mut fm), before);
        let mut fm = Fm::bare_in(&bytes, c.port7);
        assert_eq!(fm.open().status(), 0);
        let a = number_of(&bytes, "ax-mp");
        assert_eq!(fm.assertion(a).status(), 0);
        assert_ne!(fm.memory("FV_LAST", 1), [0], "a loaded store");
        let before = store(&mut fm);
        for e in 0..2 {
            let w = watch(&mut fm, c, "FM_TRIM", trim_regs(e));
            the_callers_own(&w, &fm, c, INDEX, "a loaded store");
            let allowed = [session(&fm), vec![var(&fm, "FV_GEN", 1)]].concat();
            assert_no_stray(&w, &fm, &allowed, "a loaded store");
            assert_eq!(store(&mut fm), before);
            seen += 2;
        }
    }
    assert_eq!(seen, 8 * 9);
}

#[test]
fn a_trim_on_a_closed_fm_is_refused_and_writes_nothing_but_the_session_and_the_open_mark() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let mut seen = 0;
    let walked = u16::try_from(constant_of(WITH_FM.labels, "FM_WALKED")).unwrap();
    for (what, mark) in [("walked", walked), ("a stranger", 0x5AA5), ("zero", 0)] {
        for c in callers() {
            let mut fm = holding(&bytes, &parts, c);
            fm.set_word("KV_READY", mark);
            let before = store(&mut fm);
            let w = watch(&mut fm, c, "FM_TRIM", trim_regs(1));
            the_callers_own(&w, &fm, c, NOT_OPEN, what);
            let allowed = [session(&fm), vec![var(&fm, "FV_OPEN", 2)]].concat();
            assert_no_stray(&w, &fm, &allowed, what);
            assert_eq!(fm.memory("FV_OPEN", 2), [0, 0]);
            let after = store(&mut fm);
            assert_eq!(
                (&after.headers, &after.tokens),
                (&before.headers, &before.tokens)
            );
            assert_eq!(fm.memory("FV_NW", 1)[0] as usize, parts.len(), "{what}");
            seen += 1;
        }
    }
    assert_eq!(seen, 24);
}
