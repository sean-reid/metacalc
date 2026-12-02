//! Folds over statements that hold unknowns: fm_fold, fm_fit and fm_fit_each against the host
//! model, and the records an unknown keeps through a fold, an unfold and a second fold.

use crate::fit::widths_of;
use crate::folds::{ORIGINS, fold_sets, hidden, model_frame_of, put, widths};
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::ui_support::same_frame;
use crate::unknown::*;
use mcglyph::{Font, Pad};
use mcui::canvas::{STATEMENT_WIDTH, TEXT_WIDTH, text_width};
use mcui::expr::Expr;
use mcui::fold::{Fit, Folds, fit, fit_one, layout};

pub const HIDDEN_FLAGS: u8 = 0x94;
pub const ELLIPSIS_OVER_UNKNOWN: u8 = 0xA4;

/// What a record of a token is: drawn as the token, as a fold's ellipsis, or hidden by a fold.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St {
    Shown,
    Ellipsis,
    Hidden,
}

/// The state the model gives each token under `folds`: the outermost folded nodes hide their
/// tokens and put the ellipsis at the first, after the typecode for the whole statement.
pub fn states(expr: &Expr, folds: &Folds) -> Vec<St> {
    let mut out = vec![St::Shown; expr.tokens().len()];
    let table = spans(expr);
    for node in 0..expr.len() {
        if folds.is_folded(node) && !hidden(expr, folds, node) {
            let (first, last, _) = table[node];
            let first = first + usize::from(node == 0);
            out[first] = St::Ellipsis;
            out[first + 1..=last].fill(St::Hidden);
        }
    }
    out
}

pub fn ellipsis_width() -> u8 {
    Font::builtin().glyph("ellipsis").unwrap().width() as u8
}

fn pad_of(token: &str) -> Pad {
    let font = Font::builtin();
    match (font.token_width(token), font.token_pad(token)) {
        (Some(_), Some(pad)) => pad,
        _ => Pad {
            var: is_unknown(token),
            ..Pad::default()
        },
    }
}

/// How many records of unknowns each state held.
#[derive(Default, Clone, Copy, Debug)]
pub struct Found {
    pub shown: usize,
    pub ellipsis: usize,
    pub hidden: usize,
}

impl Found {
    pub fn add(&mut self, other: Found) {
        self.shown += other.shown;
        self.ellipsis += other.ellipsis;
        self.hidden += other.hidden;
    }
}

/// Compares the selected statement's records with `states`: an unknown is (N, the width of "?N",
/// gap, 94h) shown, (N, 0, 0, 94h) hidden and (N, the ellipsis width, gap, A4h) when it is the
/// ellipsis; the gaps follow the model's pads over what is shown. The records must be fresh.
pub fn check_records(fm: &mut Fm, b: &Built, states: &[St], what: &str) -> Found {
    let names = token_names(b);
    assert_eq!(names.len(), states.len(), "{what}: states");
    let records = fm.records();
    assert_eq!(records.len(), names.len(), "{what}: records");
    let mut trailer = b.trailer.iter();
    let mut found = Found::default();
    let mut prev: Option<Pad> = None;
    for (t, name) in names.iter().enumerate() {
        let r = records[t];
        let at = format!("{what}: token {t} {name}");
        let number = is_unknown(name).then(|| *trailer.next().unwrap());
        let id = number.unwrap_or(b.tokens[t]);
        assert_eq!(r[0], id, "{at}: id");
        let pad = match states[t] {
            St::Hidden => None,
            St::Ellipsis => Some(Pad {
                var: true,
                ..Pad::default()
            }),
            St::Shown => Some(pad_of(name)),
        };
        let gap = match (pad, prev) {
            (None, _) => 0,
            (Some(_), None) => 1,
            (Some(p), Some(q)) => 1 + 2 * u8::from(q.gap_before(p)),
        };
        prev = pad.or(prev);
        assert_eq!(r[2], gap, "{at}: gap {states:?}", states = states[t]);
        match (number.is_some(), states[t]) {
            (true, St::Shown) => {
                assert_eq!(
                    r,
                    [id, text_width(name) as u8, gap, UNKNOWN_FLAGS],
                    "{at}: shown"
                );
                found.shown += 1;
            }
            (true, St::Ellipsis) => {
                assert_eq!(
                    r,
                    [id, ellipsis_width(), gap, ELLIPSIS_OVER_UNKNOWN],
                    "{at}: ellipsis"
                );
                found.ellipsis += 1;
            }
            (true, St::Hidden) => {
                assert_eq!(r, [id, 0, 0, HIDDEN_FLAGS], "{at}: hidden");
                found.hidden += 1;
            }
            (false, St::Shown) => {
                assert!(r[1] != 0 && r[3] & 0xF0 == 0, "{at}: shown {r:?}");
            }
            (false, St::Ellipsis) => {
                assert_eq!((r[1], r[3]), (ellipsis_width(), 0x84), "{at}: ellipsis");
            }
            (false, St::Hidden) => {
                assert!(r[1] == 0 && r[3] & 0xF0 == 0, "{at}: hidden {r:?}");
            }
        }
    }
    found
}

/// The statements the folds are tried on: an unknown first and last in a folded node, inside a
/// folded node, and beside an ellipsis.
pub fn fold_cases() -> Vec<(&'static str, T)> {
    vec![
        (
            "edges",
            n(
                "wi",
                vec![
                    n("wceq", vec![T::U(2), T::U(3)]),
                    n("wceq", vec![v("ph"), T::U(4)]),
                ],
            ),
        ),
        (
            "inside",
            n(
                "wa",
                vec![
                    n("wi", vec![v("ph"), n("wn", vec![T::U(5)])]),
                    n("wo", vec![T::U(6), n("wi", vec![T::U(7), v("ps")])]),
                ],
            ),
        ),
        (
            "beside",
            n(
                "wi",
                vec![
                    n("wn", vec![n("wn", vec![T::U(8)])]),
                    n("wal", vec![T::U(9), n("wceq", vec![T::U(10), T::U(254)])]),
                ],
            ),
        ),
        (
            "firsts",
            n(
                "wa",
                vec![
                    n("wceq", vec![T::U(11), T::U(12)]),
                    n("wceq", vec![T::U(13), v("ph")]),
                ],
            ),
        ),
        (
            "ids",
            n(
                "wceq",
                vec![
                    n("wi", vec![T::U(0), T::U(1)]),
                    n("wa", vec![T::U(3), n("wn", vec![T::U(20)])]),
                ],
            ),
        ),
    ]
}

#[test]
fn an_unknown_keeps_its_record_through_a_fold_an_unfold_and_a_second_fold() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut total = Found::default();
    let (mut sets_run, mut frames, mut nested) = (0, 0, 0);
    for (what, t) in fold_cases() {
        let b = lab.build(&t);
        load_one(&mut fm, &b, what);
        let expr = &b.expr;
        let mut sets = fold_sets(expr, 0xC0DE + b.tokens.len() as u64, true);
        sets.push(("none again".into(), Folds::none(expr)));
        let again = sets
            .iter()
            .find(|(n, _)| n == "every foldable node")
            .unwrap();
        sets.push(("every foldable node again".into(), again.1.clone()));
        let mut now = Folds::none(expr);
        for (name, folds) in &sets {
            put(&mut fm, expr, &now, folds);
            now = folds.clone();
            let what = format!("{what}, folds {name}");
            nested += (0..expr.len())
                .filter(|&n| folds.is_folded(n) && hidden(expr, folds, n))
                .count();
            for width in widths() {
                let rows = fm.rows(width);
                assert_eq!(rows.status(), 0, "{what}: rows");
                assert_eq!(
                    count(rows),
                    layout(expr, folds, width).rows(),
                    "{what}: rows at {width}"
                );
            }
            check_records(&mut fm, &b, &states(expr, folds), &what);
            for (x, width) in ORIGINS.into_iter().take(4) {
                let laid = layout(expr, folds, width);
                for (row, window) in crate::folds::cases(laid.rows()).into_iter().take(2) {
                    fm.clear();
                    assert_eq!(fm.draw(x, row, width, window).status(), 0, "{what}: draw");
                    let want = model_frame_of(expr, folds, width, (x, row, window), None);
                    let at = format!("{what}, width {width}, x {x}, row {row}, {window:?}");
                    same_frame(&at, &fm.frame(), &want);
                    frames += 1;
                }
            }
            total.add(check_records(&mut fm, &b, &states(expr, folds), &what));
            sets_run += 1;
        }
    }
    println!(
        "unknown fold: {sets_run} fold sets, {frames} frames, {} nested folds, records of unknowns: {} shown, {} ellipsis, {} hidden",
        nested, total.shown, total.ellipsis, total.hidden
    );
    assert!(sets_run >= 60 && frames >= 480 && nested >= 30);
    assert!(total.shown >= 75 && total.ellipsis >= 9 && total.hidden >= 120);
}

#[test]
fn fm_fold_of_an_unknowns_node_answers_as_it_does_for_a_variable() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let t = n(
        "wi",
        vec![n("wceq", vec![T::U(2), v("ph")]), n("wn", vec![T::U(5)])],
    );
    let b = lab.build(&t);
    load_one(&mut fm, &b, "leaf");
    let names = token_names(&b);
    let table = spans(&b.expr);
    let leaves: Vec<usize> = (0..b.expr.len())
        .filter(|&n| table[n].0 == table[n].1)
        .collect();
    let unknowns = leaves
        .iter()
        .filter(|&&n| is_unknown(&names[table[n].0]))
        .count();
    assert_eq!((leaves.len(), unknowns), (3, 2), "the leaves");
    for &node in &leaves {
        for mode in [0u8, 1, 2] {
            let regs = Regs {
                a: 0x55,
                bc: 0x7777,
                de: (u16::from(mode) << 8) | node as u16,
                ..Regs::default()
            };
            let out = fm.rig.call("FM_FOLD", regs);
            assert_eq!(out.status(), 0, "node {node} mode {mode}");
            assert_eq!(out.bc >> 8, 0, "node {node} mode {mode}: nothing changed");
            let bits = fm.folded(node);
            assert_eq!((bits.status(), count(bits)), (0, 0), "bits of node {node}");
        }
    }
    let root = fm.fold(0, 1);
    assert_eq!(
        (root.status(), count(root)),
        (0, 1),
        "a node that is not a leaf folds"
    );
    assert_eq!(fm.fold(0, 0).status(), 0);
    let flags = fm.flags();
    assert!(flags.iter().all(|&f| !f), "no fold was set");
    assert_eq!(fm.rows(TEXT_WIDTH).status(), 0);
    let found = check_records(
        &mut fm,
        &b,
        &states(&b.expr, &Folds::none(&b.expr)),
        "leaves",
    );
    assert_eq!(found.shown, 2);
}

/// The statements of a store, conclusion first, as the model has them.
pub struct Store {
    pub parts: Vec<Built>,
}

impl Store {
    pub fn put_all(&self, fm: &mut Fm) {
        assert_eq!(fm.drop_all().status(), 0);
        for (i, b) in self.parts.iter().enumerate() {
            assert_eq!(fm.put_built(b).status(), 0, "put {i}");
            let k = if i == 0 { 0xFF } else { (i - 1) as u8 };
            assert_eq!(fm.select(k).status(), 0, "select {i}");
            assert_eq!(fm.nodes().status(), 0, "nodes {i}");
        }
    }

    fn width(&self, s: usize, hyp: usize, concl: usize) -> usize {
        if s == 0 { concl } else { hyp }
    }
}

/// The folds the model gives each statement of the store, in the store's order: fm_fit walks the
/// statements as the store holds them, the conclusion being the first put.
fn model_folds(store: &Store, rows: usize, hyp: usize, concl: usize, each: bool) -> Vec<Folds> {
    let widths: Vec<usize> = (0..store.parts.len())
        .map(|s| store.width(s, hyp, concl))
        .collect();
    if each {
        return (0..store.parts.len())
            .map(|s| {
                let expr = &store.parts[s].expr;
                if s > 0 {
                    return fit_one(expr, widths[s], 1);
                }
                let kept = fit_one(expr, widths[0], rows);
                if layout(expr, &kept, widths[0]).rows() <= rows {
                    kept
                } else {
                    fit_one(expr, widths[0], 1)
                }
            })
            .collect();
    }
    let items: Vec<Fit> = (0..store.parts.len())
        .map(|s| Fit {
            expr: &store.parts[s].expr,
            width: widths[s],
        })
        .collect();
    let mut folds = fit(&items, rows);
    if items.len() > rows {
        folds[0] = fit_one(items[0].expr, items[0].width, rows);
    }
    folds
}

/// What a fit of a store did to the unknowns.
#[derive(Default, Debug)]
pub struct Fits {
    pub runs: usize,
    pub folded: usize,
    pub records: Found,
    pub frames: usize,
}

/// Fits the store in fm, together or each alone, and compares the folds, the lines, the records
/// and a frame of every statement with the model's.
pub fn compare_fit(
    fm: &mut Fm,
    store: &Store,
    (rows, width): (usize, usize),
    each: bool,
    tally: &mut Fits,
) {
    let hyps = store.parts.len() - 1;
    let (hyp, concl) = widths_of(hyps, width);
    let what = format!(
        "{} of {} statements, {rows} rows, width {width}",
        if each { "fit each" } else { "fit" },
        store.parts.len()
    );
    store.put_all(fm);
    let out = if each {
        fm.fit_each(rows, hyp, concl)
    } else {
        fm.fit(rows, hyp, concl)
    };
    assert_eq!(out.status(), 0, "{what}: status");
    let want = model_folds(store, rows, hyp, concl, each);
    let mut total = 0;
    for (s, b) in store.parts.iter().enumerate() {
        let k = if s == 0 { 0xFF } else { (s - 1) as u8 };
        let w = store.width(s, hyp, concl);
        let at = format!("{what}, statement {s}");
        assert_eq!(fm.select(k).status(), 0, "{at}: select");
        let flags = fm.flags();
        let model: Vec<bool> = (0..b.expr.len()).map(|n| want[s].is_folded(n)).collect();
        assert_eq!(flags, model, "{at}: folds");
        let rows_of = fm.rows(w);
        assert_eq!(rows_of.status(), 0);
        assert_eq!(
            count(rows_of),
            layout(&b.expr, &want[s], w).rows(),
            "{at}: lines"
        );
        total += count(rows_of);
        tally
            .records
            .add(check_records(fm, b, &states(&b.expr, &want[s]), &at));
        tally.folded += usize::from(model.iter().any(|&f| f));
        fm.clear();
        assert_eq!(fm.draw(1, 0, w, (0, 8)).status(), 0, "{at}: draw");
        let frame = model_frame_of(&b.expr, &want[s], w, (1, 0, (0, 8)), None);
        same_frame(&at, &fm.frame(), &frame);
        tally.frames += 1;
    }
    assert_eq!(usize::from(out.hl), total, "{what}: the lines together");
    tally.runs += 1;
}

pub fn stores(lab: &Lab) -> Vec<(&'static str, Store)> {
    let cases = fold_cases();
    let built: Vec<Built> = cases.iter().map(|(_, t)| lab.build(t)).collect();
    let plain = lab.build(&n("wi", vec![n("wa", vec![v("ph"), v("ps")]), v("ch")]));
    assert!(plain.trailer.is_empty());
    let clone = |i: usize| lab.build(&cases[i].1);
    vec![
        (
            "unknown conclusion, one unknown hypothesis",
            Store {
                parts: vec![clone(0), clone(1)],
            },
        ),
        (
            "ordinary conclusion after unknown hypotheses",
            Store {
                parts: vec![
                    lab.build(&n("wi", vec![v("ph"), v("ps")])),
                    clone(2),
                    clone(3),
                ],
            },
        ),
        (
            "an ordinary statement between unknown ones",
            Store {
                parts: vec![clone(1), plain, clone(0), clone(3)],
            },
        ),
        ("all four", Store { parts: built }),
    ]
}

#[test]
fn fm_fit_and_fm_fit_each_fold_statements_that_hold_unknowns_as_the_model_does() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut tally = Fits::default();
    for (_, store) in stores(lab) {
        for width in [STATEMENT_WIDTH, TEXT_WIDTH, 60, 40, 30] {
            for rows in [1, 2, 3, 4, 6] {
                for each in [false, true] {
                    let mut one = Fits::default();
                    compare_fit(&mut fm, &store, (rows, width), each, &mut one);
                    tally.runs += one.runs;
                    tally.folded += one.folded;
                    tally.frames += one.frames;
                    tally.records.add(one.records);
                }
            }
        }
    }
    println!(
        "unknown fit: {} runs, {} folded statements, {} frames, records of unknowns: {} shown, {} ellipsis, {} hidden",
        tally.runs,
        tally.folded,
        tally.frames,
        tally.records.shown,
        tally.records.ellipsis,
        tally.records.hidden
    );
    assert_eq!(tally.runs, 4 * 5 * 5 * 2);
    assert!(
        tally.folded >= 420,
        "statements that folded: {}",
        tally.folded
    );
    assert!(tally.records.shown >= 590);
    assert!(tally.records.ellipsis >= 160);
    assert!(tally.records.hidden >= 1000);
}
