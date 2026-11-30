//! fm_put and fm_trim on the stores a caller can leave: the tree store's free end after a reopen,
//! a length that wraps past the top of memory, and a store loaded from the library.

use crate::fixture;
use crate::put::*;
use crate::rig::*;
use crate::support::*;

const INDEX: u8 = 7;
const LIMIT: u8 = 10;
const BAD: u8 = 6;

fn constant(name: &str) -> u16 {
    constant_of(WITH_FM.labels, name) as u16
}

fn proof_parts(bytes: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut fm = Fm::new(bytes);
    let parts = parts_of(&mut fm, &view_of(bytes, "ax-mp"));
    assert!(parts.len() >= 3);
    parts
}

#[test]
fn a_reopen_puts_the_first_tree_at_the_start_of_the_tree_store_whatever_the_free_end_was() {
    let bytes = fixture::proofs();
    let parts = proof_parts(&bytes);
    let model = crate::nodes::Model::new(&bytes);
    let view = view_of(&bytes, "ax-mp");
    let outside = constant("FM_STACK_TOP") - 0x80;
    let mut cases = 0;
    for stale in [
        0u16,
        1,
        outside,
        constant("FM_TREES") + 0x40,
        constant("FM_TREES") - 1,
    ] {
        let mut fm = Fm::new(&bytes);
        fm.set_word("FV_TRE", stale);
        let around = fm.rig.m.ram_page(SPARE_PAGE).to_vec();
        assert_eq!(fm.open().status(), 0);
        assert_eq!(
            fm.word("FV_TRE"),
            constant("FM_TREES"),
            "fv_tre after {stale:04X}"
        );
        put_all(&mut fm, &parts);
        for (i, &(n, k)) in view.iter().enumerate() {
            assert_eq!(
                fm.select(if i == 0 { 0xFF } else { (i - 1) as u8 })
                    .status(),
                0
            );
            let out = fm.nodes();
            assert_eq!(out.status(), 0, "nodes {i} after {stale:04X}");
            assert_eq!(
                fm.table(count(out)),
                model.table(n, k),
                "statement {i} after {stale:04X}"
            );
        }
        let after = fm.rig.m.ram_page(SPARE_PAGE).to_vec();
        let low = usize::from(stale.saturating_sub(SPARE_BASE));
        if stale >= constant("FM_STACK") && stale < constant("FM_STACK_TOP") {
            assert_eq!(
                after[low..low + 8],
                around[low..low + 8],
                "outside the store"
            );
        }
        cases += 1;
    }
    assert_eq!(cases, 5);
}

#[test]
fn puts_after_a_drop_and_a_reopen_start_the_trees_where_fm_nodes_looks() {
    let bytes = fixture::proofs();
    let parts = proof_parts(&bytes);
    let model = crate::nodes::Model::new(&bytes);
    let view = view_of(&bytes, "ax-mp");
    let mut fm = open(&bytes);
    assert_eq!(fm.put(&parts[0].0, &parts[0].1).status(), 0);
    assert_eq!(fm.put(&parts[1].0, &parts[1].1).status(), 0);
    assert!(fm.word("FV_TRE") > constant("FM_TREES") + 4);
    assert_eq!(fm.open().status(), 0);
    assert_ne!(parts[2].1, parts[0].1);
    assert_eq!(fm.put(&parts[2].0, &parts[2].1).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    let out = fm.nodes();
    assert_eq!(out.status(), 0);
    assert_eq!(fm.table(count(out)), model.table(view[2].0, view[2].1));
    assert_eq!(
        fm.word("FV_TRE"),
        constant("FM_TREES") + 2 + parts[2].1.len() as u16
    );
}

#[test]
fn a_length_that_reaches_the_top_of_memory_is_refused_and_the_largest_that_fits_is_not() {
    let bytes = fixture::library();
    let mut fm = open(&bytes);
    let ids = [0u8, 1];
    let room = 0x300 - 2;
    let mut cases = 0;
    for (what, length, status) in [
        ("reaches FFFE", None, LIMIT),
        ("reaches FFFF", None, LIMIT),
        ("fits", Some(room as u16), 0),
        ("one past", Some(room as u16 + 1), LIMIT),
    ] {
        assert_eq!(fm.drop_all().status(), 0);
        let tre = fm.word("FV_TRE");
        let length = length.unwrap_or_else(|| match what {
            "reaches FFFE" => 0xFFFE - tre,
            _ => 0xFFFF - tre,
        });
        let regs = fm.stage_put(&ids, &[]);
        let regs = Regs { hl: length, ..regs };
        let before = store(&mut fm);
        let out = fm.rig.call("FM_PUT", regs);
        assert_eq!(out.status(), status, "{what}");
        if status != 0 {
            assert_eq!(store(&mut fm), before, "{what}: nothing written");
        } else {
            assert_eq!(fm.word("FV_TRE"), constant("FM_TREES") + 0x300);
        }
        cases += 1;
    }
    assert_eq!(cases, 4);
}

#[test]
fn trim_to_nothing_is_refused_on_a_store_the_library_loaded() {
    let bytes = fixture::proofs();
    let model = crate::nodes::Model::new(&bytes);
    let none = (0..decoded(&bytes).assertions.len() as u16)
        .find(|&n| model.hyps(n) == 0)
        .expect("an assertion with no hypothesis");
    let some = number_of(&bytes, "ax-mp");
    assert!(model.hyps(some) >= 1);
    let mut cases = 0;
    for what in ["conclusion", "no hypothesis", "hypotheses"] {
        let mut fm = Fm::new(&bytes);
        let (load, expect_last) = match what {
            "conclusion" => (fm.statement(some, 0xFF), 0),
            "no hypothesis" => (fm.assertion(none), 0),
            _ => (fm.assertion(some), model.hyps(some) as u8),
        };
        assert_eq!(load.status(), 0, "{what}");
        assert_eq!(fm.memory("FV_LAST", 1), [expect_last], "{what}");
        if what == "hypotheses" {
            let at = usize::from(fm.rig.label("FV_LAST") - SPARE_BASE);
            fm.rig.m.ram_page(SPARE_PAGE)[at] = 0;
            assert_eq!(
                fm.memory("FV_LAST", 1),
                [0],
                "fv_last 0, as a put store leaves it"
            );
        }
        let before = store(&mut fm);
        let out = Regs {
            a: 0x55,
            bc: 0x5555,
            hl: 0x5555,
            de: 0,
            ..Regs::default()
        };
        assert_eq!(fm.rig.call("FM_TRIM", out).status(), INDEX, "{what}");
        assert_eq!(store(&mut fm), before, "{what}: nothing changed");
        cases += 1;
    }
    assert_eq!(cases, 3);
}

#[test]
fn the_largest_symbol_id_is_put_and_the_first_past_it_is_refused_and_no_tokens_are_probed() {
    let bytes = fixture::library();
    let mut fm = open(&bytes);
    let symbols = fm.memory("FV_NSYMS", 1)[0];
    assert!(symbols > 1);
    let before = store(&mut fm);
    assert_eq!(
        fm.put(&[symbols], &[1]).status(),
        BAD,
        "one past the last symbol"
    );
    assert_eq!(store(&mut fm), before);
    assert_eq!(fm.put(&[symbols - 1], &[1]).status(), 0, "the last symbol");
    assert_eq!(fm.memory("FV_NW", 1), [1]);
    assert_eq!(fm.word("FV_NTOK"), 1);
    let tre = fm.word("FV_TRE");
    let none = fm.put(&[], &[1]);
    assert_eq!(none.status(), 0);
    assert_eq!(none.bc >> 8, 2, "B: the statements in the store");
    assert_eq!(fm.memory("FV_NW", 1), [2]);
    assert_eq!(fm.word("FV_NTOK"), 1, "no token was counted");
    assert_eq!(
        fm.word("FV_TRE"),
        tre + 3,
        "the tree's length word and its byte"
    );
    let header = fm.memory("FM_HDR", 16);
    assert_eq!(header[8 + 2], 0, "the token count in the header");
    assert_eq!(header[8 + 6], 0xFE, "marked as a put statement");
    assert_eq!(fm.select(0).status(), 0);
    let rows = fm.rows(94);
    assert_eq!(
        (rows.status(), rows.bc >> 8),
        (0, 0),
        "no line for no token"
    );
    assert_eq!(fm.nodes().status(), INDEX, "no node table for no token");
}

#[test]
fn the_255th_essential_hypothesis_is_not_loaded_under_the_mark_of_a_put_statement() {
    let mut src = String::from("$c T $.\nwtru $a wff T $.\n${\n");
    for i in 1..=255 {
        src += &format!("h{i} $e |- T $.\n");
    }
    src += "many $a |- T $.\n$}\n";
    let bytes = fixture::custom(&src);
    let n = number_of(&bytes, "many");
    let model = crate::nodes::Model::new(&bytes);
    assert_eq!(model.hyps(n), 255);
    let mut fm = open(&bytes);
    let empty = store(&mut fm);
    assert_eq!(fm.statement(n, 0xFE).status(), INDEX, "E = FEh");
    assert_eq!(store(&mut fm), empty, "nothing is loaded");
    assert_eq!(fm.statement(n, 0xFD).status(), 0, "the one before it");
    assert_eq!(fm.memory("FM_HDR", 8)[6], 0xFD);
    let out = fm.nodes();
    assert_eq!(out.status(), 0);
    assert_eq!(fm.table(count(out)), model.table(n, 0xFD));
    let before = store(&mut fm);
    assert_eq!(
        fm.trim(0).status(),
        INDEX,
        "trim of a statement the library loaded"
    );
    assert_eq!(store(&mut fm), before);
    assert_eq!(
        fm.assertion(n).status(),
        LIMIT,
        "an assertion of 255 statements"
    );
    let held = fm.memory("FM_HDR", 32 * 8);
    assert!(
        held.chunks(8).all(|h| h[6] != 0xFE),
        "no statement of an assertion is stored under FEh"
    );
}

#[test]
fn fv_gen_moves_by_the_amount_the_header_gives_at_every_call_that_changes_the_store() {
    let bytes = fixture::proofs();
    let parts = proof_parts(&bytes);
    let some = number_of(&bytes, "ax-mp");
    let mut fm = open(&bytes);
    let symbols = fm.memory("FV_NSYMS", 1)[0];
    let mut cases = 0;
    let mut step = |fm: &mut Fm, what: &str, status: u8, by: u8, call: &dyn Fn(&mut Fm) -> u8| {
        let before = fm.memory("FV_GEN", 1)[0];
        assert_eq!(call(fm), status, "{what}");
        let after = fm.memory("FV_GEN", 1)[0];
        assert_eq!(
            after.wrapping_sub(before),
            by,
            "{what}: fv_gen {before} to {after}"
        );
        cases += 1;
    };
    step(&mut fm, "open", 0, 1, &|fm| fm.open().status());
    step(&mut fm, "put", 0, 1, &|fm| {
        fm.put(&parts[0].0, &parts[0].1).status()
    });
    step(&mut fm, "put refused for a symbol", BAD, 1, &|fm| {
        fm.put(&[0, symbols], &[1]).status()
    });
    step(&mut fm, "put refused for the tree store", LIMIT, 1, &|fm| {
        let regs = fm.stage_put(&[0], &[]);
        let regs = Regs { hl: 0x300, ..regs };
        fm.rig.call("FM_PUT", regs).status()
    });
    step(&mut fm, "put", 0, 1, &|fm| {
        fm.put(&parts[1].0, &parts[1].1).status()
    });
    step(&mut fm, "trim 1", 0, 1, &|fm| fm.trim(1).status());
    step(&mut fm, "trim past the count", INDEX, 1, &|fm| {
        fm.trim(9).status()
    });
    step(&mut fm, "trim 0", 0, 1, &|fm| fm.trim(0).status());
    step(&mut fm, "statement", 0, 1, &|fm| {
        fm.statement(some, 0xFF).status()
    });
    step(&mut fm, "assertion", 0, 1, &|fm| {
        fm.assertion(some).status()
    });
    step(&mut fm, "drop", 0, 1, &|fm| fm.drop_all().status());
    fm.mark("READY_MAGIC");
    step(&mut fm, "put while closed", 1, 0, &|fm| {
        fm.put(&parts[0].0, &parts[0].1).status()
    });
    assert_eq!(cases, 12);
}

#[test]
fn fv_gen_after_every_call_is_the_count_of_calls_that_raise_it_modulo_256() {
    let bytes = fixture::proofs();
    let parts = proof_parts(&bytes);
    let mut fm = open(&bytes);
    let start = fm.memory("FV_GEN", 1)[0];
    let mut calls = 0usize;
    let mut check = |fm: &mut Fm, what: &str, status: u8, call: &dyn Fn(&mut Fm) -> u8| {
        assert_eq!(call(fm), status, "{what} {calls}");
        calls += 1;
        assert_eq!(
            fm.memory("FV_GEN", 1)[0],
            start.wrapping_add(calls as u8),
            "fv_gen after call {calls}: {what}"
        );
    };
    for _ in 0..85 {
        check(&mut fm, "put", 0, &|fm| {
            fm.put(&parts[0].0, &parts[0].1).status()
        });
        check(&mut fm, "trim 0", 0, &|fm| fm.trim(0).status());
    }
    check(&mut fm, "refused trim", INDEX, &|fm| fm.trim(9).status());
    for _ in 0..85 {
        check(&mut fm, "put", 0, &|fm| {
            fm.put(&parts[0].0, &parts[0].1).status()
        });
        check(&mut fm, "trim 0", 0, &|fm| fm.trim(0).status());
    }
    assert_eq!(calls, 341);
}

#[test]
fn fm_statement_with_another_library_open_gives_the_library_status_at_every_e() {
    let bytes = fixture::proofs();
    let n = number_of(&bytes, "ax-mp");
    let mut fm = open(&bytes);
    fm.rig.load(&fixture::other());
    fm.rig.open_ok();
    let mut statuses = Vec::new();
    for e in [0xFEu8, 0xFD, 0xFF, 0] {
        let status = fm.statement(n, e).status();
        statuses.push((e, status));
    }
    let not_open = constant("FM_ERR_NOT_OPEN") as u8;
    assert_ne!(not_open, INDEX, "the two statuses differ");
    assert!(
        statuses.iter().all(|&(_, s)| s == not_open),
        "statuses by E: {statuses:?}"
    );
    assert_eq!(fm.memory("FV_NW", 1)[0], 0, "nothing is loaded");
}
