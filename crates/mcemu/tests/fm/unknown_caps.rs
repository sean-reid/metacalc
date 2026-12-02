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
use mcui::caps::{MAX_STATEMENT_TOKENS, MAX_TOKENS, statement_within};
use mcui::expr::{Expr, Shape};

/// A statement's tree: a variable, an unknown, or a syntax node over its children.
#[derive(Clone)]
pub enum S {
    U(u8),
    V(&'static str),
    N(&'static str, Vec<S>),
}

fn shape(s: &S) -> Shape {
    let tok = Shape::tok;
    match s {
        S::U(n) => Shape::leaf(&format!("?{n}")),
        S::V(name) => Shape::leaf(name),
        S::N("wi", k) => Shape::node(vec![
            tok("("),
            shape(&k[0]),
            tok("->"),
            shape(&k[1]),
            tok(")"),
        ]),
        S::N("wa", k) => Shape::node(vec![
            tok("("),
            shape(&k[0]),
            tok("/\\"),
            shape(&k[1]),
            tok(")"),
        ]),
        S::N("wn", k) => Shape::node(vec![tok("-."), shape(&k[0])]),
        S::N("wceq", k) => Shape::node(vec![shape(&k[0]), tok("="), shape(&k[1])]),
        S::N("cv", k) => Shape::node(vec![shape(&k[0])]),
        S::N(label, _) => panic!("no shape for {label}"),
    }
}

fn index_bytes(lab: &Lab, label: &str) -> Vec<u8> {
    let trees = lab
        .library
        .sections
        .as_ref()
        .unwrap()
        .trees
        .as_ref()
        .unwrap();
    let number = usize::from(number_of(&lab.bytes, label));
    match trees.syntax.iter().position(|s| s.assertion == number) {
        Some(i) if i < 127 => vec![i as u8],
        other => panic!("{label} is not a one byte syntax axiom: {other:?}"),
    }
}

fn tree_of(lab: &Lab, s: &S, out: &mut Vec<u8>) {
    match s {
        S::U(n) => out.extend([0xFF, *n]),
        S::V(name) => out.push(0x80 + lab.variable(name) as u8),
        S::N(label, kids) => {
            out.extend(index_bytes(lab, label));
            kids.iter().for_each(|k| tree_of(lab, k, out));
        }
    }
}

pub fn built(lab: &Lab, s: &S) -> Built {
    let expr = Expr::build(vec!["|-".into()], &shape(s));
    let (mut tokens, mut trailer) = (Vec::new(), Vec::new());
    for token in expr.tokens() {
        match token.strip_prefix('?') {
            Some(n) => {
                tokens.push(0xFF);
                trailer.push(n.parse().unwrap());
            }
            None => tokens.push(lab.id(token)),
        }
    }
    let mut tree = Vec::new();
    tree_of(lab, s, &mut tree);
    Built {
        expr,
        tokens,
        tree,
        trailer,
    }
}

/// A statement of exactly `tokens` tokens, the typecode included: `m` negations over a chain of
/// conjunctions whose left sides are `leaf(i)`, ending in `tail`. Needs 2 tokens or more.
pub fn of_tokens(tokens: usize, leaf: impl Fn(usize) -> S, tail: S) -> S {
    let (k, m) = ((tokens - 2) / 4, (tokens - 2) % 4);
    let mut s = tail;
    for i in (0..k).rev() {
        s = S::N("wa", vec![leaf(i), s]);
    }
    for _ in 0..m {
        s = S::N("wn", vec![s]);
    }
    s
}

/// A chain of `k` equalities whose left sides are `leaf(i)` ending in `tail`, under `m`
/// negations: every operator has one token of its own, so a statement of it has as many tokens
/// as nodes and one more with its typecode: 2k + 1 + m of each below the typecode.
pub fn equalities(k: usize, m: usize, leaf: impl Fn(usize) -> S, tail: S) -> S {
    let mut s = tail;
    for i in (0..k).rev() {
        s = S::N("wceq", vec![leaf(i), s]);
    }
    for _ in 0..m {
        s = S::N("wn", vec![s]);
    }
    s
}

/// `m` negations over `k` implications whose left sides are an equality of two class wrappers.
/// A wrapper is a tree node whose only part is its child, which the model's Expr does not count
/// as a node: 6k + 5 + m tree nodes, 4k + 3 + m nodes and 6k + 4 + m tokens with the typecode.
pub fn wrapped(k: usize, m: usize) -> S {
    let eq = |i: usize| {
        let wrap = |s| S::N("cv", vec![s]);
        S::N(
            "wceq",
            vec![wrap(S::U((i * 5 % 255) as u8)), wrap(S::V("x"))],
        )
    };
    let mut s = eq(k);
    for i in (0..k).rev() {
        s = S::N("wi", vec![eq(i), s]);
    }
    for _ in 0..m {
        s = S::N("wn", vec![s]);
    }
    s
}

/// The nodes of the tree a statement is put with: a node is a byte, an unknown leaf two.
pub fn tree_nodes(b: &Built) -> usize {
    b.tree.len() - b.trailer.len()
}

fn some_unknowns(i: usize) -> S {
    if i.is_multiple_of(9) {
        S::U((i * 7 % 255) as u8)
    } else {
        S::V("ph")
    }
}

fn tokens_of(lab: &Lab, tokens: usize) -> Built {
    let b = built(lab, &of_tokens(tokens, some_unknowns, S::V("ps")));
    assert_eq!(b.expr.tokens().len(), tokens);
    b
}

fn unknown_only(lab: &Lab, tokens: usize) -> Built {
    let tail = S::U(9);
    let b = built(lab, &of_tokens(tokens, |_| S::V("ph"), tail));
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
            S::U((i * 2 % 255) as u8)
        } else {
            S::V("ph")
        }
    };
    let b = built(lab, &equalities(126, 1, every_third, S::U(254)));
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
    let b = built(lab, &wrapped(41, 4));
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

#[test]
fn the_256th_tree_node_is_refused_by_fm_nodes_and_the_store_is_left_as_it_was() {
    let lab = lab();
    let mut seen = 0;
    for (what, with_unknowns) in [("unknowns", true), ("variables", false)] {
        let mut s = wrapped(41, 5);
        if !with_unknowns {
            s = same_with_variables(&s);
        }
        let b = built(lab, &s);
        assert_eq!(tree_nodes(&b), 256, "{what}");
        assert!(b.tokens.len() <= MAX_STATEMENT_TOKENS, "{what}");
        assert_eq!(b.trailer.is_empty(), !with_unknowns);
        let mut fm = open(&lab.bytes);
        assert_eq!(fm.put_built(&b).status(), 0, "{what}: put takes the tree");
        assert_eq!(fm.select(0xFF).status(), 0);
        seed(&mut fm, "FV_UM", &[0]);
        let (before, picked) = (store(&mut fm), selection(&mut fm));
        let out = fm.nodes();
        assert_eq!(out.status(), code("FM_ERR_LIMIT"), "{what}: the 256th node");
        assert_eq!(count(out), 0, "{what}");
        assert_eq!(fm.header().nodes, 0, "{what}: no table is built");
        assert_eq!(
            (store(&mut fm), selection(&mut fm)),
            (before, picked),
            "{what}"
        );
        seen += 1;
    }
    assert_eq!(seen, 2);
    let b = built(lab, &wrapped(41, 4));
    let mut fm = open(&lab.bytes);
    assert_eq!(fm.put_built(&b).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    let out = fm.nodes();
    assert_eq!(
        (out.status(), count(out)),
        (0, 171),
        "255 tree nodes are not"
    );
}

fn same_with_variables(s: &S) -> S {
    match s {
        S::U(_) => S::V("ph"),
        S::V(name) => S::V(name),
        S::N(label, kids) => S::N(label, kids.iter().map(same_with_variables).collect()),
    }
}

#[test]
fn a_store_of_768_tokens_with_unknowns_is_taken_and_the_769th_is_refused_with_the_store_as_it_was()
{
    let lab = lab();
    let three = built(lab, &of_tokens(3, |_| S::V("ph"), S::U(9)));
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
        let out = fm.put_built(&two);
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

/// The statement with the most unknown tokens one may hold, the typecode and 254 of them, with a
/// tree of 255 nodes whose leaves are those unknowns: 509 bytes and a trailer of 254.
fn most_unknowns(lab: &Lab) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let tokens: Vec<u8> = std::iter::once(lab.id("|-"))
        .chain(std::iter::repeat_n(0xFF, 254))
        .collect();
    let mut tree = index_bytes(lab, "wi");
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
        let out = fm.rig.call("FM_PUT", regs);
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
