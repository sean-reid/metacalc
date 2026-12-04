//! What fm refuses of a statement that holds unknowns, each refusal leaving the store byte for byte
//! as it was: at fm_put for a number FFh or a trailer past the tree store, at fm_statement and
//! fm_assertion for FFh, and at fm_nodes for a leaf the tokens do not match.

use crate::fixture;
use crate::put::*;
use crate::putwatch::seed;
use crate::rig::*;
use crate::support::*;
use crate::unknown::*;
use crate::unknown_page::*;

/// Everything of fm's store a refused call must leave: the counters, the tree store and the node
/// rows in use as `store` has them, the selection, fv_nohdr and the headers.
#[derive(Debug, PartialEq, Eq)]
struct Whole {
    store: Store,
    selection: (u16, Vec<u8>),
    nohdr: Vec<u8>,
    trees: Vec<u8>,
    headers: Vec<u8>,
}

fn whole(fm: &mut Fm, headers: bool) -> Whole {
    let nw = usize::from(fm.memory("FV_NW", 1)[0]);
    Whole {
        store: store(fm),
        selection: selection(fm),
        nohdr: fm.memory("FV_NOHDR", 8),
        trees: fm.memory("FM_TREES", 0x300),
        headers: fm.memory("FM_HDR", if headers { 256 } else { 8 * nw }),
    }
}

fn assert_same(what: &str, got: &Whole, want: &Whole) {
    assert_eq!(got.store, want.store, "{what}: the store");
    assert_eq!(got.selection, want.selection, "{what}: the selection");
    assert_eq!(got.nohdr, want.nohdr, "{what}: fv_nohdr");
    assert_eq!(got.trees, want.trees, "{what}: the tree store");
    assert_eq!(got.headers, want.headers, "{what}: the headers");
}

fn end_of_trees() -> u16 {
    constant_of(WITH_FM.labels, "FM_TREES") as u16 + 0x300
}

/// A store of one ordinary statement and one that holds an unknown, as a view puts them, with the
/// mark of an unknown seeded to a value a put must keep.
fn holding() -> Fm {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let plain = number_of(&lab.bytes, "plain");
    let (ids, tree) = Fm::new(&lab.bytes).parts(plain, 0xFF).unwrap();
    assert_eq!(fm.put(&ids, &tree).status(), 0);
    let b = lab.build(&T::N("wi", vec![T::U(3), T::V("ph")]));
    assert_eq!(fm.put_built(&b).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
    seed(&mut fm, "FV_UNK", &[0x33]);
    fm
}

fn refused_put(what: &str, fm: &mut Fm, tokens: &[u8], tree: &[u8], trailer: &[u8], status: u8) {
    let regs = fm.stage_unknowns(tokens, tree, trailer);
    seed(fm, "FV_UM", &[1]);
    let before = whole(fm, false);
    let allowed = put_regions(fm, tokens);
    let out = called(fm, "FM_PUT", regs, &allowed, what);
    assert_eq!(out.status(), status, "{what}");
    assert_eq!(out.bc >> 8, 0, "{what}: B");
    assert_eq!(whole(fm, false), before, "{what}: the store");
    assert_eq!(fm.memory("FV_UNK", 1), [0x33], "{what}: fv_unk");
}

#[test]
fn a_number_of_ffh_in_the_trailer_is_refused_whatever_its_place_and_nothing_changes() {
    let lab = lab();
    let b = lab.build(&T::N(
        "wa",
        vec![
            T::N("wi", vec![T::U(3), T::U(4)]),
            T::N("wn", vec![T::U(5)]),
        ],
    ));
    assert_eq!(b.trailer, [3, 4, 5]);
    let mut seen = 0;
    for at in 0..3 {
        let mut trailer = b.trailer.clone();
        trailer[at] = 0xFF;
        let mut fm = holding();
        refused_put(
            &format!("FFh as number {at}"),
            &mut fm,
            &b.tokens,
            &b.tree,
            &trailer,
            BAD,
        );
        seen += 1;
        assert_eq!(
            fm.put_built(&b).status(),
            0,
            "the store still takes a good statement"
        );
        assert_eq!(fm.memory("FV_NW", 1), [3]);
    }
    assert_eq!(seen, 3);
    let mut fm = holding();
    let mut trailer = b.trailer.clone();
    trailer[1] = 254;
    assert_eq!(
        fm.put_built(&Built { trailer, ..b }).status(),
        0,
        "254 is the largest number"
    );
}

#[test]
fn a_trailer_that_ends_at_the_store_is_taken_and_one_byte_past_it_is_refused() {
    let lab = lab();
    let b = lab.build(&T::N("wi", vec![T::U(3), T::U(4)]));
    assert_eq!(b.trailer.len(), 2);
    let mut cases = 0;
    for (what, over, status) in [
        ("two bytes at the end", 0u16, 0u8),
        ("one byte past the end", 1, LIMIT),
        ("both past", 2, LIMIT),
        ("one before the end", u16::MAX, 0),
    ] {
        let mut fm = open(&lab.bytes);
        seed(&mut fm, "FV_UNK", &[0x33]);
        let room = end_of_trees() - fm.word("FV_TRE") - 2;
        let length = room.wrapping_sub(2).wrapping_add(over);
        let tree = vec![0x80; usize::from(length)];
        if status == 0 {
            let regs = fm.stage_unknowns(&b.tokens, &tree, &b.trailer);
            let out = fm.rig.call("FM_PUT", regs);
            assert_eq!(out.status(), 0, "{what}");
            let at = fm.word("FV_TRE") - 2 - length;
            assert_eq!(
                fm.length_word(at),
                length | 0x8000,
                "{what}: the marked length"
            );
            assert_ne!(fm.memory("FV_UNK", 1)[0], 0x33, "{what}: fv_unk");
        } else {
            refused_put(what, &mut fm, &b.tokens, &tree, &b.trailer, status);
        }
        cases += 1;
    }
    assert_eq!(cases, 4);
}

#[test]
fn a_trailer_short_by_one_number_is_refused_at_the_second_unknown() {
    let lab = lab();
    let b = lab.build(&T::N("wi", vec![T::U(3), T::U(4)]));
    let mut fm = holding();
    let room = end_of_trees() - fm.word("FV_TRE") - 2;
    let tree = vec![0x80; usize::from(room - 1)];
    refused_put(
        "the second number is outside",
        &mut fm,
        &b.tokens,
        &tree,
        &b.trailer,
        LIMIT,
    );
    let tree = vec![0x80; usize::from(room - 2)];
    let regs = fm.stage_unknowns(&b.tokens, &tree, &b.trailer);
    assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0, "two numbers fit");
}

fn record_of(bytes: &[u8], n: u16, field: &str) -> usize {
    let mut fm = Fm::new(bytes);
    assert_eq!(fm.rig.record(n), 0);
    let at = fm.rig.named(field, 3);
    usize::from(at[0]) | usize::from(at[1]) << 8
}

#[test]
fn ffh_in_a_statement_the_library_gives_is_still_refused_by_fm_statement_and_fm_assertion() {
    let good = fixture::library();
    let at = record_of(&good, 1, "LR_DCONC");
    let bytes = fixture::patched(|b| b[at + 1] = 0xFF);
    assert_eq!(bytes[at + 1], 0xFF);
    let mut seen = 0;
    for what in ["fm_statement", "fm_assertion"] {
        let mut fm = Fm::new(&bytes);
        seed(&mut fm, "FV_UNK", &[0x33]);
        seed(&mut fm, "FV_UM", &[1]);
        let out = match what {
            "fm_statement" => fm.statement(1, 0xFF),
            _ => fm.assertion(1),
        };
        assert_eq!(out.status(), BAD, "{what}");
        assert_eq!(fm.memory("FV_NW", 1), [0], "{what}: nothing is loaded");
        assert_eq!(
            fm.memory("FV_UNK", 1),
            [0],
            "{what}: the store was emptied first"
        );
        seen += 1;
    }
    assert_eq!(seen, 2);
}

/// A store of an ordinary statement with its node table built and then one statement of the unknown
/// ?5 with `tree` and `trailer` as given, selected.
fn one_leaf(tree: &[u8], trailer: &[u8]) -> Fm {
    let lab = lab();
    let plain = number_of(&lab.bytes, "plain");
    let (ids, tree_of_plain) = Fm::new(&lab.bytes).parts(plain, 0xFF).unwrap();
    let mut fm = open(&lab.bytes);
    assert_eq!(fm.put(&ids, &tree_of_plain).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    assert_eq!(fm.nodes().status(), 0);
    let b = lab.build(&T::U(5));
    assert_eq!(b.tokens, [lab.id("|-"), 0xFF]);
    let regs = fm.stage_unknowns(&b.tokens, tree, trailer);
    assert_eq!(
        fm.rig.call("FM_PUT", regs).status(),
        0,
        "fm_put takes the tree as it is"
    );
    assert_eq!(fm.select(0).status(), 0);
    let rows = store(&mut fm).rows;
    assert!(
        rows.iter().all(|plane| !plane.is_empty()),
        "a table is built"
    );
    fm
}

#[test]
fn fm_nodes_refuses_a_leaf_of_ffh_a_leaf_cut_off_and_a_leaf_of_another_number() {
    let mut seen = 0;
    for (what, tree, trailer) in [
        ("a leaf of id FFh", vec![0xFF, 0xFF], vec![5u8]),
        ("a leaf cut off at the end", vec![0xFF], vec![5]),
        ("a leaf of another number", vec![0xFF, 6], vec![5]),
        ("a leaf of number 0 for 5", vec![0xFF, 0], vec![5]),
        ("a variable for the unknown", vec![0x80 + 3], vec![5]),
    ] {
        let mut fm = one_leaf(&tree, &trailer);
        seed(&mut fm, "FV_UM", &[0]);
        let before = whole(&mut fm, true);
        let out = nodes_called(&mut fm, what);
        assert_eq!(out.status(), TREE, "{what}");
        assert_eq!(out.bc >> 8, 0, "{what}: B");
        assert_eq!(
            fm.memory("FV_UM", 1),
            [1],
            "{what}: the build began on a put statement with an unknown"
        );
        let after = whole(&mut fm, true);
        assert_same(what, &after, &before);
        assert_eq!(fm.header().nodes, 0, "{what}: no table is built");
        seen += 1;
    }
    assert_eq!(seen, 5);
    let mut fm = one_leaf(&[0xFF, 5], &[5]);
    let out = fm.nodes();
    assert_eq!(
        (out.status(), count(out)),
        (0, 1),
        "the same leaf with its number"
    );
}

#[test]
fn a_leaf_cut_off_after_a_good_tree_is_refused_too() {
    let lab = lab();
    let b = lab.build(&T::N("wi", vec![T::U(3), T::U(4)]));
    let mut fm = open(&lab.bytes);
    let cut = &b.tree[..b.tree.len() - 1];
    let regs = fm.stage_unknowns(&b.tokens, cut, &b.trailer);
    assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    seed(&mut fm, "FV_UM", &[0]);
    let before = whole(&mut fm, true);
    assert_eq!(
        nodes_called(&mut fm, "a cut leaf after a good tree").status(),
        TREE
    );
    assert_eq!(fm.memory("FV_UM", 1), [1], "the build began on an unknown");
    let after = whole(&mut fm, true);
    assert_same("a cut leaf after a good tree", &after, &before);
}

#[test]
fn fm_tree_node_reads_ffh_and_a_number_as_a_leaf_and_refuses_the_number_ffh() {
    const AT: u16 = 0xA200;
    let mut fm = one_leaf(&[0xFF, 5], &[5]);
    seed(&mut fm, "FV_UM", &[1]);
    let mut leaves = 0;
    for number in [0u8, 1, 5, 126, 127, 128, 129, 200, 254] {
        let got = fm.rig.node(&[0xFF, number, 0x55], AT);
        assert_eq!(
            got,
            (0, 1, u16::from(number), AT + 2, 1),
            "the unknown {number}"
        );
        leaves += 1;
    }
    assert_eq!(leaves, 9);
    let (status, _, _, after, left) = fm.rig.node(&[0xFF, 0xFF, 0x55], AT);
    assert_eq!(
        (status, after, left),
        (TREE, AT, 3),
        "the number FFh leaves HL and C as they came in"
    );
}
