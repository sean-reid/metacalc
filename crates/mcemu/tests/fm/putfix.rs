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
    let out = fm.put(&[], &[1]);
    println!(
        "a put of no tokens: status {} B {}",
        out.status(),
        out.bc >> 8
    );
}
