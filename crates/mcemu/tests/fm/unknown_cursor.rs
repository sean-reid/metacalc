//! The cursor, fm_span, fm_pass and the draw with the cursor on an unknown, on its parent and on a
//! folded node that hides one, against the host model.

use crate::folds::{cases as windows_of, fold_sets, hidden, model_frame_of, put};
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::ui_support::same_frame;
use crate::unknown::*;
use crate::unknown_fold::*;
use mcui::canvas::STATEMENT_WIDTH;
use mcui::expr::Expr;
use mcui::fold::{Folds, layout};

/// Where the cursor stood against the unknowns.
#[derive(Default, Debug)]
pub struct Stood {
    pub cursors: usize,
    pub on_shown: usize,
    pub on_hidden: usize,
    pub on_parent: usize,
    pub on_hiding: usize,
    pub on_ellipsis_of: usize,
    pub found: Found,
}

fn pass(fm: &mut Fm, x: usize, row: i16, width: usize, window: (u8, u8)) -> Out {
    let regs = Regs {
        hl: row as u16,
        de: ((width as u16) << 8) | x as u16,
        bc: (u16::from(window.0) << 8) | u16::from(window.1),
        ..Regs::default()
    };
    fm.rig.call("FM_PASS", regs)
}

fn holds_unknown(expr: &Expr, names: &[String], node: usize) -> bool {
    let (first, last, _) = spans(expr)[node];
    (first..=last).any(|t| is_unknown(&names[t]))
}

/// Sweeps the nodes of `b` under some fold sets at three widths: the span, the draw with the
/// cursor and the pass, each against the model, and the records after each.
pub fn sweep(fm: &mut Fm, lead: Option<&Built>, b: &Built, seed: u64, tally: &mut Stood) {
    assert_eq!(fm.drop_all().status(), 0);
    if let Some(l) = lead {
        assert_eq!(fm.put_built(l).status(), 0, "lead");
    }
    assert_eq!(fm.put_built(b).status(), 0, "put");
    let k = if lead.is_some() { 0 } else { 0xFF };
    assert_eq!(fm.select(k).status(), 0, "select");
    assert_eq!(fm.nodes().status(), 0, "nodes");
    let expr = &b.expr;
    let names = token_names(b);
    let table = spans(expr);
    let sets = fold_sets(expr, seed, false);
    let mut now = Folds::none(expr);
    for (set, folds) in sets.iter().take(5) {
        put(fm, expr, &now, folds);
        now = folds.clone();
        let st = states(expr, folds);
        for width in [STATEMENT_WIDTH, 60, 30] {
            let laid = layout(expr, folds, width);
            let counted = fm.rows(width);
            assert_eq!(count(counted), laid.rows(), "{set}: rows");
            for node in 0..expr.len() {
                let what = format!("folds {set}, width {width}, node {node}");
                let rects = laid.cursor(expr, node);
                let out = fm.span(node, width);
                assert_eq!(out.status(), 0, "{what}: span");
                let want = (rects.first().unwrap().row, rects.last().unwrap().row + 1);
                assert_eq!(
                    (usize::from((out.bc >> 8) as u8), usize::from(out.bc as u8)),
                    want,
                    "{what}: fm_span"
                );
                for (row, window) in windows_of(laid.rows()).into_iter().take(2) {
                    let place = (1, row, window);
                    let frame = model_frame_of(expr, folds, width, place, Some(node));
                    assert_eq!(fm.cursor(node as u8).status(), 0, "{what}: cursor");
                    fm.clear();
                    assert_eq!(fm.draw(1, row, width, window).status(), 0, "{what}: draw");
                    same_frame(&format!("{what}, row {row}: draw"), &fm.frame(), &frame);
                    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
                    fm.clear();
                    assert_eq!(fm.draw(1, row, width, window).status(), 0);
                    assert_eq!(fm.cursor(node as u8).status(), 0);
                    assert_eq!(pass(fm, 1, row, width, window).status(), 0, "{what}: pass");
                    same_frame(&format!("{what}, row {row}: pass"), &fm.frame(), &frame);
                    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
                }
                tally.found.add(check_records(fm, b, &st, &what));
                tally.cursors += 1;
                let (first, last, _) = table[node];
                let leaf_unknown = first == last && is_unknown(&names[first]);
                tally.on_shown += usize::from(leaf_unknown && st[first] == St::Shown);
                tally.on_hidden += usize::from(leaf_unknown && hidden(expr, folds, node));
                tally.on_parent += usize::from(
                    !leaf_unknown
                        && expr.children(node).iter().any(|&c| {
                            let (f, l, _) = table[c];
                            f == l && is_unknown(&names[f])
                        }),
                );
                let hides = folds.is_folded(node)
                    && !hidden(expr, folds, node)
                    && holds_unknown(expr, &names, node);
                tally.on_hiding += usize::from(hides);
                tally.on_ellipsis_of += usize::from(hides && is_unknown(&names[first]));
            }
        }
    }
}

#[test]
fn the_cursor_on_an_unknown_its_parent_and_a_fold_that_hides_it_is_the_models() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut tally = Stood::default();
    for (i, (_, t)) in crate::unknown_clip::clip_cases().into_iter().enumerate() {
        sweep(&mut fm, None, &lab.build(&t), 0xAB + i as u64, &mut tally);
    }
    println!("unknown cursor: {tally:?}");
    assert!(tally.cursors >= 650, "cursors: {}", tally.cursors);
    assert!(
        tally.on_shown >= 70,
        "on a shown unknown: {}",
        tally.on_shown
    );
    assert!(
        tally.on_hidden >= 210,
        "on a hidden unknown: {}",
        tally.on_hidden
    );
    assert!(tally.on_parent >= 200, "on a parent: {}", tally.on_parent);
    assert!(
        tally.on_hiding >= 85,
        "on a fold that hides one: {}",
        tally.on_hiding
    );
    assert!(tally.on_ellipsis_of >= 12, "on a fold led by an unknown");
    assert!(tally.found.shown >= 590 && tally.found.hidden >= 1600 && tally.found.ellipsis >= 100);
}

#[test]
fn an_ordinary_statement_put_after_an_unknown_one_takes_the_cursor_and_folds_as_the_model_has_it() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let lead = lab.build(&crate::unknown_clip::clip_cases()[0].1);
    let ordinary = lab.build(&n(
        "wi",
        vec![
            n("wa", vec![v("ph"), n("wo", vec![v("ps"), v("ch")])]),
            n("wi", vec![n("wn", vec![v("ph")]), v("ps")]),
        ],
    ));
    let mut tally = Stood::default();
    sweep(&mut fm, Some(&lead), &ordinary, 5, &mut tally);
    println!("ordinary after unknown, cursor: {tally:?}");
    assert_eq!(tally.cursors, 150, "cursors: {}", tally.cursors);
    assert_eq!(tally.on_shown + tally.on_parent + tally.on_hiding, 0);
    assert_eq!(
        tally.found.shown + tally.found.hidden + tally.found.ellipsis,
        0
    );
}
