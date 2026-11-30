//! An argument entry with no tree byte, or with no token after its typecode, in a library that has
//! trees: the build refuses the first as no tree and the second as a malformed tree, and copies
//! nothing for either.

use crate::goal::*;
use crate::goalfaults::*;
use crate::goalwatch::watched;
use crate::proofs::*;
use crate::rig::{BLOCK, provable};

/// Sets the length of the conclusion of syntax axiom wi, an argument of the goal ax-1 builds over
/// wi(p, q) and q, to `tokens` symbols, its typecode counted.
fn shorten_record(bytes: &mut [u8], wi: usize, tokens: u8) {
    let l = layout(bytes, wi);
    let at = l.pairs + 2 + 2 * get16(bytes, l.pairs);
    assert!(
        bytes[at] > tokens,
        "wi has a conclusion longer than {tokens}"
    );
    bytes[at] = tokens;
}

fn conclusion_len(bytes: &[u8], wi: usize) -> u8 {
    let l = layout(bytes, wi);
    bytes[l.pairs + 2 + 2 * get16(bytes, l.pairs)]
}

#[test]
fn the_unpatched_fixture_builds_the_goal_whose_argument_the_faults_empty() {
    let len = std::cell::Cell::new(0);
    let f = faulty(|b, ctx| len.set(conclusion_tree(b, ctx, num_of(b, "wi")).2));
    let mut rig = f.rig();
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    let out = rig.call(GOAL, goal_regs(f.goal, 0));
    assert_eq!(out.status(), 0);
    assert!(conclusion_len(&f.bytes, f.wi) > 1);
    assert!(len.get() > 0);
}

fn num_of(bytes: &[u8], label: &str) -> usize {
    number_of(bytes, label) as usize
}

#[test]
fn an_argument_with_a_tree_of_no_byte_is_refused_as_no_tree_and_copies_nothing() {
    let wi = faulty(|_, _| {}).wi;
    let at = std::cell::Cell::new(0);
    let f = faulty(|b, ctx| {
        let (hdr, _, len) = conclusion_tree(b, ctx, wi);
        assert!(len > 0, "wi stores a tree");
        b[hdr] = 0;
        at.set(hdr);
    });
    assert_eq!(f.bytes[at.get()], 0, "wi's tree has no byte");
    let mut rig = f.rig();
    let out = watched(&mut rig, GOAL, goal_regs(f.goal, 0), "a tree of no byte");
    assert_eq!(
        out.status(),
        NO_TREE,
        "the reader takes a tree of no byte for no tree"
    );
}

#[test]
fn an_argument_with_no_token_after_its_typecode_is_refused_as_a_malformed_tree_and_copies_nothing()
{
    let wi = faulty(|_, _| {}).wi;
    let f = faulty(|b, _| shorten_record(b, wi, 1));
    assert_eq!(conclusion_len(&f.bytes, f.wi), 1);
    let mut rig = f.rig();
    let out = watched(&mut rig, GOAL, goal_regs(f.goal, 0), "no token");
    assert_eq!(out.status(), TREE);
}

/// Sets the header of wi's stored conclusion tree to `head` and what follows it.
fn tree_header(wi: usize, head: &[u8]) -> Fixture {
    faulty(|b, ctx| {
        let (hdr, _, len) = conclusion_tree(b, ctx, wi);
        assert!(len >= head.len() - 1, "wi's tree holds the length bytes");
        b[hdr..hdr + head.len()].copy_from_slice(head);
    })
}

#[test]
fn no_stored_tree_of_an_argument_is_refused_as_no_tree_in_each_form_so_no_empty_tree_is_copied() {
    let wi = faulty(|_, _| {}).wi;
    for (what, head) in [
        ("a length byte of 0", vec![0u8]),
        ("the marker for none", vec![0xFE]),
        ("a long length of 0", vec![0xFF, 0, 0]),
    ] {
        let f = tree_header(wi, &head);
        let mut rig = f.rig();
        let out = watched(&mut rig, GOAL, goal_regs(f.goal, 0), what);
        assert_eq!(out.status(), NO_TREE, "{what}");
    }
}

#[test]
fn a_goal_with_no_token_after_its_typecode_is_built_as_its_typecode_alone() {
    let ax1 = faulty(|_, _| {}).ax1;
    let f = faulty(|b, _| shorten_record(b, ax1, 1));
    assert_eq!(conclusion_len(&f.bytes, ax1), 1);
    let tc = provable(&f.bytes).unwrap();
    let mut rig = f.rig();
    let out = watched(&mut rig, GOAL, goal_regs(f.goal, 0), "no token");
    assert_eq!(out.status(), 0);
    let built = left(&mut rig, &out, "no token");
    assert_eq!(built.tokens, vec![tc], "the typecode alone");
    assert_eq!(built.kind, 0);
}
