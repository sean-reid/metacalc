//! fm_put writes the store's counters, one header slot, the records of its tokens, the tree's
//! length word and the cache entries of the symbols it measured besides the session's; a refused
//! put changes the store in none of them.

use crate::errors::make_symbols_wide;
use crate::fixture;
use crate::put::*;
use crate::putwatch::*;
use crate::rig::*;
use crate::support::*;

const NOT_OPEN: u8 = 1;
const BAD: u8 = 6;
const LIMIT: u8 = 10;

/// The variables a load works in, and the extra two a measure of a symbol uses.
pub fn load_temps(fm: &Fm, measuring: bool) -> Vec<Region> {
    let mut names = vec![("FV_I", 1), ("FV_IP", 2), ("FV_PREV", 1), ("FV_ID", 1)];
    if measuring {
        names.extend([("FV_TMP", 1), ("FV_BYTE", 1), ("FV_END", 2)]);
    }
    names.iter().map(|&(n, l)| var(fm, n, l)).collect()
}

fn counters(fm: &Fm) -> Vec<Region> {
    [
        ("FV_NW", 1),
        ("FV_NTOK", 2),
        ("FV_TOKP", 2),
        ("FV_NHYPS", 1),
        ("FV_LAST", 1),
        ("FV_TRE", 2),
        ("FV_GEN", 1),
    ]
    .map(|(n, l)| var(fm, n, l))
    .into()
}

fn staged(fm: &mut Fm, part: &(Vec<u8>, Vec<u8>)) -> Regs {
    Regs {
        a: 0x55,
        de: 0x5555,
        ..fm.stage_put(&part.0, &part.1)
    }
}

fn cache(fm: &Fm, ids: &[u8]) -> Vec<Region> {
    let (w, f) = (fm.rig.label("FM_SYMW"), fm.rig.label("FM_SYMF"));
    ids.iter()
        .flat_map(|&i| {
            [
                spot("symw", w + u16::from(i), 1),
                spot("symf", f + u16::from(i), 1),
            ]
        })
        .collect()
}

fn accepted(bytes: &[u8], parts: &[(Vec<u8>, Vec<u8>)], at: usize, cold: bool) {
    let part = &parts[at];
    let mut ids = part.0.clone();
    ids.sort_unstable();
    ids.dedup();
    for c in callers() {
        let mut fm = Fm::bare_in(bytes, c.port7);
        assert_eq!(fm.open().status(), 0);
        assert_eq!(fm.drop_all().status(), 0);
        for earlier in &parts[..at] {
            assert_eq!(fm.put(&earlier.0, &earlier.1).status(), 0);
        }
        if !cold {
            assert_eq!(fm.put(&part.0, &part.1).status(), 0);
            assert!(
                ids.iter()
                    .all(|&i| fm.memory("FM_SYMF", 256)[usize::from(i)] & 0x80 != 0)
            );
        }
        let what = format!("put {at}, cache {}", if cold { "cold" } else { "warm" });
        let regs = staged(&mut fm, part);
        let (nw, ntok, tokp, tre) = (
            fm.memory("FV_NW", 1)[0],
            fm.word("FV_NTOK"),
            fm.word("FV_TOKP"),
            fm.word("FV_TRE"),
        );
        let cold_ids = if cold {
            ids.iter()
                .copied()
                .filter(|&i| fm.memory("FM_SYMF", 256)[usize::from(i)] & 0x80 == 0)
                .collect()
        } else {
            Vec::new()
        };
        assert_eq!(cold_ids.is_empty(), !cold, "{what}: the cache's state");
        let w = watch(&mut fm, c, "FM_PUT", regs);
        the_callers_own(&w, &fm, c, 0, &what);
        assert_eq!(usize::from(w.out.bc >> 8), usize::from(nw) + 1, "{what}: B");
        let slot = spot(
            "the header slot",
            fm.rig.label("FM_HDR") + 8 * u16::from(nw),
            8,
        );
        let records = spot("the records", tokp, 4 * part.0.len());
        let length = spot("the tree's length word", tre, 2);
        let mut allowed = [
            session(&fm),
            counters(&fm),
            load_temps(&fm, cold),
            vec![slot.clone(), records.clone(), length.clone()],
        ]
        .concat();
        if cold {
            allowed.extend(cache(&fm, &cold_ids));
            allowed.push(glyph_copy(&fm));
        }
        assert_no_stray(&w, &fm, &allowed, &what);
        for r in [&slot, &records, &length] {
            assert!(w.changed_in(r), "{what}: {} was not written", r.name);
        }
        let word_at = usize::from(tre - SPARE_BASE);
        let page = fm.rig.m.ram_page(SPARE_PAGE);
        assert_eq!(
            u16::from_le_bytes([page[word_at], page[word_at + 1]]),
            part.1.len() as u16,
            "{what}: the length word"
        );
        for r in cache(&fm, &cold_ids) {
            assert!(w.changed_in(&r), "{what}: a measured symbol's cache entry");
        }
        for name in ["FV_NW", "FV_NTOK", "FV_TOKP", "FV_TRE", "FV_NHYPS"] {
            assert!(w.wrote(&var(&fm, name, 1)), "{what}: {name}");
        }
        assert_eq!(w.wrote(&var(&fm, "FV_LAST", 1)), nw == 0, "{what}: fv_last");
        assert_eq!(w.wrote(&glyph_copy(&fm)), cold, "{what}: the glyph copy");
        assert_eq!(fm.memory("FV_NW", 1)[0], nw + 1, "{what}");
        assert_eq!(fm.word("FV_NTOK"), ntok + part.0.len() as u16, "{what}");
        assert_eq!(fm.word("FV_TOKP"), tokp + 4 * part.0.len() as u16, "{what}");
        assert_eq!(fm.word("FV_TRE"), tre + 2 + part.1.len() as u16, "{what}");
        assert_eq!(fm.memory("FV_NHYPS", 1)[0], nw, "{what}");
        let header = fm.memory("FM_HDR", 8 * usize::from(nw) + 8);
        let header = &header[8 * usize::from(nw)..];
        let want = [
            tokp.to_le_bytes()[0],
            tokp.to_le_bytes()[1],
            part.0.len() as u8,
            0,
            0,
            0,
            0xFE,
            0,
        ];
        assert_eq!(header, want, "{what}: the header");
        assert_eq!(
            fm.memory("FV_LAST", 1),
            [0],
            "{what}: the first put is the conclusion"
        );
    }
}

#[test]
fn a_put_with_a_cold_width_cache_writes_its_slot_records_length_word_and_the_cache_it_measured() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    for at in 0..parts.len() {
        accepted(&bytes, &parts, at, true);
    }
}

#[test]
fn a_put_with_a_warm_width_cache_writes_no_cache_entry_and_never_the_glyph_copy() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    for at in 0..parts.len() {
        accepted(&bytes, &parts, at, false);
    }
}

/// A store of `count` statements of the first of `parts`, and the caller around it.
fn small(bytes: &[u8], c: Caller, part: &(Vec<u8>, Vec<u8>), count: usize) -> Fm {
    let mut fm = Fm::bare_in(bytes, c.port7);
    assert_eq!(fm.open().status(), 0);
    assert_eq!(fm.drop_all().status(), 0);
    for i in 0..count {
        assert_eq!(fm.put(&part.0, &part.1).status(), 0, "put {i}");
    }
    fm
}

fn refused(w: &Watched, fm: &Fm, c: Caller, status: u8, what: &str, allowed: &[Region]) {
    the_callers_own(w, fm, c, status, what);
    assert_eq!(w.out.bc >> 8, 0, "{what}: B");
    assert_no_stray(w, fm, allowed, what);
}

#[test]
fn a_put_refused_for_the_statements_or_the_tree_store_writes_nothing_but_the_session() {
    let bytes = fixture::nodes_library();
    let mut probe = Fm::new(&bytes);
    let small_part = probe.parts(number_of(&bytes, "ax-1"), 0xFF).unwrap();
    let mut seen = 0;
    for c in callers() {
        let mut fm = small(&bytes, c, &small_part, 32);
        let before = store(&mut fm);
        let regs = staged(&mut fm, &small_part);
        let w = watch(&mut fm, c, "FM_PUT", regs);
        let allowed = [
            session(&fm),
            vec![
                var(&fm, "FV_NTOK", 2),
                var(&fm, "FV_TOKP", 2),
                var(&fm, "FV_GEN", 1),
            ],
        ]
        .concat();
        refused(&w, &fm, c, LIMIT, "the 33rd statement", &allowed);
        assert!(w.wrote(&var(&fm, "FV_NTOK", 2)), "the counter is put back");
        assert_eq!(store(&mut fm), before);
        let mut fm = small(&bytes, c, &small_part, 1);
        let before = store(&mut fm);
        let room = 0x300 - 2 - (2 + small_part.1.len());
        for (what, len) in [
            ("one byte too long", room + 1),
            ("far too long", 0x300),
            ("a length that wraps", 0xFFFF),
        ] {
            let regs = Regs {
                hl: len as u16,
                ..staged(&mut fm, &small_part)
            };
            let w = watch(&mut fm, c, "FM_PUT", regs);
            let allowed = [session(&fm), vec![var(&fm, "FV_GEN", 1)]].concat();
            refused(&w, &fm, c, LIMIT, what, &allowed);
            assert_eq!(store(&mut fm), before, "{what}");
            seen += 1;
        }
        seen += 1;
    }
    assert_eq!(seen, 8 * 4);
}

#[test]
fn a_put_refused_for_the_tokens_restores_the_two_counters_it_moved_and_writes_nothing_else() {
    let bytes = fixture::nodes_library();
    let mut probe = Fm::new(&bytes);
    let small_part = probe.parts(number_of(&bytes, "ax-1"), 0xFF).unwrap();
    let wide = probe.parts(number_of(&bytes, "longest"), 0xFF).unwrap();
    assert_eq!(wide.0.len(), 255);
    for c in callers() {
        let mut fm = small(&bytes, c, &wide, 3);
        assert_eq!(fm.put(&[1, 1, 1], &small_part.1).status(), 0);
        assert_eq!(fm.word("FV_NTOK"), 768);
        let before = store(&mut fm);
        let regs = Regs {
            bc: 1 << 8,
            ..staged(&mut fm, &small_part)
        };
        let w = watch(&mut fm, c, "FM_PUT", regs);
        let allowed = [
            session(&fm),
            vec![
                var(&fm, "FV_NTOK", 2),
                var(&fm, "FV_TOKP", 2),
                var(&fm, "FV_GEN", 1),
            ],
        ]
        .concat();
        refused(&w, &fm, c, LIMIT, "the 769th token", &allowed);
        assert!(
            w.wrote(&var(&fm, "FV_NTOK", 2)),
            "the counter was moved and put back"
        );
        assert_eq!(store(&mut fm), before);
    }
}

#[test]
fn a_put_refused_for_a_symbol_or_a_wide_token_leaves_the_store_and_writes_only_what_a_load_may() {
    let bytes = fixture::proofs();
    let part = view_parts(&bytes, "ax-mp").remove(0);
    let mut seen = 0;
    for c in callers() {
        for (what, wide, bad) in [
            (
                "a symbol past the glyph map, second token",
                false,
                vec![0u8, 250],
            ),
            (
                "a symbol past the glyph map, first token",
                false,
                vec![250, 0],
            ),
            ("a token over 255 pixels", true, vec![0, 1]),
        ] {
            let mut fm = Fm::bare_in(&bytes, c.port7);
            assert_eq!(fm.open().status(), 0);
            if wide {
                make_symbols_wide(&mut fm);
            }
            assert_eq!(fm.drop_all().status(), 0);
            if !wide {
                assert_eq!(fm.put(&part.0, &part.1).status(), 0);
            }
            let before = store(&mut fm);
            let regs = staged(&mut fm, &(bad.clone(), part.1.clone()));
            let tokp = fm.word("FV_TOKP");
            let nw = u16::from(fm.memory("FV_NW", 1)[0]);
            let w = watch(&mut fm, c, "FM_PUT", regs);
            let mut allowed = [
                session(&fm),
                load_temps(&fm, true),
                vec![
                    var(&fm, "FV_NTOK", 2),
                    var(&fm, "FV_TOKP", 2),
                    var(&fm, "FV_GEN", 1),
                    spot("the header slot", fm.rig.label("FM_HDR") + 8 * nw, 8),
                    spot("the records", tokp, 4 * bad.len()),
                    var(&fm, "FM_SYMW", 0x100),
                    var(&fm, "FM_SYMF", 0x100),
                ],
            ]
            .concat();
            allowed.push(glyph_copy(&fm));
            refused(&w, &fm, c, BAD, what, &allowed);
            assert_eq!(store(&mut fm), before, "{what}");
            seen += 1;
        }
    }
    assert_eq!(seen, 24);
}

#[test]
fn a_put_on_a_closed_fm_is_refused_and_writes_nothing_but_the_session_and_the_open_mark() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let mut seen = 0;
    let walked = u16::try_from(constant_of(WITH_FM.labels, "FM_WALKED")).unwrap();
    for (what, mark) in [("walked", walked), ("a stranger", 0x5AA5), ("zero", 0)] {
        for c in callers() {
            let mut fm = holding(&bytes, &parts, c);
            fm.set_word("KV_READY", mark);
            let before = store(&mut fm);
            let regs = staged(&mut fm, &parts[0]);
            let w = watch(&mut fm, c, "FM_PUT", regs);
            let allowed = [session(&fm), vec![var(&fm, "FV_OPEN", 2)]].concat();
            refused(&w, &fm, c, NOT_OPEN, what, &allowed);
            assert_eq!(fm.memory("FV_OPEN", 2), [0, 0]);
            let after = store(&mut fm);
            assert!(
                !before.headers.is_empty(),
                "{what}: the store holds statements"
            );
            assert_eq!(after.headers, before.headers, "{what}");
            seen += 1;
        }
    }
    assert_eq!(seen, 24);
}

/// Runs one call with fm's private stack filled with `mark` and returns the bytes it used.
fn pushed(fm: &mut Fm, mark: u8, target: &str, regs: Regs) -> (Out, usize) {
    let top = fm.rig.label("FM_STACK_TOP") - SPARE_BASE;
    let low = usize::from(top) - 0x100;
    fm.rig.m.ram_page(SPARE_PAGE)[low..low + 0x100].fill(mark);
    let out = fm.rig.call(target, regs);
    let page = fm.rig.m.ram_page(SPARE_PAGE);
    let unused = page[low..low + 0x100].iter().take_while(|&&b| b == mark);
    (out, 0x100 - unused.count())
}

#[test]
fn each_new_entry_reaches_its_own_stack_depth_on_every_exit_and_the_deepest_is_the_headers() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let (mut put, mut drop, mut trim) = (0, 0, 0);
    for mark in [0xA5u8, 0x5A] {
        let c = callers()[0];
        let mut fm = holding(&bytes, &parts, c);
        let deepest = |fm: &mut Fm, slot: &mut usize, target: &str, regs: Regs, status: u8| {
            let (out, depth) = pushed(fm, mark, target, regs);
            assert_eq!(out.status(), status, "{target}");
            *slot = (*slot).max(depth);
        };
        for e in [parts.len() as u16 + 1, 2, 1, 0] {
            deepest(
                &mut fm,
                &mut trim,
                "FM_TRIM",
                Regs { de: e, ..junk() },
                if e > 2 { 7 } else { 0 },
            );
        }
        deepest(&mut fm, &mut trim, "FM_TRIM", Regs { de: 0, ..junk() }, 7);
        deepest(&mut fm, &mut drop, "FM_DROP", junk(), 0);
        for part in &parts {
            let regs = staged(&mut fm, part);
            deepest(&mut fm, &mut put, "FM_PUT", regs, 0);
        }
        let regs = staged(&mut fm, &(vec![250], parts[0].1.clone()));
        deepest(&mut fm, &mut put, "FM_PUT", regs, 6);
        let regs = Regs {
            hl: 0xFFFF,
            ..staged(&mut fm, &parts[0])
        };
        deepest(&mut fm, &mut put, "FM_PUT", regs, 10);
        fm.mark("FM_WALKED");
        deepest(&mut fm, &mut drop, "FM_DROP", junk(), 0);
        fm.mark("FM_WALKED");
        let regs = staged(&mut fm, &parts[0]);
        deepest(&mut fm, &mut put, "FM_PUT", regs, 1);
        deepest(&mut fm, &mut drop, "FM_DROP", junk(), 1);
    }
    println!("stack bytes pushed: fm_put {put}, fm_drop {drop}, fm_trim {trim}");
    assert_eq!((put, drop, trim), (STACK_PUT, STACK_DROP, STACK_TRIM));
    assert_eq!(put, crate::session::STACK_DEPTH, "the header's 14 bytes");
}

/// Measured: the walked mark's path in the session pushes IX once more, so fm_drop reaches 6.
const STACK_PUT: usize = 14;
const STACK_DROP: usize = 6;
const STACK_TRIM: usize = 4;
