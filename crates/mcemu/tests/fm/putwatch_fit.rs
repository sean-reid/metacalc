//! fm_fit_each at the edge of its line budget, what it writes, its refusals and the stack it reaches.

use crate::fixture;
use crate::nodes::Model;
use crate::put::*;
use crate::putwatch::*;
use crate::rig::*;
use crate::support::*;
use mcui::fold::{Folds, fit_one, layout};

const NOT_OPEN: u8 = 1;
const INDEX: u8 = 7;
const WIDTHS: [usize; 8] = [8, 12, 24, 36, 50, 66, 80, 92];

/// What fm_fit_each leaves of one statement alone: the lines it takes at `width` after a fit to `rows`.
fn lines(model: &Model, n: u16, k: u8, width: usize, rows: usize) -> usize {
    rows_of(&model.expr(n, k), width, rows)
}

/// A fresh store holding the conclusion of assertion `n` alone, its node table built.
fn alone(bytes: &[u8], n: u16) -> Fm {
    let mut fm = open(bytes);
    let parts = parts_of(&mut fm, &[(n, 0xFF)]);
    assert_eq!(fm.drop_all().status(), 0);
    put_all(&mut fm, &parts);
    fm
}

#[test]
fn a_conclusion_that_takes_fewer_exactly_or_more_than_the_budget_takes_its_own_path() {
    let mut taken = std::collections::BTreeMap::new();
    for bytes in [fixture::proofs(), fixture::nodes_library()] {
        let model = Model::new(&bytes);
        for n in 0..decoded(&bytes).assertions.len() as u16 {
            let mut probe = Fm::new(&bytes);
            if probe.parts(n, 0xFF).is_none() {
                continue;
            }
            for rows in [2usize, 3, 4] {
                for width in WIDTHS {
                    let natural = lines(&model, n, 0xFF, width, rows);
                    let path = match natural.cmp(&rows) {
                        std::cmp::Ordering::Less => "fewer",
                        std::cmp::Ordering::Equal => "exact",
                        std::cmp::Ordering::Greater => "more",
                    };
                    let want = if natural <= rows {
                        natural
                    } else {
                        lines(&model, n, 0xFF, width, 1)
                    };
                    let mut fm = alone(&bytes, n);
                    let out = fm.fit_each(rows, 40, width);
                    let at = format!("assertion {n}, {rows} lines, width {width}");
                    assert_eq!(out.status(), 0, "{at}");
                    assert_eq!(usize::from(out.hl), want, "{at}");
                    assert_eq!(fm.select(0xFF).status(), 0);
                    assert_eq!(count(fm.rows(width)), want, "{at}: rows");
                    *taken.entry((rows, path)).or_insert(0usize) += 1;
                }
            }
        }
    }
    println!("cases by lines and path: {taken:?}");
    let want = [
        ((2, "exact"), 901),
        ((2, "fewer"), 1129),
        ((2, "more"), 26),
        ((3, "exact"), 191),
        ((3, "fewer"), 1841),
        ((3, "more"), 24),
        ((4, "exact"), 310),
        ((4, "fewer"), 1724),
        ((4, "more"), 22),
    ];
    assert_eq!(taken, want.into_iter().collect());
}

#[test]
fn every_hypothesis_is_fitted_alone_to_one_line_and_those_that_fold_are_counted() {
    let bytes = fixture::proofs();
    let model = Model::new(&bytes);
    let (mut hyps, mut folded) = (0, 0);
    for n in 0..decoded(&bytes).assertions.len() as u16 {
        if model.hyps(n) == 0 || model.hyps(n) > 6 {
            continue;
        }
        let mut fm = open(&bytes);
        let view = view_of(&bytes, &decoded(&bytes).assertions[usize::from(n)].label);
        let parts = parts_of(&mut fm, &view);
        let mut each = open(&bytes);
        put_all(&mut each, &parts);
        let out = each.fit_each(3, 30, 90);
        assert_eq!(out.status(), 0, "assertion {n}");
        for k in 0..model.hyps(n) {
            let expr = model.expr(n, k as u8);
            let natural = layout(&expr, &Folds::none(&expr), 30).rows();
            assert_eq!(each.select(k as u8).status(), 0);
            assert_eq!(
                count(each.rows(30)),
                1,
                "assertion {n} hypothesis {k}: one line"
            );
            hyps += 1;
            if natural > 1 {
                assert!(
                    fit_one(&expr, 30, 1).count() > 0,
                    "assertion {n} hypothesis {k}"
                );
                folded += 1;
            }
        }
    }
    println!("hypotheses {hyps}, folded {folded}");
    assert_eq!((hyps, folded), (72, 61));
}

/// What fm_fit_each may write besides the session: its variables, the header slots, the token records,
/// and the plane of fold flags.
fn fit_regions(fm: &Fm) -> Vec<Region> {
    let l = |n: &str| usize::from(fm.rig.label(n));
    let mut all = session(fm);
    all.push(var(fm, "FM_RAM", l("FM_VARS_SIZE")));
    all.push(var(fm, "FM_HDR", 8 * 32));
    all.push(var(fm, "FM_TOKENS", 768 * 4));
    all.push(var(fm, "FM_FOLDS", l("FM_PLANE")));
    all
}

#[test]
fn a_fit_of_each_writes_the_session_the_variables_the_records_and_the_folds_and_no_tree_or_node_row()
 {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    for c in callers() {
        let mut fm = holding(&bytes, &parts, c);
        let trees = fm.memory("FM_TREES", 0x300);
        let ids: Vec<u8> = fm
            .memory("FM_TOKENS", 768 * 4)
            .chunks(4)
            .map(|r| r[0])
            .collect();
        let regs = Regs {
            bc: 0x0300,
            de: 0x1E5A,
            ..junk()
        };
        let w = watch(&mut fm, c, "FM_FIT_EACH", regs);
        the_callers_own(&w, &fm, c, 0, "fit each");
        assert_no_stray(&w, &fm, &fit_regions(&fm), "fit each");
        for name in ["FM_FOLDS", "FM_HDR", "FM_TOKENS"] {
            let len = match name {
                "FM_FOLDS" => 0x180,
                "FM_TOKENS" => 768 * 4,
                _ => 8 * 32,
            };
            assert!(w.wrote(&var(&fm, name, len)), "{name} was written");
        }
        for (name, len) in [
            ("FM_TREES", 0x300),
            ("FM_FIRST", 0x180),
            ("FM_LAST", 0x180),
            ("FM_DEPTH", 0x180),
            ("FM_TLEN", 0x100),
            ("FM_SYMF", 0x100),
        ] {
            assert!(!w.wrote(&var(&fm, name, len)), "{name} was written");
        }
        assert_eq!(fm.memory("FM_TREES", 0x300), trees);
        let after: Vec<u8> = fm
            .memory("FM_TOKENS", 768 * 4)
            .chunks(4)
            .map(|r| r[0])
            .collect();
        assert_eq!(after, ids, "the symbol ids");
    }
}

#[test]
fn a_fit_of_each_refused_for_a_closed_fm_a_walk_or_an_empty_store_writes_only_the_session() {
    let bytes = fixture::proofs();
    let parts = view_parts(&bytes, "ax-mp");
    let regs = || Regs {
        bc: 0x0300,
        de: 0x1E5A,
        ..junk()
    };
    for c in callers() {
        let mut closed = Fm::bare_in(&bytes, c.port7);
        let w = watch(&mut closed, c, "FM_FIT_EACH", regs());
        the_callers_own(&w, &closed, c, NOT_OPEN, "fm closed");
        let mut ok = session(&closed);
        ok.push(var(&closed, "FV_OPEN", 2));
        assert_no_stray(&w, &closed, &ok, "fm closed");
        let mut walked = holding(&bytes, &parts, c);
        walked.mark("FM_WALKED");
        let before = store(&mut walked);
        let w = watch(&mut walked, c, "FM_FIT_EACH", regs());
        the_callers_own(&w, &walked, c, NOT_OPEN, "the walk's mark");
        let mut ok = session(&walked);
        ok.push(var(&walked, "FV_OPEN", 2));
        assert_no_stray(&w, &walked, &ok, "the walk's mark");
        let after = store(&mut walked);
        assert_eq!(
            (&after.headers, &after.tokens, &after.trees, &after.rows),
            (&before.headers, &before.tokens, &before.trees, &before.rows),
            "the walk's mark: the store"
        );
        assert_eq!(walked.word("FV_OPEN"), 0, "the walk's mark closes fm");
        let mut empty = Fm::bare_in(&bytes, c.port7);
        assert_eq!(empty.open().status(), 0);
        assert_eq!(empty.drop_all().status(), 0);
        let w = watch(&mut empty, c, "FM_FIT_EACH", regs());
        the_callers_own(&w, &empty, c, INDEX, "an empty store");
        assert_no_stray(&w, &empty, &fit_regions(&empty), "an empty store");
        assert!(
            !w.wrote(&var(&empty, "FM_TREES", 0x300)),
            "an empty store: trees"
        );
    }
}

#[test]
fn the_stack_of_a_fit_of_each_is_as_deep_as_the_measurement_says() {
    let bytes = fixture::proofs();
    let model = Model::new(&bytes);
    let (mut depth, mut calls) = (0, 0);
    for mark in [0xA5u8, 0x5A] {
        let mut fm = Fm::bare(&bytes);
        assert_eq!(fm.open().status(), 0);
        let top = fm.rig.label("FM_STACK_TOP") - SPARE_BASE;
        let low = usize::from(top) - 0x100;
        let mut tried = Fm::new(&bytes);
        for n in 0..decoded(&bytes).assertions.len() as u16 {
            if model.hyps(n) == 0 || model.hyps(n) > 6 {
                continue;
            }
            let view = view_of(&bytes, &decoded(&bytes).assertions[usize::from(n)].label);
            let parts = parts_of(&mut tried, &view);
            for (rows, hyp, concl) in [(3, 76, 90), (6, 40, 60), (2, 30, 50)] {
                assert_eq!(fm.drop_all().status(), 0);
                put_all(&mut fm, &parts);
                fm.rig.m.ram_page(SPARE_PAGE)[low..low + 0x100].fill(mark);
                let out = fm.fit_each(rows, hyp, concl);
                assert_eq!(out.status(), 0, "assertion {n}, {rows} lines");
                let page = fm.rig.m.ram_page(SPARE_PAGE);
                let unused = page[low..low + 0x100].iter().take_while(|&&b| b == mark);
                depth = depth.max(0x100 - unused.count());
                calls += 1;
            }
        }
    }
    println!("fit each: {calls} calls, stack depth {depth}");
    assert_eq!((calls, depth), (288, 14));
}
