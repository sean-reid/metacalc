//! The caps an unknown counts against as crates/mcui/src/caps.rs counts it: one token and one
//! node. A statement at 255 tokens and the most nodes a model statement has, and one at 255 tree
//! nodes, are put, built and drawn, the 256th tree node is refused, 768 tokens in the store are
//! taken and the next is not, and the tree with the most unknown leaves a statement may hold fills
//! the store to its last byte.

use crate::put::*;
use crate::putwatch::seed;
use crate::rig::*;
use crate::support::*;
use crate::unknown::*;
use crate::unknown_page::*;
use mcui::caps::{MAX_STATEMENT_TOKENS, MAX_TOKENS, statement_within};

/// A statement of exactly `tokens` tokens, the typecode included: `m` negations over a chain of
/// conjunctions whose left sides are `leaf(i)`, ending in `tail`. Needs 2 tokens or more.
pub fn of_tokens(tokens: usize, leaf: impl Fn(usize) -> T, tail: T) -> T {
    let (k, m) = ((tokens - 2) / 4, (tokens - 2) % 4);
    let mut s = tail;
    for i in (0..k).rev() {
        s = T::N("wa", vec![leaf(i), s]);
    }
    for _ in 0..m {
        s = T::N("wn", vec![s]);
    }
    s
}

/// A chain of `k` equalities whose left sides are `leaf(i)` ending in `tail`, under `m`
/// negations: every operator has one token of its own, so a statement of it has as many tokens
/// as nodes and one more with its typecode: 2k + 1 + m of each below the typecode.
pub fn equalities(k: usize, m: usize, leaf: impl Fn(usize) -> T, tail: T) -> T {
    let mut s = tail;
    for i in (0..k).rev() {
        s = T::N("wceq", vec![leaf(i), s]);
    }
    for _ in 0..m {
        s = T::N("wn", vec![s]);
    }
    s
}

/// `m` negations over `k` implications whose left sides are an equality of two class wrappers,
/// the last equality's unknown on the right when `unknown_last`, so that the last tree node is an
/// unknown leaf and not a variable. A wrapper is a tree node whose only part is its child, which the
/// model's Expr does not count as a node: 6k + 5 + m tree nodes, 4k + 3 + m nodes and 6k + 4 + m
/// tokens with the typecode.
pub fn wrapped(k: usize, m: usize, unknown_last: bool) -> T {
    let eq = |i: usize, flip: bool| {
        let wrap = |s| T::N("cv", vec![s]);
        let (u, x) = (T::U((i * 5 % 255) as u8), T::V("x"));
        let kids = if flip {
            vec![wrap(x), wrap(u)]
        } else {
            vec![wrap(u), wrap(x)]
        };
        T::N("wceq", kids)
    };
    let mut s = eq(k, unknown_last);
    for i in (0..k).rev() {
        s = T::N("wi", vec![eq(i, false), s]);
    }
    for _ in 0..m {
        s = T::N("wn", vec![s]);
    }
    s
}

/// The nodes of the tree a statement is put with: a node is a byte, an unknown leaf two.
pub fn tree_nodes(b: &Built) -> usize {
    b.tree.len() - b.trailer.len()
}

fn some_unknowns(i: usize) -> T {
    if i.is_multiple_of(9) {
        T::U((i * 7 % 255) as u8)
    } else {
        T::V("ph")
    }
}

fn tokens_of(lab: &Lab, tokens: usize) -> Built {
    let b = lab.build(&of_tokens(tokens, some_unknowns, T::V("ps")));
    assert_eq!(b.expr.tokens().len(), tokens);
    b
}

fn unknown_only(lab: &Lab, tokens: usize) -> Built {
    let tail = T::U(9);
    let b = lab.build(&of_tokens(tokens, |_| T::V("ph"), tail));
    assert_eq!(b.expr.tokens().len(), tokens);
    b
}

fn room() -> usize {
    0x300
}

/// Puts `sizes` statements of that many tokens, each holding unknowns, into an emptied store.
fn filled(lab: &Lab, sizes: &[usize]) -> Fm {
    let mut fm = open(&lab.bytes);
    for (i, &tokens) in sizes.iter().enumerate() {
        let b = tokens_of(lab, tokens);
        assert!(!b.trailer.is_empty());
        assert_eq!(fm.put_built(&b).status(), 0, "statement {i}");
    }
    fm
}

#[test]
fn a_statement_of_255_tokens_and_254_nodes_with_unknowns_is_put_built_and_drawn_as_the_model_has_it()
 {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let every_third = |i: usize| {
        if i.is_multiple_of(3) {
            T::U((i * 2 % 255) as u8)
        } else {
            T::V("ph")
        }
    };
    let b = lab.build(&equalities(126, 1, every_third, T::U(254)));
    assert_eq!((b.tokens.len(), b.expr.len()), (255, 254));
    assert!(statement_within(&b.expr) && b.trailer.len() >= 40);
    assert_eq!(tree_nodes(&b), 254);
    load_one(&mut fm, &b, "255 tokens");
    let out = fm.nodes();
    assert_eq!((out.status(), count(out)), (0, 254), "254 nodes");
    assert_eq!(assert_frames(&mut fm, &b, "255 tokens"), 25);
    let lone = unknown_only(lab, MAX_STATEMENT_TOKENS);
    assert_eq!(lone.trailer, [9]);
    load_one(&mut fm, &lone, "255 tokens, one unknown at the end");
    let many = tokens_of(lab, MAX_STATEMENT_TOKENS);
    assert_eq!((many.tokens.len(), many.trailer.len()), (255, 7));
    load_one(&mut fm, &many, "255 tokens, nodes of three tokens");
    assert_eq!(
        assert_frames(&mut fm, &many, "255 tokens, nodes of three tokens"),
        25
    );
}

#[test]
fn a_statement_of_255_tree_nodes_with_unknowns_is_put_built_and_drawn_as_the_model_has_it() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let b = lab.build(&wrapped(41, 4, false));
    assert_eq!(tree_nodes(&b), 255, "the tree holds 255 nodes");
    assert_eq!(
        (b.tokens.len(), b.expr.len()),
        (254, 171),
        "and the model counts the tokens' nodes"
    );
    assert!(statement_within(&b.expr) && b.trailer.len() == 42);
    load_one(&mut fm, &b, "255 tree nodes");
    assert_eq!(assert_frames(&mut fm, &b, "255 tree nodes"), 25);
}

/// The statement's node table is refused with the status and nothing is left of it: `what` names
/// the 256th tree node.
fn refused_256th(lab: &Lab, what: &str, s: &T) {
    let b = lab.build(s);
    assert_eq!(tree_nodes(&b), 256, "{what}");
    assert!(b.tokens.len() <= MAX_STATEMENT_TOKENS, "{what}");
    let mut fm = open(&lab.bytes);
    assert_eq!(fm.put_built(&b).status(), 0, "{what}: put takes the tree");
    assert_eq!(fm.select(0xFF).status(), 0);
    let mark = u8::from(!b.trailer.is_empty());
    seed(&mut fm, "FV_UM", &[1 - mark]);
    let (before, picked) = (store(&mut fm), selection(&mut fm));
    let out = nodes_called(&mut fm, what);
    assert_eq!(out.status(), code("FM_ERR_LIMIT"), "{what}: the 256th node");
    assert_eq!(count(out), 0, "{what}");
    assert_eq!(fm.memory("FV_UM", 1), [mark], "{what}: fv_um");
    assert_eq!(fm.header().nodes, 0, "{what}: no table is built");
    assert_eq!(
        (store(&mut fm), selection(&mut fm)),
        (before, picked),
        "{what}"
    );
}

#[test]
fn the_256th_tree_node_is_refused_by_fm_nodes_unknown_leaf_or_variable_and_the_store_is_left_as_it_was()
 {
    let lab = lab();
    let last = lab.build(&wrapped(41, 5, true));
    assert_eq!(
        last.tree[last.tree.len() - 2..],
        [0xFF, *last.trailer.last().unwrap()]
    );
    refused_256th(lab, "the 256th is an unknown leaf", &wrapped(41, 5, true));
    let last = lab.build(&wrapped(41, 5, false));
    assert_eq!(last.tree.last(), Some(&(0x80 + lab.variable("x") as u8)));
    assert!(!last.trailer.is_empty());
    refused_256th(
        lab,
        "the 256th is a variable, unknowns before it",
        &wrapped(41, 5, false),
    );
    refused_256th(
        lab,
        "the 256th is a variable, no unknown",
        &same_with_variables(&wrapped(41, 5, false)),
    );
    for unknown_last in [false, true] {
        let b = lab.build(&wrapped(41, 4, unknown_last));
        let mut fm = open(&lab.bytes);
        assert_eq!(fm.put_built(&b).status(), 0);
        assert_eq!(fm.select(0xFF).status(), 0);
        let out = fm.nodes();
        assert_eq!(
            (out.status(), count(out)),
            (0, 171),
            "255 tree nodes are not, unknown last {unknown_last}"
        );
    }
}

fn same_with_variables(s: &T) -> T {
    match s {
        T::U(_) => T::V("ph"),
        T::V(name) => T::V(name),
        T::N(label, kids) => T::N(label, kids.iter().map(same_with_variables).collect()),
    }
}

/// A statement of `nodes` nodes in the model's count, holding unknowns: a chain of equalities.
fn of_nodes(lab: &Lab, nodes: usize) -> Built {
    let leaf = |i: usize| {
        if i.is_multiple_of(3) {
            T::U((i % 255) as u8)
        } else {
            T::V("ph")
        }
    };
    let b = lab.build(&equalities((nodes - 1) / 2, (nodes - 1) % 2, leaf, T::U(9)));
    assert_eq!(b.expr.len(), nodes);
    assert!(!b.trailer.is_empty());
    b
}

#[test]
fn fm_nodes_takes_384_nodes_over_several_statements_with_unknowns_and_refuses_the_385th() {
    let lab = lab();
    let bare = lab.build(&T::U(5));
    assert_eq!(bare.expr.len(), 1);
    let mut seen = 0;
    for (sizes, fits) in [([150, 150, 83], true), ([150, 150, 84], false)] {
        let mut fm = open(&lab.bytes);
        let all: Vec<Built> = sizes
            .iter()
            .map(|&n| of_nodes(lab, n))
            .chain([bare.clone()])
            .collect();
        for (i, b) in all.iter().enumerate() {
            assert_eq!(fm.put_built(b).status(), 0, "statement {i}");
        }
        for (i, &nodes) in sizes.iter().enumerate() {
            assert_eq!(
                fm.select(if i == 0 { 0xFF } else { i as u8 - 1 }).status(),
                0
            );
            let out = fm.nodes();
            assert_eq!((out.status(), count(out)), (0, nodes), "statement {i}");
        }
        let held: usize = sizes.iter().sum();
        assert_eq!(usize::from(fm.word("FV_NUSED")), held);
        assert_eq!(held + bare.expr.len(), if fits { 384 } else { 385 });
        assert_eq!(fm.select(2).status(), 0);
        let before = store(&mut fm);
        if fits {
            let out = fm.nodes();
            assert_eq!((out.status(), count(out)), (0, 1), "the 384th node");
            assert_eq!(fm.word("FV_NUSED"), 384);
        } else {
            seed(&mut fm, "FV_UM", &[0]);
            let out = nodes_called(&mut fm, "the 385th node");
            assert_eq!(out.status(), code("FM_ERR_LIMIT"), "the 385th node");
            assert_eq!(count(out), 0);
            assert_eq!(fm.memory("FV_UM", 1), [1], "fv_um");
            assert_eq!(fm.header().nodes, 0, "no table is built");
            assert_eq!(store(&mut fm), before, "the store");
        }
        seen += 1;
    }
    assert_eq!(seen, 2);
}

#[test]
fn a_store_of_768_tokens_with_unknowns_is_taken_and_the_769th_is_refused_with_the_store_as_it_was()
{
    let lab = lab();
    let three = lab.build(&of_tokens(3, |_| T::V("ph"), T::U(9)));
    let two = unknown_only(lab, 2);
    assert_eq!((three.trailer.len(), two.trailer.len()), (1, 1));
    assert_eq!((three.tokens.len(), two.tokens.len()), (3, 2));
    let mut seen = 0;
    for (sizes, taken, over) in [([255, 255, 255], 768, 770), ([255, 255, 254], 767, 769)] {
        let mut fm = filled(lab, &sizes);
        let total = sizes.iter().sum::<usize>();
        assert_eq!(usize::from(fm.word("FV_NTOK")), total);
        assert_eq!(fm.put_built(&three).status(), 0, "{taken} tokens");
        assert_eq!(usize::from(fm.word("FV_NTOK")), taken);
        assert_eq!(fm.select(0xFF).status(), 0);
        let before = store(&mut fm);
        let (picked, unk) = (selection(&mut fm), fm.memory("FV_UNK", 1));
        let regs = fm.stage_unknowns(&two.tokens, &two.tree, &two.trailer);
        let allowed = put_regions(&mut fm, two.tokens.len());
        let out = called(&mut fm, "FM_PUT", regs, &allowed, "the 769th token");
        assert_eq!(out.status(), code("FM_ERR_LIMIT"), "{over} tokens");
        assert_eq!(count(out), 0);
        assert_eq!(store(&mut fm), before, "{over} tokens: the store");
        assert_eq!((selection(&mut fm), fm.memory("FV_UNK", 1)), (picked, unk));
        assert_eq!(usize::from(fm.word("FV_NTOK")), taken);
        seen += 1;
    }
    assert_eq!(seen, 2);
    let mut fm = filled(lab, &[255, 255, 254]);
    let tail = unknown_only(lab, 2);
    for i in 0..2 {
        assert_eq!(fm.put_built(&tail).status(), 0, "bare unknown {i}");
    }
    assert_eq!(usize::from(fm.word("FV_NTOK")), MAX_TOKENS, "768 exactly");
    assert_eq!(
        fm.put_built(&tail).status(),
        code("FM_ERR_LIMIT"),
        "one more"
    );
}

/// The bytes of a statement with the most unknown tokens one may hold, the typecode and 254 of
/// them: a tree of 509 bytes and a trailer of 254. They stress fm_put at the edge of the store;
/// the tree is a "wi" followed by 254 leaves, which is not a tree fm_nodes takes.
fn most_unknowns(lab: &Lab) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let tokens: Vec<u8> = std::iter::once(lab.id("|-"))
        .chain(std::iter::repeat_n(0xFF, 254))
        .collect();
    let mut tree = lab.index_bytes("wi");
    tree.extend((0..254).flat_map(|n| [0xFF, n as u8]));
    let trailer: Vec<u8> = (0..254).map(|n| n as u8).collect();
    (tokens, tree, trailer)
}

fn end_of_store() -> u16 {
    constant_of(WITH_FM.labels, "FM_TREES") as u16 + room() as u16
}

#[test]
fn the_tree_with_the_most_unknown_leaves_fills_the_store_to_its_last_byte_and_one_byte_more_is_refused()
 {
    let lab = lab();
    let (tokens, tree, trailer) = most_unknowns(lab);
    assert_eq!((tree.len(), trailer.len()), (509, 254));
    let ph = 0x80 + lab.variable("ph") as u8;
    let ids = [lab.id("|-"), lab.id("ph")];
    let mut seen = 0;
    for (leading, status, what) in [
        (vec![ph], 0, "to the last byte"),
        (vec![ph, ph], 10, "a byte past it"),
    ] {
        let mut fm = open(&lab.bytes);
        let regs = fm.stage_put(&ids, &leading);
        assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0);
        let at = fm.word("FV_TRE");
        assert_eq!(
            end_of_store() - at,
            (2 + 509 + 254) - u16::from(status != 0),
            "{what}: the room left"
        );
        seed(&mut fm, "FV_UNK", &[0x33]);
        let before = store(&mut fm);
        let regs = fm.stage_unknowns(&tokens, &tree, &trailer);
        let out = if status == 0 {
            fm.rig.call("FM_PUT", regs)
        } else {
            let allowed = put_regions(&mut fm, tokens.len());
            called(&mut fm, "FM_PUT", regs, &allowed, what)
        };
        assert_eq!(out.status(), status, "{what}");
        if status == 0 {
            assert_eq!(count(out), 2, "the statements held");
            assert_eq!(fm.word("FV_TRE"), at + 2 + 509, "{what}: the free end");
            assert_eq!(fm.length_word(at), 509 | 0x8000, "{what}: the length word");
            assert_eq!(usize::from(fm.word("FV_NTOK")), 2 + 255);
            let page = fm.memory("FM_TREES", room());
            let from = usize::from(at - constant_of(WITH_FM.labels, "FM_TREES") as u16) + 2;
            assert_eq!(page[from..from + 509], tree[..], "{what}: the tree");
            let records = fm.memory("FM_TOKENS", 4 * 257);
            let numbers: Vec<u8> = records[8 + 4..].chunks(4).map(|r| r[0]).collect();
            assert_eq!(numbers, trailer, "{what}: the numbers kept in the records");
            assert!(records[8 + 4..].chunks(4).all(|r| r[3] == UNKNOWN_FLAGS));
        } else {
            assert_eq!(count(out), 0);
            assert_eq!(store(&mut fm), before, "{what}: the store");
            assert_eq!(fm.memory("FV_UNK", 1), [0x33], "{what}: fv_unk");
        }
        seen += 1;
    }
    assert_eq!(seen, 2);
}
