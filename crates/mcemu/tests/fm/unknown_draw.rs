//! Statements that hold unknowns, drawn, laid out and walked by fm as the host model does.

use crate::nodes::Model;
use crate::put::*;
use crate::rig::*;
use crate::ui_support::same_frame;
use crate::unknown::*;
use mcui::canvas::{GUTTER, STATEMENT_WIDTH, TEXT_WIDTH, text_width};
use mcui::expr::Expr;
use mcui::fold::{Folds, layout};

#[test]
fn the_fixture_has_the_variables_a_wide_escape_needs() {
    let lab = lab();
    assert_eq!(lab.variable(FIRST_WIDE), 127);
    assert!(lab.consts + lab.library.variables.len() < 255);
    let model = Model::new(&lab.bytes);
    let n = number_of(&lab.bytes, "wide127");
    assert_eq!(model.hyps(n), 0);
    assert_eq!(model.expr(n, 0xFF).tokens().len(), 6);
}

#[test]
fn an_unknown_of_each_of_the_nine_widths_is_loaded_and_drawn_as_the_model_does() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut by_width = std::collections::BTreeMap::new();
    let mut frames = 0;
    for number in 0..=254u8 {
        let b = lab.build(&n("wi", vec![v("ph"), T::U(number)]));
        let what = format!("?{number}");
        load_one(&mut fm, &b, &what);
        *by_width
            .entry(text_width(&format!("?{number}")))
            .or_insert(0usize) += 1;
        for (width, x) in [(TEXT_WIDTH, 1), (30, 1)] {
            fm.clear();
            assert_eq!(fm.draw(x, 0, width, (0, 8)).status(), 0);
            let want = frame_of(&b.expr, width, x, 0, (0, 8), None);
            same_frame(&format!("{what} at {width}"), &fm.frame(), &want);
            frames += 1;
        }
    }
    let table: Vec<(usize, usize)> = by_width.into_iter().collect();
    assert_eq!(
        table,
        [
            (8, 1),
            (9, 9),
            (12, 1),
            (13, 17),
            (14, 72),
            (16, 1),
            (17, 19),
            (18, 95),
            (19, 40)
        ],
        "N by the width of its token"
    );
    assert_eq!(frames, 2 * 255);
}

#[test]
fn statements_of_one_several_and_only_unknowns_are_drawn_as_the_model_does() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut frames = 0;
    let mut unknowns = 0;
    for (what, t, held) in cases() {
        let b = lab.build(&t);
        assert_eq!(b.trailer.len(), held, "{what}: the unknowns it holds");
        unknowns += held;
        load_one(&mut fm, &b, what);
        frames += assert_frames(&mut fm, &b, what);
    }
    assert_eq!(frames, cases().len() * 25);
    assert_eq!(unknowns, 17);
}

/// The lines of the model's layout of `expr` at `width` that start or end with token `piece`.
fn line_ends(expr: &Expr, width: usize, piece: usize) -> (bool, bool) {
    let laid = layout(expr, &Folds::none(expr), width);
    let last = laid.lines.len() - 1;
    let first = laid
        .lines
        .iter()
        .enumerate()
        .any(|(l, line)| l > 0 && line.tokens.first().is_some_and(|p| p.index == piece));
    let end = laid
        .lines
        .iter()
        .enumerate()
        .any(|(l, line)| l < last && line.tokens.last().is_some_and(|p| p.index == piece));
    (first, end)
}

#[test]
fn an_unknown_first_on_a_line_and_one_last_on_a_line_are_drawn_as_the_model_does() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let t = n(
        "wi",
        vec![
            n("wa", vec![T::U(100), v("ch")]),
            n(
                "wo",
                vec![n("wn", vec![T::U(111)]), n("wi", vec![T::U(12), T::U(130)])],
            ),
        ],
    );
    let b = lab.build(&t);
    let names = token_names(&b);
    let at: Vec<usize> = (0..names.len())
        .filter(|&i| is_unknown(&names[i]))
        .collect();
    assert_eq!(at.len(), 4);
    load_one(&mut fm, &b, "the chain");
    let (mut first, mut last) = (0, 0);
    for width in 20..=TEXT_WIDTH {
        let ends: Vec<(bool, bool)> = at.iter().map(|&p| line_ends(&b.expr, width, p)).collect();
        let (f, l) = (ends.iter().any(|e| e.0), ends.iter().any(|e| e.1));
        if !(f || l) {
            continue;
        }
        first += usize::from(f);
        last += usize::from(l);
        for (row, window) in windows(expr_rows(&b.expr, width)) {
            fm.clear();
            assert_eq!(fm.draw(1, row, width, window).status(), 0);
            let want = frame_of(&b.expr, width, 1, row, window, None);
            same_frame(
                &format!("width {width}, row {row}, {window:?}"),
                &fm.frame(),
                &want,
            );
        }
    }
    assert!(
        first >= 55,
        "widths with an unknown first on a line: {first}"
    );
    assert!(last >= 30, "widths with an unknown last on a line: {last}");
    println!("unknown: widths with one first on a line {first}, last on a line {last}");
}

#[test]
fn the_cursor_and_fm_span_on_an_unknown_and_every_other_node_are_the_models() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut cursors = 0;
    let mut on_unknown = 0;
    for (what, t, _) in cases() {
        let b = lab.build(&t);
        load_one(&mut fm, &b, what);
        let names = token_names(&b);
        for node in 0..b.expr.len() {
            let (first, last, _) = spans(&b.expr)[node];
            let unknown = first == last && is_unknown(&names[first]);
            for (width, x) in [(STATEMENT_WIDTH, GUTTER), (30, 1)] {
                let laid = layout(&b.expr, &Folds::none(&b.expr), width);
                let rects = laid.cursor(&b.expr, node);
                let out = fm.span(node, width);
                assert_eq!(out.status(), 0, "{what}: span of {node}");
                let want = (rects.first().unwrap().row, rects.last().unwrap().row + 1);
                assert_eq!(
                    (usize::from((out.bc >> 8) as u8), usize::from(out.bc as u8)),
                    want,
                    "{what}: the lines of node {node} at {width}"
                );
                assert_eq!(fm.cursor(node as u8).status(), 0);
                fm.clear();
                assert_eq!(fm.draw(x, 0, width, (0, 8)).status(), 0);
                let want = frame_of(&b.expr, width, x, 0, (0, 8), Some(node));
                same_frame(
                    &format!("{what}: cursor on {node} at {width}"),
                    &fm.frame(),
                    &want,
                );
                cursors += 1;
                on_unknown += usize::from(unknown);
            }
        }
        assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
    }
    assert_eq!(on_unknown, 2 * 16, "cursors on a node that is an unknown");
    assert!(cursors > on_unknown);
}

#[test]
fn an_unknown_after_a_run_of_8_codes_is_drawn_as_the_model_does_on_runs_cut_after_8() {
    let lab = lab();
    let mut fm = Fm::short_runs(&lab.bytes);
    let mut drawn = 0;
    for depth in 1..=12 {
        let mut t = T::U(depth as u8);
        for _ in 0..depth {
            t = n("wa", vec![t, v("ps")]);
        }
        let b = lab.build(&t);
        let what = format!("{depth} parentheses before ?{depth}");
        load_one(&mut fm, &b, &what);
        for width in [TEXT_WIDTH, 60, 40] {
            fm.clear();
            assert_eq!(fm.draw(1, 0, width, (0, 8)).status(), 0, "{what}");
            let want = frame_of(&b.expr, width, 1, 0, (0, 8), None);
            same_frame(&format!("{what} at {width}"), &fm.frame(), &want);
            drawn += 1;
        }
    }
    assert_eq!(drawn, 36);
}
