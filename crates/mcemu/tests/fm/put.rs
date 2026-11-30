//! fm_put, fm_drop, fm_trim and fm_fit_each on the image that holds fm alone: a statement put with
//! the tokens and tree a stored one has is that stored statement, a refused put changes nothing,
//! a trim leaves the store as if the later statements were never put, and a walk's mark closes
//! fm to everything but fm_drop.

use crate::fixture;
use crate::nodes::Model;
use crate::rig::*;
use crate::support::*;
use mcui::fold::{Folds, fit_one, layout};
use mcui::{canvas::TEXT_WIDTH, expr::Expr};

const NOT_OPEN: u8 = 1;
const BAD: u8 = 6;
const INDEX: u8 = 7;
const LIMIT: u8 = 10;
pub const SESSION_WRITES: [&str; 5] = ["FV_OPEN", "FV_SP", "FV_P5", "FV_IFF", "FV_THEN"];

fn constant(name: &str) -> u16 {
    constant_of(WITH_FM.labels, name) as u16
}

impl Fm {
    pub fn drop_all(&mut self) -> Out {
        self.rig.call("FM_DROP", Regs::default())
    }

    pub fn trim(&mut self, index: u8) -> Out {
        let regs = Regs {
            de: u16::from(index),
            ..Regs::default()
        };
        self.rig.call("FM_TRIM", regs)
    }

    pub fn fit_each(&mut self, rows: usize, hyp: usize, concl: usize) -> Out {
        let regs = Regs {
            bc: (rows as u16) << 8,
            de: ((hyp as u16) << 8) | concl as u16,
            ..Regs::default()
        };
        self.rig.call("FM_FIT_EACH", regs)
    }

    pub fn word(&mut self, name: &str) -> u16 {
        u16::from_le_bytes(self.memory(name, 2).try_into().unwrap())
    }

    pub fn set_word(&mut self, name: &str, value: u16) {
        let at = usize::from(self.rig.label(name) - SPARE_BASE);
        self.rig.m.ram_page(SPARE_PAGE)[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    /// Puts a statement of `tokens` (symbol ids) with `tree`, as pw_goal leaves them: the tokens
    /// in FM_SCRATCH and the tree's bytes after a length word that holds a marker, at fv_tre, as
    /// far as the store holds; fm_put writes the length.
    pub fn put(&mut self, tokens: &[u8], tree: &[u8]) -> Out {
        let regs = self.stage_put(tokens, tree);
        self.rig.call("FM_PUT", regs)
    }

    /// Everything `put` does but the call: the tokens and the tree in place, and the registers.
    pub fn stage_put(&mut self, tokens: &[u8], tree: &[u8]) -> Regs {
        let scratch = self.rig.label("FM_SCRATCH");
        self.rig.poke(scratch, &[0xE7; 256]);
        self.rig.poke(scratch, tokens);
        let at = usize::from(self.word("FV_TRE") - SPARE_BASE);
        let end = usize::from(constant("FM_TREES") - SPARE_BASE) + 0x300;
        let mut bytes = 0xBEEFu16.to_le_bytes().to_vec();
        bytes.extend(tree);
        bytes.truncate(end - at);
        self.rig.m.ram_page(SPARE_PAGE)[at..at + bytes.len()].copy_from_slice(&bytes);
        Regs {
            bc: (tokens.len() as u16) << 8,
            hl: tree.len() as u16,
            ..Regs::default()
        }
    }

    /// The walk's mark in the kernel's ready word.
    pub fn mark(&mut self, value: &str) {
        self.set_word("KV_READY", constant(value));
    }

    pub fn ready(&mut self) -> u16 {
        self.word("KV_READY")
    }

    /// The symbol ids and the tree of statement `k` of assertion `n`, as the library stores them.
    pub fn parts(&mut self, n: u16, k: u8) -> Option<(Vec<u8>, Vec<u8>)> {
        assert_eq!(self.statement(n, k).status(), 0);
        let count = usize::from(self.memory("FV_COUNT", 1)[0]);
        let records = self.memory("FM_TOKENS", 4 * count);
        let ids = records.chunks(4).map(|r| r[0]).collect();
        let tree = self.rig.tree(n, k);
        if tree.status != 0 {
            return None;
        }
        let mut bytes = Vec::new();
        while bytes.len() < usize::from(tree.len) {
            let take = (usize::from(tree.len) - bytes.len()).min(256) as u16;
            let (status, more) = self.rig.read(tree.offset + bytes.len() as u32, take);
            assert_eq!(status, 0);
            bytes.extend(more);
        }
        Some((ids, bytes))
    }
}

/// What fm keeps of its store: the variables the store's contract names, the headers and token
/// records it holds, the trees and the node rows in use.
#[derive(Debug, PartialEq, Eq)]
pub struct Store {
    pub vars: Vec<u8>,
    pub headers: Vec<u8>,
    pub tokens: Vec<u8>,
    pub trees: Vec<u8>,
    pub rows: Vec<Vec<u8>>,
}

/// The statement selected and the cursor.
pub fn selection(fm: &mut Fm) -> (u16, Vec<u8>) {
    (fm.word("FV_HDR"), fm.memory("FV_CURN", 1))
}

pub fn store(fm: &mut Fm) -> Store {
    let mut vars = Vec::new();
    for (name, len) in [
        ("FV_NW", 1),
        ("FV_NTOK", 2),
        ("FV_TOKP", 2),
        ("FV_NUSED", 2),
        ("FV_LAST", 1),
        ("FV_NHYPS", 1),
        ("FV_CURN", 1),
        ("FV_TRE", 2),
        ("FV_WALK", 1),
        ("FV_OPEN", 2),
        ("FV_FALL", 1),
    ] {
        vars.extend(fm.memory(name, len));
    }
    let nw = usize::from(fm.memory("FV_NW", 1)[0]);
    let ntok = usize::from(fm.word("FV_NTOK"));
    let tre = usize::from(fm.word("FV_TRE").saturating_sub(constant("FM_TREES")));
    let used = usize::from(fm.word("FV_NUSED"));
    Store {
        vars,
        headers: fm.memory("FM_HDR", nw * 8),
        tokens: fm.memory("FM_TOKENS", ntok * 4),
        trees: fm.memory("FM_TREES", tre),
        rows: ["FM_FIRST", "FM_LAST", "FM_DEPTH", "FM_FOLDS"]
            .iter()
            .map(|p| fm.memory(p, used))
            .collect(),
    }
}

pub fn open(bytes: &[u8]) -> Fm {
    let mut fm = Fm::new(bytes);
    assert_eq!(fm.drop_all().status(), 0);
    fm
}

pub fn number_of(bytes: &[u8], label: &str) -> u16 {
    decoded(bytes)
        .assertions
        .iter()
        .position(|a| a.label == label)
        .unwrap() as u16
}

/// A library statement as (assertion, statement number): the conclusion first, then the
/// hypotheses in order, the order a view puts them in.
pub fn view_of(bytes: &[u8], label: &str) -> Vec<(u16, u8)> {
    view_of_n(bytes, number_of(bytes, label))
}

fn view_of_n(bytes: &[u8], n: u16) -> Vec<(u16, u8)> {
    let hyps = Model::new(bytes).hyps(n);
    std::iter::once((n, 0xFF))
        .chain((0..hyps).map(|k| (n, k as u8)))
        .collect()
}

/// Puts the statements, one fm_nodes each in turn, and returns the store.
pub fn put_all(fm: &mut Fm, parts: &[(Vec<u8>, Vec<u8>)]) {
    for (i, (ids, tree)) in parts.iter().enumerate() {
        assert_eq!(fm.put(ids, tree).status(), 0, "put {i}");
        let select = fm.select(if i == 0 { 0xFF } else { (i - 1) as u8 });
        assert_eq!(select.status(), 0, "select {i}");
        assert_eq!(fm.nodes().status(), 0, "nodes {i}");
    }
}

pub fn parts_of(fm: &mut Fm, view: &[(u16, u8)]) -> Vec<(Vec<u8>, Vec<u8>)> {
    view.iter()
        .map(|&(n, k)| fm.parts(n, k).expect("the statement has a tree"))
        .collect()
}

#[test]
fn a_put_statement_is_the_stored_one_for_every_statement_of_the_fixture() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let all = statements(&decoded(&bytes));
    let mut fm = Fm::new(&bytes);
    let (mut compared, mut built, mut refused, mut wide, mut skipped) = (0, 0, 0, 0, 0);
    for (n, k, tokens) in &all {
        let what = format!("statement {k} of assertion {n}");
        let Some((ids, tree)) = fm.parts(*n, *k) else {
            skipped += 1;
            continue;
        };
        let nodes = fm.nodes();
        let stored = (
            fm.memory("FM_TOKENS", 4 * ids.len()),
            fm.memory("FM_HDR", 8),
            nodes.status(),
            count(nodes),
        );
        let planes = |fm: &mut Fm, rows: usize| {
            ["FM_FIRST", "FM_LAST", "FM_DEPTH", "FM_FOLDS"].map(|p| fm.memory(p, rows))
        };
        let stored_rows = planes(&mut fm, stored.3);
        assert_eq!(fm.drop_all().status(), 0, "{what}");
        assert_eq!(fm.put(&ids, &tree).status(), 0, "{what}: put");
        assert_eq!(fm.select(0xFF).status(), 0, "{what}: select");
        let nodes = fm.nodes();
        let put = (
            fm.memory("FM_TOKENS", 4 * ids.len()),
            fm.memory("FM_HDR", 8),
            nodes.status(),
            count(nodes),
        );
        assert_eq!(put.0, stored.0, "{what}: token records");
        assert_eq!(put.2, stored.2, "{what}: fm_nodes status");
        assert_eq!(put.3, stored.3, "{what}: node count");
        for i in [0, 1, 2, 3, 4, 5, 7] {
            assert_eq!(put.1[i], stored.1[i], "{what}: header byte {i}");
        }
        assert_eq!(stored.1[6], *k, "{what}: the stored number");
        assert_eq!(put.1[6], 0xFE, "{what}: the mark of a put statement");
        assert_eq!(planes(&mut fm, put.3), stored_rows, "{what}: node rows");
        if put.2 == 0 {
            built += 1;
            let want = model.table(*n, *k);
            assert_eq!(fm.table(put.3), want, "{what}: the model's nodes");
            wide += usize::from(tokens.len() > 100);
        } else {
            refused += 1;
        }
        compared += 1;
    }
    println!(
        "{compared} statements compared, {built} with a table, {refused} refused, {wide} over 100 tokens, {skipped} with no tree"
    );
    assert_eq!(
        (compared, built, skipped),
        (all.len() - 2, all.len() - 2, 2)
    );
    assert_eq!(compared + skipped, all.len());
    assert_eq!(wide, 7, "statements of over 100 tokens");
}

#[test]
fn the_conclusion_of_weq_is_wceq_over_two_cv_nodes_stored_and_put() {
    let bytes = fixture::nodes_library();
    let n = number_of(&bytes, "eqshape");
    let want = Model::new(&bytes).table(n, 0xFF);
    assert_eq!(want.len(), 3, "the root and the two set variables");
    let mut fm = Fm::new(&bytes);
    assert_eq!(fm.built(n, 0xFF), want, "stored");
    let (ids, tree) = fm.parts(n, 0xFF).unwrap();
    assert_eq!(tree.len(), 5, "wceq, cv, x, cv, y: five bytes");
    assert_eq!(fm.drop_all().status(), 0);
    assert_eq!(fm.put(&ids, &tree).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    let out = fm.nodes();
    assert_eq!((out.status(), count(out)), (0, 3));
    assert_eq!(fm.table(3), want, "put");
}

#[test]
fn a_refused_put_leaves_the_store_the_counts_the_tree_store_and_the_selection_as_they_were() {
    let bytes = fixture::nodes_library();
    let mut fm = Fm::new(&bytes);
    let small = fm.parts(number_of(&bytes, "ax-1"), 0xFF).unwrap();
    let wide = fm.parts(number_of(&bytes, "longest"), 0xFF).unwrap();
    assert_eq!(wide.0.len(), 255);
    // 32 statements, then the 33rd.
    assert_eq!(fm.drop_all().status(), 0);
    for i in 0..32 {
        assert_eq!(fm.put(&small.0, &small.1).status(), 0, "put {i}");
    }
    assert_eq!(fm.select(30).status(), 0);
    let (before, picked) = (store(&mut fm), selection(&mut fm));
    assert_eq!(
        fm.put(&small.0, &small.1).status(),
        LIMIT,
        "the 33rd statement"
    );
    assert_eq!((store(&mut fm), selection(&mut fm)), (before, picked));
    // 768 tokens exactly, then one more.
    assert_eq!(fm.drop_all().status(), 0);
    for i in 0..3 {
        assert_eq!(fm.put(&wide.0, &wide.1).status(), 0, "255 tokens, put {i}");
    }
    assert_eq!(fm.put(&[1, 1, 1], &small.1).status(), 0);
    assert_eq!(fm.word("FV_NTOK"), 768);
    assert_eq!(fm.select(0xFF).status(), 0);
    let before = store(&mut fm);
    assert_eq!(fm.put(&[1], &small.1).status(), LIMIT, "the 769th token");
    assert_eq!(store(&mut fm), before);
    // A symbol past the glyph map, first and last of a run, and a token wider than a byte holds
    // is the font's to refuse, so the ids alone are what this checks.
    assert_eq!(fm.drop_all().status(), 0);
    assert_eq!(fm.put(&small.0, &small.1).status(), 0);
    let before = store(&mut fm);
    let symbols = fm.memory("FV_NSYMS", 1)[0];
    assert_eq!(fm.put(&[symbols], &small.1).status(), BAD);
    assert_eq!(fm.put(&[0, symbols, 0], &small.1).status(), BAD);
    assert_eq!(store(&mut fm), before);
    assert_eq!(fm.drop_all().status(), 0);
    assert_eq!(
        fm.put(&[symbols - 1], &small.1).status(),
        0,
        "the last symbol id, alone"
    );
    let before = store(&mut fm);
    assert_eq!(
        fm.put(&[symbols], &small.1).status(),
        BAD,
        "the first past it"
    );
    assert_eq!(store(&mut fm), before);
}

#[test]
fn the_tree_store_is_full_to_the_byte_and_one_more_byte_is_refused() {
    let bytes = fixture::library();
    let mut fm = open(&bytes);
    let ids = [0u8, 1];
    let room = 0x300 - 2;
    let tree = vec![0x55u8; room];
    assert_eq!(fm.put(&ids, &tree).status(), 0, "the tree fills the store");
    assert_eq!(fm.word("FV_TRE"), constant("FM_TREES") + 0x300);
    assert_eq!(fm.drop_all().status(), 0);
    let before = store(&mut fm);
    assert_eq!(fm.put(&ids, &vec![0x55u8; room + 1]).status(), LIMIT);
    assert_eq!(store(&mut fm), before);
    assert_eq!(
        fm.put(&ids, &[]).status(),
        0,
        "an empty tree is a put the table refuses"
    );
    assert_eq!(fm.put(&ids, &vec![0x55u8; room - 2]).status(), 0);
    let before = store(&mut fm);
    assert_eq!(
        fm.put(&ids, &[1]).status(),
        LIMIT,
        "no byte is left for a second one"
    );
    assert_eq!(store(&mut fm), before);
    let huge = Regs {
        bc: 2 << 8,
        hl: 0xFFFF,
        ..Regs::default()
    };
    assert_eq!(
        fm.rig.call("FM_PUT", huge).status(),
        LIMIT,
        "a length that wraps"
    );
    assert_eq!(store(&mut fm), before);
}

#[test]
fn trimming_at_each_index_is_a_store_that_never_held_the_later_statements() {
    let bytes = fixture::proofs();
    let mut fm = Fm::new(&bytes);
    let view = view_of(&bytes, "ax-mp");
    assert!(view.len() >= 3, "{view:?}");
    let parts = parts_of(&mut fm, &view);
    for cut in 1..parts.len() {
        let mut full = open(&bytes);
        put_all(&mut full, &parts);
        assert_eq!(full.trim(cut as u8).status(), 0, "trim {cut}");
        let mut reference = open(&bytes);
        put_all(&mut reference, &parts[..cut]);
        assert_eq!(store(&mut full), store(&mut reference), "cut at {cut}");
        assert_eq!(full.memory("FV_CURN", 1), [0xFF], "the cursor is cleared");
        let hdr = constant("FM_HDR");
        assert_eq!(full.word("FV_HDR"), hdr, "the conclusion is selected");
        for (i, p) in parts.iter().enumerate().skip(cut) {
            assert_eq!(full.put(&p.0, &p.1).status(), 0, "put {i} again");
            assert_eq!(
                full.select(if i == 0 { 0xFF } else { (i - 1) as u8 })
                    .status(),
                0
            );
            assert_eq!(full.nodes().status(), 0);
        }
        let mut whole = open(&bytes);
        put_all(&mut whole, &parts);
        assert_eq!(
            store(&mut full),
            store(&mut whole),
            "puts go on after {cut}"
        );
    }
}

#[test]
fn trim_to_nothing_keeps_the_width_cache_and_an_index_past_the_count_is_refused() {
    let bytes = fixture::proofs();
    let mut fm = Fm::new(&bytes);
    let view = view_of(&bytes, "ax-mp");
    let parts = parts_of(&mut fm, &view);
    let mut fm = open(&bytes);
    put_all(&mut fm, &parts);
    let widths = fm.memory("FM_SYMF", 256);
    assert!(widths.iter().any(|&b| b & 0x80 != 0));
    let before = store(&mut fm);
    for e in [parts.len() as u8, 0xFF, 32] {
        let out = Regs {
            a: 0x55,
            bc: 0x5555,
            hl: 0x5555,
            de: u16::from(e),
            ..Regs::default()
        };
        assert_eq!(fm.rig.call("FM_TRIM", out).status(), INDEX, "index {e}");
        assert_eq!(store(&mut fm), before);
    }
    fm.set_word("FV_TRE", constant("FM_TREES") + 9);
    let out = fm.trim(0);
    assert_eq!(out.status(), 0);
    let empty = store(&mut fm);
    assert_eq!(
        (empty.tokens.len(), empty.headers.len(), empty.trees.len()),
        (0, 0, 0)
    );
    assert_eq!(fm.memory("FM_SYMF", 256), widths, "the cache stays");
    assert_eq!(fm.trim(0).status(), INDEX, "nothing is left to trim");
    assert_eq!(fm.nodes().status(), INDEX, "nothing is selected");
}

#[test]
fn put_statements_are_selected_by_the_order_they_were_put_and_the_first_is_the_conclusion() {
    let bytes = fixture::proofs();
    let mut fm = Fm::new(&bytes);
    let view = view_of(&bytes, "ax-mp");
    let parts = parts_of(&mut fm, &view);
    let mut fm = open(&bytes);
    assert_eq!(fm.select(0xFF).status(), INDEX, "nothing is put");
    for (i, p) in parts.iter().enumerate() {
        assert_eq!(fm.put(&p.0, &p.1).status(), 0);
        assert_eq!(
            fm.memory("FV_LAST", 1),
            [0],
            "the first put is the conclusion"
        );
        assert_eq!(usize::from(fm.memory("FV_NHYPS", 1)[0]), i);
    }
    let last = |fm: &mut Fm| fm.select(0xFF);
    let out = last(&mut fm);
    assert_eq!((out.status(), count(out)), (0, parts[0].0.len()));
    for k in 0..parts.len() - 1 {
        let out = fm.select(k as u8);
        assert_eq!(
            (out.status(), count(out)),
            (0, parts[k + 1].0.len()),
            "hyp {k}"
        );
    }
    assert_eq!(fm.select((parts.len() - 1) as u8).status(), INDEX);
}

#[test]
fn a_store_loaded_from_the_library_is_numbered_as_before_whatever_was_put_and_dropped() {
    let bytes = fixture::proofs();
    let n = number_of(&bytes, "ax-mp");
    let model = Model::new(&bytes);
    let mut fresh = Fm::new(&bytes);
    let mut used = Fm::new(&bytes);
    let parts = parts_of(&mut used, &view_of(&bytes, "ax-mp"));
    assert_eq!(used.drop_all().status(), 0);
    put_all(&mut used, &parts);
    used.mark("FM_WALKED");
    assert_eq!(used.drop_all().status(), 0);
    let widths = |fm: &mut Fm| {
        (
            fm.assertion(n),
            fm.memory("FV_LAST", 1),
            fm.memory("FV_NHYPS", 1),
        )
    };
    let (a, b) = (widths(&mut fresh), widths(&mut used));
    assert_eq!((a.0.status(), count(a.0)), (0, model.hyps(n) + 1));
    assert_eq!((b.0.status(), count(b.0)), (a.0.status(), count(a.0)));
    assert_eq!(a.1, [model.hyps(n) as u8], "the conclusion is last");
    assert_eq!((b.1, b.2), (a.1, a.2));
    for k in (0..model.hyps(n) as u8).chain([0xFF]) {
        let (x, y) = (fresh.select(k), used.select(k));
        assert_eq!((x.status(), count(x)), (y.status(), count(y)), "select {k}");
        assert_eq!(x.status(), 0);
    }
    assert_eq!(fresh.select(model.hyps(n) as u8).status(), INDEX);
    assert_eq!(used.select(model.hyps(n) as u8).status(), INDEX);
    let (x, y) = (fresh.fit(6, 84, 92), used.fit(6, 84, 92));
    assert_eq!((x.status(), x.hl), (0, y.hl), "fm_fit");
    assert_eq!(store(&mut fresh).tokens, store(&mut used).tokens);
}

pub fn rows_of(expr: &Expr, width: usize, rows: usize) -> usize {
    let folds: Folds = fit_one(expr, width, rows);
    layout(expr, &folds, width).rows()
}

#[test]
fn fm_fit_each_fits_every_statement_alone_as_the_models_fit_one_does() {
    let bytes = fixture::proofs();
    let model = Model::new(&bytes);
    let mut seen_difference = false;
    let mut cases = 0;
    let with_hyps: Vec<u16> = (0..decoded(&bytes).assertions.len() as u16)
        .filter(|&n| model.hyps(n) >= 1 && model.hyps(n) <= 6)
        .take(14)
        .collect();
    assert_eq!(with_hyps.len(), 14);
    for n in with_hyps {
        let label = format!("assertion {n}");
        let mut fm = Fm::new(&bytes);
        let view = view_of_n(&bytes, n);
        let parts = parts_of(&mut fm, &view);
        for take in 1..=parts.len().min(4) {
            for (rows, hyp, concl) in [(3, TEXT_WIDTH - 12, 90), (6, 40, 60), (2, 30, 50)] {
                let mut each = open(&bytes);
                put_all(&mut each, &parts[..take]);
                let out = each.fit_each(rows, hyp, concl);
                assert_eq!(out.status(), 0, "{label} {take}");
                let mut want = 0;
                for (i, &(a, k)) in view[..take].iter().enumerate() {
                    let expr = model.expr(a, k);
                    let r = if i == 0 {
                        let r = rows_of(&expr, concl, rows);
                        if r <= rows {
                            r
                        } else {
                            rows_of(&expr, concl, 1)
                        }
                    } else {
                        rows_of(&expr, hyp, 1)
                    };
                    let width = if i == 0 { concl } else { hyp };
                    let sel = each.select(if i == 0 { 0xFF } else { (i - 1) as u8 });
                    assert_eq!(sel.status(), 0);
                    assert_eq!(count(each.rows(width)), r, "{label} {take}: statement {i}");
                    want += r;
                }
                assert_eq!(
                    usize::from(out.hl),
                    want,
                    "{label} {take}: the lines together"
                );
                let mut together = open(&bytes);
                put_all(&mut together, &parts[..take]);
                let fit = together.fit(rows, hyp, concl);
                assert_eq!(fit.status(), 0);
                seen_difference |= fit.hl != out.hl;
                if take > rows {
                    assert_eq!(fit.hl, out.hl, "more statements than lines: the same path");
                }
                cases += 1;
            }
        }
    }
    println!("{cases} cases, fm_fit differs from fm_fit_each in some");
    assert!(
        seen_difference,
        "a case where fm_fit would fit them together"
    );
    assert_eq!(cases, 111);
}

#[test]
fn after_a_walk_every_entry_but_fm_drop_is_refused_and_fm_drop_is_refused_after_them() {
    let bytes = fixture::proofs();
    let page_of = |fm: &mut Fm| fm.rig.m.ram_page(SPARE_PAGE).to_vec();
    let entries: [(&str, Regs); 14] = [
        ("FM_STATEMENT", Regs::default()),
        ("FM_ASSERTION", Regs::default()),
        ("FM_SELECT", Regs::default()),
        ("FM_NODES", Regs::default()),
        ("FM_ROWS", Regs::default()),
        ("FM_FOLD", Regs::default()),
        ("FM_FOLDED", Regs::default()),
        ("FM_CURSOR", Regs::default()),
        ("FM_STEP", Regs::default()),
        ("FM_SPAN", Regs::default()),
        ("FM_CLIP", Regs::default()),
        ("FM_DRAW", Regs::default()),
        ("FM_FIT", Regs::default()),
        ("FM_TRIM", Regs::default()),
    ];
    for (target, regs) in entries.into_iter().chain([
        ("FM_PUT", Regs::default()),
        ("FM_FIT_EACH", Regs::default()),
    ]) {
        let mut fm = Fm::new(&bytes);
        assert_eq!(fm.drop_all().status(), 0);
        fm.mark("FM_WALKED");
        let before = page_of(&mut fm);
        let out = fm.rig.call(
            target,
            Regs {
                a: 0x55,
                bc: 0x0505,
                de: 0x0505,
                hl: 0x0505,
                ..regs
            },
        );
        assert_eq!(out.status(), NOT_OPEN, "{target}");
        assert_eq!(
            fm.ready(),
            constant("FM_OWNED"),
            "{target}: the session marks fm's own"
        );
        let after = page_of(&mut fm);
        let ok = |at: usize| {
            let a = SPARE_BASE + at as u16;
            let inside = |name: &str, len: u16| {
                let start = fm.rig.label(name);
                (start..start + len).contains(&a)
            };
            SESSION_WRITES.iter().any(|v| inside(v, 2))
                || inside("KV_READY", 2)
                || inside("FM_STACK", 0x100)
        };
        let stray: Vec<u16> = (0..before.len())
            .filter(|&i| before[i] != after[i] && !ok(i))
            .map(|i| SPARE_BASE + i as u16)
            .collect();
        assert!(stray.is_empty(), "{target}: wrote {stray:X?}");
        assert_eq!(fm.memory("FV_OPEN", 2), [0, 0], "{target}: fm closed");
        assert_eq!(
            fm.drop_all().status(),
            NOT_OPEN,
            "{target}: then fm_drop is refused"
        );
    }
}

#[test]
fn fm_drop_takes_a_walk_over_and_a_plain_drop_clears_the_mark_the_build_reads() {
    let bytes = fixture::proofs();
    let mut fm = Fm::new(&bytes);
    let n = number_of(&bytes, "ax-mp");
    assert_eq!(fm.assertion(n).status(), 0);
    fm.set_word("FV_TRE", constant("FM_TREES") + 77);
    let at = usize::from(fm.rig.label("FV_WALK") - SPARE_BASE);
    fm.rig.m.ram_page(SPARE_PAGE)[at] = 9;
    let symf = fm.memory("FM_SYMF", 256);
    assert!(symf.iter().any(|&b| b & 0x80 != 0), "widths were measured");
    let out = fm.drop_all();
    assert_eq!(out.status(), 0);
    assert_eq!(
        fm.memory("FV_WALK", 1),
        [0],
        "an owned drop clears the walk's mark"
    );
    assert_eq!(
        fm.memory("FM_SYMF", 256),
        vec![0; 256],
        "widths are measured again"
    );
    assert_eq!(fm.word("FV_TRE"), constant("FM_TREES"));
    let empty = store(&mut fm);
    assert_eq!((empty.tokens.len(), empty.headers.len()), (0, 0));
    assert_eq!(fm.nodes().status(), INDEX);
    assert_eq!(fm.ready(), constant("FM_OWNED"));
    fm.mark("FM_WALKED");
    assert_eq!(fm.drop_all().status(), 0);
    assert_eq!(fm.memory("FV_WALK", 1), [1], "a walk's drop sets it");
    assert_eq!(fm.ready(), constant("FM_OWNED"));
    assert_eq!(fm.assertion(n).status(), 0);
    assert_eq!(fm.nodes().status(), 0);
    assert_eq!(
        fm.memory("FV_WALK", 1),
        [0],
        "the first node table clears it"
    );
    fm.rig.m.ram_page(SPARE_PAGE)[at] = 9;
    assert_eq!(fm.open().status(), 0);
    assert_eq!(fm.memory("FV_WALK", 1), [0], "fm_open clears it");
}

#[test]
fn a_mark_that_is_neither_fms_nor_the_walks_closes_fm_and_fm_drop() {
    let bytes = fixture::proofs();
    let (owned, walked) = (constant("FM_OWNED"), constant("FM_WALKED"));
    for value in [0u16, 0x5AA5, owned - 1, walked + 1] {
        let mut fm = Fm::new(&bytes);
        fm.set_word("KV_READY", value);
        assert_eq!(fm.drop_all().status(), NOT_OPEN, "mark {value:04X}");
        assert_eq!(fm.memory("FV_OPEN", 2), [0, 0]);
    }
}

#[test]
fn the_new_entries_hand_back_the_ports_the_stack_and_the_interrupt_state_on_every_exit() {
    let bytes = fixture::proofs();
    let mut fm = Fm::new(&bytes);
    let parts = parts_of(&mut fm, &view_of(&bytes, "ax-mp"));
    for ei in [false, true] {
        for (port5, port7) in [(0, 0x81), (3, 0x89)] {
            let mut fm = Fm::bare_in(&bytes, port7);
            assert_eq!(fm.open().status(), 0);
            fm.rig.ei = ei;
            fm.rig.m.out_port(5, port5);
            let check = |fm: &mut Fm, what: &str, out: Out, status: u8| {
                let what = format!("{what}, interrupts {ei}, port 5 {port5}");
                assert_eq!(out.status(), status, "{what}");
                assert_eq!((out.port5, out.port7), (port5, port7), "{what}");
                assert_eq!(out.iff, u8::from(ei), "{what}");
                assert_eq!(fm.rig.m.regs().sp, fm.rig.sp, "{what}: SP");
                assert_eq!(out.af & 0x40 != 0, status == 0, "{what}: Z");
            };
            let out = fm.drop_all();
            check(&mut fm, "drop", out, 0);
            let out = fm.put(&parts[0].0, &parts[0].1);
            check(&mut fm, "put", out, 0);
            let out = fm.put(&[250, 250], &parts[0].1);
            check(&mut fm, "refused put", out, BAD);
            let out = fm.fit_each(3, 80, 90);
            check(&mut fm, "fit each", out, 0);
            let out = fm.trim(5);
            check(&mut fm, "refused trim", out, INDEX);
            let out = fm.trim(0);
            check(&mut fm, "trim", out, 0);
            fm.mark("FM_WALKED");
            let out = fm.drop_all();
            check(&mut fm, "walked drop", out, 0);
            fm.mark("FM_WALKED");
            let out = fm.put(&parts[0].0, &parts[0].1);
            check(&mut fm, "put after a walk", out, NOT_OPEN);
            let out = fm.drop_all();
            check(&mut fm, "drop after that", out, NOT_OPEN);
        }
    }
}

/// The bytes the private stack holds at its deepest, which the header states.
const PUT_DEPTH: usize = 14;

#[test]
fn the_new_entries_reach_the_stack_depth_the_header_states() {
    let bytes = fixture::nodes_library();
    let all = statements(&decoded(&bytes));
    let mut depth = 0;
    for mark in [0xA5u8, 0x5A] {
        let mut fm = Fm::bare(&bytes);
        let top = fm.rig.label("FM_STACK_TOP") - SPARE_BASE;
        let low = usize::from(top) - 0x100;
        fm.rig.m.ram_page(SPARE_PAGE)[low..low + 0x100].fill(mark);
        assert_eq!(fm.open().status(), 0);
        for (n, k, _) in all.iter().step_by(3) {
            let Some((ids, tree)) = fm.parts(*n, *k) else {
                continue;
            };
            assert_eq!(fm.drop_all().status(), 0);
            assert_eq!(fm.put(&ids, &tree).status(), 0);
            assert_eq!(fm.put(&ids, &tree).status(), 0);
            assert_eq!(fm.select(0xFF).status(), 0);
            let nodes = fm.nodes().status();
            assert!(nodes == 0 || nodes == LIMIT || nodes == 9, "{nodes}");
            let each = fm.fit_each(2, 60, 90).status();
            assert!(each == 0 || each == LIMIT || each == 9, "{each}");
            assert_eq!(fm.trim(1).status(), 0);
            assert_eq!(fm.trim(0).status(), 0);
        }
        let page = fm.rig.m.ram_page(SPARE_PAGE);
        let unused = page[low..low + 0x100].iter().take_while(|&&b| b == mark);
        depth = depth.max(0x100 - unused.count());
    }
    println!("stack depth reached by the new entries: {depth} of 256 bytes");
    assert_eq!(depth, PUT_DEPTH);
}

#[test]
fn a_put_tree_over_255_bytes_is_read_through_the_scratch_and_nothing_past_it_is_written() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let mut fm = Fm::new(&bytes);
    let mut checked = 0;
    for label in ["t256", "t257", "deep"] {
        let n = number_of(&bytes, label);
        let (ids, tree) = fm.parts(n, 0xFF).unwrap();
        assert!(tree.len() > 255, "{label}: a tree of {} bytes", tree.len());
        assert_eq!(fm.drop_all().status(), 0);
        assert_eq!(fm.put(&ids, &tree).status(), 0, "{label}");
        assert_eq!(fm.select(0xFF).status(), 0);
        let past = fm.rig.label("FM_SCRATCH") + 256;
        fm.rig.poke(past, &[0xC3; 256]);
        let out = fm.nodes();
        assert_eq!(out.status(), 0, "{label}");
        assert_eq!(fm.table(count(out)), model.table(n, 0xFF), "{label}");
        assert_eq!(
            fm.rig.peek(past, 256),
            [0xC3; 256],
            "{label}: past the scratch"
        );
        checked += 1;
    }
    assert_eq!(checked, 3);
}
