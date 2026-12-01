use crate::fixture;
use crate::folds::{ORIGINS, cases, fold_sets, hidden, model_frame_of, picks, put};
use crate::nodes::Model;
use crate::rig::*;
use crate::session::longest;
use crate::support::*;
use crate::ui_support::same_frame;
use mcui::expr::Expr;
use mcui::fold::{Layout, Rect, layout};

type Place = (usize, i16, (u8, u8));

fn regs((x, row, window): Place, width: usize) -> Regs {
    Regs {
        hl: row as u16,
        de: ((width as u16) << 8) | x as u16,
        bc: (u16::from(window.0) << 8) | u16::from(window.1),
        ..Regs::default()
    }
}

fn pass(fm: &mut Fm, place: Place, width: usize) -> Out {
    fm.rig.call("FM_PASS", regs(place, width))
}

fn var(fm: &mut Fm, name: &str) -> u8 {
    fm.memory(name, 1)[0]
}

fn dirty(fm: &mut Fm) -> u8 {
    fm.rig.peek(fm.rig.label("UI_DIRTY"), 1)[0]
}

fn clean(fm: &mut Fm) {
    let at = fm.rig.label("UI_DIRTY");
    fm.rig.poke(at, &[0]);
}

#[derive(Default, Debug, PartialEq)]
struct Tally {
    cases: usize,
    above: usize,
    below: usize,
    inside: usize,
    extra: usize,
    to_the_end: usize,
    hidden: usize,
    cut_top: usize,
    cut_bottom: usize,
    several: usize,
    undrawn: usize,
}

/// How many lines the pass walks, from the lines the model gives the node and the window.
fn expected_walk(
    lines: usize,
    row: i16,
    window: (u8, u8),
    rows: &[usize],
) -> (usize, &'static str) {
    let (lo, hi) = (i16::from(window.0), i16::from(window.1));
    let last = *rows.iter().max().unwrap();
    let first_shown = (lo - row).max(0) as usize;
    if i16::try_from(last).unwrap() + row < lo {
        return ((first_shown + 1).min(lines), "above");
    }
    if i16::try_from(last).unwrap() + row >= hi {
        return ((hi - row) as usize + 1, "below");
    }
    if last + 1 == lines {
        (lines, "to the end")
    } else {
        (last + 1, "inside")
    }
}

/// Every fourth statement of the nodes library (the second of each four), its first four fold sets,
/// all six origins with their widths, the first five row and window cases at the first origin and the
/// first two at each other, and up to 24 nodes of each: the frame of fm_pass over a draw with no
/// cursor is the frame of fm_draw with it and the host's.
#[test]
fn the_pass_after_a_draw_with_no_cursor_gives_the_frame_of_a_draw_with_the_cursor() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let mut fm = Fm::new(&bytes);
    let mut tally = Tally::default();
    for (i, (n, k, _)) in statements(&decoded(&bytes)).iter().enumerate() {
        if i % 4 != 1 {
            continue;
        }
        let expr = model.expr(*n, *k);
        let table = fm.built(*n, *k);
        assert_eq!(table, model.table(*n, *k));
        let sets = fold_sets(&expr, u64::from(*n) * 31 + u64::from(*k), expr.len() <= 12);
        let mut now = mcui::fold::Folds::none(&expr);
        for (name, folds) in sets.iter().take(4) {
            put(&mut fm, &expr, &now, folds);
            now = folds.clone();
            for (o, (x, width)) in ORIGINS.into_iter().enumerate() {
                let laid = layout(&expr, folds, width);
                let all = cases(laid.rows());
                for (row, window) in all.into_iter().take(if o == 0 { 5 } else { 2 }) {
                    let place = (x, row, window);
                    let label = format!(
                        "{k} of {n}, folds {name}, width {width}, x {x}, row {row}, window {window:?}"
                    );
                    let none = model_frame_of(&expr, folds, width, place, None);
                    for node in picks(&expr, folds, 24) {
                        let want = model_frame_of(&expr, folds, width, place, Some(node));
                        assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
                        fm.clear();
                        assert_eq!(fm.draw(x, row, width, window).status(), 0, "{label}");
                        same_frame(&label, &fm.frame(), &none);
                        assert_eq!(fm.cursor(node as u8).status(), 0);
                        clean(&mut fm);
                        let out = pass(&mut fm, place, width);
                        let label = format!("{label}, cursor on {node}");
                        assert_eq!(out.status(), 0, "{label}: status");
                        let got = fm.frame();
                        same_frame(&format!("{label}, host"), &got, &want);
                        let rects = laid.cursor(&expr, node);
                        let rows: Vec<usize> = rects.iter().map(|r| r.row).collect();
                        let mut mask = 0u8;
                        for r in &rects {
                            let at = row + r.row as i16;
                            if (i16::from(window.0)..i16::from(window.1)).contains(&at)
                                && at < 8
                                && x + r.x < 96
                            {
                                mask |= 1 << at;
                            }
                        }
                        assert_eq!(dirty(&mut fm), mask, "{label}: ui_dirty");
                        let line = usize::from(var(&mut fm, "FV_LINE"));
                        let (want_line, kind) = expected_walk(laid.lines.len(), row, window, &rows);
                        let extra = line == want_line + 1;
                        let ok = line == want_line || (extra && kind == "inside");
                        assert!(
                            ok,
                            "{label}: walked {line} lines, the model's node ends on line {}: {kind}, {want_line}",
                            rows.iter().max().unwrap()
                        );
                        match kind {
                            "above" => tally.above += 1,
                            "below" => tally.below += 1,
                            "to the end" => tally.to_the_end += 1,
                            _ => tally.inside += 1,
                        }
                        tally.extra += usize::from(extra);
                        tally.hidden += usize::from(hidden(&expr, folds, node));
                        tally.several += usize::from(rects.len() > 1);
                        tally.undrawn += usize::from(mask == 0);
                        let top = row + *rows.iter().min().unwrap() as i16;
                        let bottom = row + *rows.iter().max().unwrap() as i16;
                        tally.cut_top +=
                            usize::from(top < i16::from(window.0) && bottom >= i16::from(window.0));
                        tally.cut_bottom +=
                            usize::from(top < i16::from(window.1) && bottom >= i16::from(window.1));

                        clean(&mut fm);
                        assert_eq!(pass(&mut fm, place, width).status(), 0);
                        same_frame(&format!("{label}, twice"), &fm.frame(), &none);
                        assert_eq!(dirty(&mut fm), mask, "{label}: ui_dirty of the second pass");
                        assert_eq!(pass(&mut fm, place, width).status(), 0);
                        fm.clear();
                        assert_eq!(fm.draw(x, row, width, window).status(), 0, "{label}");
                        same_frame(&format!("{label}, fm_draw"), &got, &fm.frame());
                        tally.cases += 1;
                    }
                }
            }
        }
    }
    println!(
        "pass cases {}: above {} below {} inside {} (extra line {}) to the end {} hidden {} several lines {} cut top {} cut bottom {} nothing inverted {}",
        tally.cases,
        tally.above,
        tally.below,
        tally.inside,
        tally.extra,
        tally.to_the_end,
        tally.hidden,
        tally.several,
        tally.cut_top,
        tally.cut_bottom,
        tally.undrawn
    );
    let seen = [
        tally.above,
        tally.below,
        tally.inside,
        tally.extra,
        tally.to_the_end,
        tally.hidden,
        tally.several,
        tally.cut_top,
        tally.cut_bottom,
        tally.undrawn,
    ];
    assert!(seen.iter().all(|&n| n > 0), "a category is empty: {seen:?}");
    let want = Tally {
        cases: 7830,
        above: 981,
        below: 639,
        inside: 843,
        extra: 39,
        to_the_end: 5367,
        hidden: 4095,
        several: 1111,
        cut_top: 56,
        cut_bottom: 222,
        undrawn: 1398,
    };
    assert_eq!(tally, want);
}

#[test]
fn with_no_cursor_the_pass_inverts_nothing_and_walks_no_line() {
    let bytes = fixture::nodes_library();
    let (n, k, _) = longest(&bytes);
    let mut fm = Fm::new(&bytes);
    fm.built(n, k);
    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
    let at = fm.rig.label("UI_FRAME");
    fm.rig.poke(at, &[0xA5; FRAME_LEN]);
    let (line_at, cc_at) = (fm.rig.label("FV_LINE"), fm.rig.label("FV_CC"));
    let spare = fm.rig.m.ram_page(SPARE_PAGE);
    spare[usize::from(line_at - SPARE_BASE)] = 0x77;
    spare[usize::from(cc_at - SPARE_BASE)] = 1;
    let dirty_at = fm.rig.label("UI_DIRTY");
    fm.rig.poke(dirty_at, &[0x5A]);
    let out = pass(&mut fm, (1, 1, (1, 7)), 94);
    assert_eq!(out.status(), 0);
    assert_eq!(fm.frame(), vec![0xA5; FRAME_LEN], "the frame");
    assert_eq!(dirty(&mut fm), 0x5A, "ui_dirty");
    assert_eq!(var(&mut fm, "FV_LINE"), 0, "no line walked");
    assert_eq!(var(&mut fm, "FV_CC"), 0, "the flag is clear");
}

/// fm_cursor refuses a node past the table with status 7 and selecting another statement clears the
/// cursor, so a node the table has none for cannot be built by public calls: the header's clause
/// holds because the cursor it would be read from is FFh.
#[test]
fn a_node_the_table_has_none_for_cannot_be_set_and_a_new_statement_clears_the_cursor() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let (n, k, _) = longest(&bytes);
    let mut fm = Fm::new(&bytes);
    let table = fm.built(n, k);
    assert_eq!(fm.cursor(table.len() as u8).status(), 7, "past the table");
    assert_eq!(fm.cursor(0xFE).status(), 7, "far past the table");
    let (short_n, short_k) = statements(&decoded(&bytes))
        .into_iter()
        .map(|(n, k, _)| (n, k))
        .min_by_key(|&(n, k)| model.expr(n, k).len())
        .unwrap();
    let node = table.len() - 1;
    assert!(
        model.expr(short_n, short_k).len() <= node,
        "the node is past the shorter statement's"
    );
    assert_eq!(fm.cursor(node as u8).status(), 0);
    assert_eq!(
        fm.built(short_n, short_k).len(),
        model.expr(short_n, short_k).len()
    );
    assert_eq!(
        var(&mut fm, "FV_CURN"),
        NO_CURSOR,
        "the selection clears the cursor"
    );
    let width = 94;
    fm.clear();
    assert_eq!(fm.draw(1, 0, width, (0, 8)).status(), 0);
    let drawn = fm.frame();
    let expr = model.expr(short_n, short_k);
    let none = mcui::fold::Folds::none(&expr);
    same_frame(
        "drawn",
        &drawn,
        &model_frame_of(&expr, &none, width, (1, 0, (0, 8)), None),
    );
    clean(&mut fm);
    assert_eq!(pass(&mut fm, (1, 0, (0, 8)), width).status(), 0);
    assert_eq!(fm.frame(), drawn, "nothing is inverted");
    assert_eq!(dirty(&mut fm), 0, "nothing is marked");
}

#[test]
fn a_session_of_passes_reaches_the_stack_depth_the_header_states() {
    let bytes = fixture::nodes_library();
    let all = statements(&decoded(&bytes));
    let depth = [0xA5u8, 0x5A]
        .into_iter()
        .map(|mark| {
            let mut fm = Fm::bare(&bytes);
            let top = fm.rig.label("FM_STACK_TOP") - SPARE_BASE;
            let size = usize::from(top - (fm.rig.label("FM_STACK") - SPARE_BASE));
            let low = usize::from(top) - size;
            fm.rig.m.ram_page(SPARE_PAGE)[low..low + size].fill(mark);
            assert_eq!(fm.open().status(), 0);
            let mut hidden_ones = 0;
            for (n, k, _) in &all {
                let table = fm.built(*n, *k);
                assert_eq!(fm.fold(0, 1).status(), 0);
                for node in (0..table.len()).step_by(3).chain([0]) {
                    assert_eq!(fm.cursor(node as u8).status(), 0);
                    assert_eq!(pass(&mut fm, (1, -2, (0, 8)), 94).status(), 0);
                    assert_eq!(pass(&mut fm, (0, 0, (0, 8)), 20).status(), 0);
                    hidden_ones += 1;
                }
                assert_eq!(fm.fold(0, 0).status(), 0);
            }
            assert!(hidden_ones > 100);
            let page = fm.rig.m.ram_page(SPARE_PAGE);
            let unused = page[low..low + size].iter().take_while(|&&b| b == mark);
            size - unused.count()
        })
        .max()
        .unwrap();
    println!("pass stack depth reached: {depth} of 256 bytes");
    assert_eq!(depth, PASS_STACK_DEPTH);
}

const PASS_STACK_DEPTH: usize = 12;

/// One statement of the fixture drawn with the pass at width 94 from row 0 over the window, with
/// the cursor on `node`: the lines the pass walked.
fn walk_of(fm: &mut Fm, node: usize, window: (u8, u8), width: usize) -> usize {
    assert_eq!(fm.cursor(node as u8).status(), 0);
    assert_eq!(pass(fm, (1, 0, window), width).status(), 0);
    usize::from(var(fm, "FV_LINE"))
}

#[test]
fn each_of_the_three_stops_ends_the_walk_on_the_line_the_header_names() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let mut fm = Fm::new(&bytes);
    let (mut carry, mut cleared, mut extra, mut tokens, mut tops) = (0, 0, 0, 0, 0);
    for (n, k, _) in statements(&decoded(&bytes)) {
        let expr = model.expr(n, k);
        fm.built(n, k);
        let none = mcui::fold::Folds::none(&expr);
        for width in [94, 60, 30] {
            let laid = layout(&expr, &none, width);
            let lines = laid.lines.len();
            for node in 1..expr.len().min(40) {
                let rows: Vec<usize> = laid.cursor(&expr, node).iter().map(|r| r.row).collect();
                let (first, last) = (*rows.iter().min().unwrap(), *rows.iter().max().unwrap());
                assert!(first <= last);
                fm.clear();
                let all = walk_of(&mut fm, node, (0, 255), width);
                if last + 1 == lines {
                    assert_eq!(all, lines, "{k} of {n}, node {node}: the last token");
                    tokens += 1;
                } else if all == last + 2 {
                    extra += 1;
                } else {
                    assert_eq!(
                        all,
                        last + 1,
                        "{k} of {n}, node {node}: cleared on its line"
                    );
                    cleared += 1;
                }
                if last >= 1 && lines > 1 {
                    let cut = walk_of(&mut fm, node, (0, last as u8), width);
                    assert_eq!(cut, last + 1, "{k} of {n}, node {node}: the window's end");
                    carry += 1;
                }
                let above = walk_of(&mut fm, node, (last as u8 + 1, last as u8 + 2), width);
                assert_eq!(
                    above,
                    lines.min(last + 2),
                    "{k} of {n}, node {node}: a window below it"
                );
                tops += usize::from(first >= 1);
            }
        }
    }
    println!(
        "stops: window {carry}, cleared {cleared}, filled the line {extra}, tokens {tokens}, nodes starting below the first line {tops}"
    );
    assert_eq!(
        (carry, cleared, extra, tokens, tops),
        (1431, 714, 27, 1095, 1248)
    );
}

/// One pass over `window` at x 1, row 0, with the cursor on `node`: the frame, FV_LINE and FV_CC
/// after it. The frame is checked against fm_draw's with the same cursor and against the host's.
fn passed(
    fm: &mut Fm,
    expr: &Expr,
    width: usize,
    node: usize,
    window: (u8, u8),
) -> (Vec<u8>, usize, u8) {
    let place = (1, 0, window);
    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
    fm.clear();
    assert_eq!(fm.draw(1, 0, width, window).status(), 0);
    assert_eq!(fm.cursor(node as u8).status(), 0);
    assert_eq!(pass(fm, place, width).status(), 0);
    let (line, cc) = (usize::from(var(fm, "FV_LINE")), var(fm, "FV_CC"));
    let got = fm.frame();
    let label = format!("node {node}, width {width}, window {window:?}");
    let none = mcui::fold::Folds::none(expr);
    same_frame(
        &format!("{label}, host"),
        &got,
        &model_frame_of(expr, &none, width, place, Some(node)),
    );
    fm.clear();
    assert_eq!(fm.draw(1, 0, width, window).status(), 0);
    same_frame(&format!("{label}, fm_draw"), &got, &fm.frame());
    (got, line, cc)
}

type Shape = fn(&Layout, &[Rect], usize) -> bool;

/// The first statement, width and node of the fixture whose layout satisfies `shape`: rects are
/// the node's runs, the last argument its number.
fn find(bytes: &[u8], model: &Model, shape: Shape) -> (u16, u8, usize, usize) {
    for (n, k, _) in statements(&decoded(bytes)) {
        let expr = model.expr(n, k);
        let none = mcui::fold::Folds::none(&expr);
        for width in [94, 60, 30] {
            let laid = layout(&expr, &none, width);
            for node in 0..expr.len().min(40) {
                if shape(&laid, &laid.cursor(&expr, node), node) {
                    return (n, k, width, node);
                }
            }
        }
    }
    panic!("no node of the fixture has the shape");
}

fn ends_inside_its_line(laid: &Layout, rects: &[Rect], _: usize) -> bool {
    let r = rects.last().unwrap();
    r.row + 1 < laid.lines.len()
        && r.row <= 6
        && laid.lines[r.row]
            .tokens
            .iter()
            .any(|p| p.x >= r.x + r.width)
}

fn holds_its_last_line_whole(laid: &Layout, rects: &[Rect], _: usize) -> bool {
    let r = rects.last().unwrap();
    let line = &laid.lines[r.row];
    r.row + 1 < laid.lines.len()
        && r.row <= 6
        && r.x == line.tokens[0].x
        && line.tokens.iter().all(|p| p.x < r.x + r.width)
}

fn runs_to_the_last_token(laid: &Layout, rects: &[Rect], _: usize) -> bool {
    let r = rects.last().unwrap();
    r.row >= 2 && r.row + 1 == laid.lines.len() && r.row <= 6
}

fn reaches_past_the_first_two_rows(laid: &Layout, rects: &[Rect], _: usize) -> bool {
    let (first, last) = (rects[0].row, rects.last().unwrap().row);
    first >= 1 && last >= first + 2 && last <= 7 && last < laid.lines.len()
}

fn rows_of(
    model: &Model,
    (n, k, width, node): (u16, u8, usize, usize),
) -> (Expr, usize, usize, usize) {
    let expr = model.expr(n, k);
    let laid = layout(&expr, &mcui::fold::Folds::none(&expr), width);
    let rects = laid.cursor(&expr, node);
    (
        expr,
        rects[0].row,
        rects.last().unwrap().row,
        laid.lines.len(),
    )
}

#[test]
fn the_window_end_moves_the_walk_by_one_line_at_each_side_of_the_boundary() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let at = find(&bytes, &model, reaches_past_the_first_two_rows);
    let (n, k, width, node) = at;
    let (expr, first, last, _) = rows_of(&model, at);
    let mut fm = Fm::new(&bytes);
    fm.built(n, k);
    let hi = first as u8 + 1;
    assert!(
        usize::from(hi) < last,
        "the node's rows reach hi + 1 or more"
    );
    let mut walked = Vec::new();
    for window in [(0, hi - 1), (0, hi), (0, hi + 1)] {
        let (frame, line, _) = passed(&mut fm, &expr, width, node, window);
        assert_eq!(
            line,
            usize::from(window.1) + 1,
            "the walk ends on the window's end, {window:?}"
        );
        walked.push((line, frame));
    }
    assert_eq!(walked[1].0, walked[0].0 + 1);
    assert_eq!(walked[2].0, walked[1].0 + 1);
    assert_ne!(
        walked[0].1, walked[1].1,
        "the row at hi - 1 is inverted by the second window only"
    );
    assert_ne!(
        walked[1].1, walked[2].1,
        "the row at hi is inverted by the third window only"
    );
}

#[test]
fn a_node_that_ends_inside_a_line_clears_the_cursor_flag_and_ends_the_walk_there() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let at = find(&bytes, &model, ends_inside_its_line);
    let (n, k, width, node) = at;
    let (expr, _, last, _) = rows_of(&model, at);
    let mut fm = Fm::new(&bytes);
    fm.built(n, k);
    let (_, line, cc) = passed(&mut fm, &expr, width, node, (0, 255));
    assert_eq!(line, last + 1, "the walk ends on the node's last line");
    assert_eq!(cc, 0, "cu_end cleared the flag");
}

#[test]
fn a_node_that_holds_its_last_line_whole_is_cleared_by_the_next_line_or_not_at_all() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let at = find(&bytes, &model, holds_its_last_line_whole);
    let (n, k, width, node) = at;
    let (expr, _, last, lines) = rows_of(&model, at);
    assert!(last + 1 < lines);
    let mut fm = Fm::new(&bytes);
    fm.built(n, k);
    let upto = last as u8 + 1;
    let (cut, cut_line, cut_cc) = passed(&mut fm, &expr, width, node, (0, upto));
    assert_eq!(
        cut_line,
        last + 2,
        "the window ends the walk on the line after the node's"
    );
    assert_eq!(cut_cc, 1, "the flag is still set");
    let place = (1, 0, (0, upto));
    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
    let at_cc = fm.rig.label("FV_CC");
    fm.rig.m.ram_page(SPARE_PAGE)[usize::from(at_cc - SPARE_BASE)] = 1;
    fm.clear();
    assert_eq!(fm.draw(1, 0, width, (0, upto)).status(), 0);
    let none = mcui::fold::Folds::none(&expr);
    same_frame(
        "no cursor, the flag left set",
        &fm.frame(),
        &model_frame_of(&expr, &none, width, place, None),
    );
    assert_ne!(fm.frame(), cut, "the node was inverted before");
    let (whole, line, cc) = passed(&mut fm, &expr, width, node, (0, 255));
    assert_eq!(line, last + 2, "the walk takes one more line");
    assert_eq!(cc, 0, "that line cleared the flag");
    assert_eq!(fm.cursor(NO_CURSOR).status(), 0);
    fm.clear();
    assert_eq!(fm.draw(1, 0, width, (0, 255)).status(), 0);
    let plain = fm.frame();
    let from = (last + 1) * 8 * 12;
    assert_eq!(
        whole[from..],
        plain[from..],
        "nothing is inverted on the extra line"
    );
    assert_ne!(
        whole[..from],
        plain[..from],
        "the node's lines are inverted"
    );
}

#[test]
fn a_node_that_runs_to_the_last_token_ends_the_walk_on_the_last_line() {
    let bytes = fixture::nodes_library();
    let model = Model::new(&bytes);
    let at = find(&bytes, &model, runs_to_the_last_token);
    let (n, k, width, node) = at;
    let (expr, _, last, lines) = rows_of(&model, at);
    assert_eq!(last + 1, lines);
    let mut fm = Fm::new(&bytes);
    fm.built(n, k);
    let (_, line, _) = passed(&mut fm, &expr, width, node, (0, 255));
    assert_eq!(line, lines, "no token is left after the last line");
}

/// The measured least and most, 17,596 and 38,788, with a ceiling 2 percent over and a floor under.
const LEAST: (u32, u32) = (17_000, 17_950);
const MOST: (u32, u32) = (38_000, 39_560);
/// fm_draw's most over the same six rows, 135,334 measured.
const DRAW: (u32, u32) = (132_600, 138_050);

#[test]
fn the_pass_over_six_rows_of_the_longest_statement_costs_what_the_header_says() {
    let bytes = fixture::nodes_library();
    let (n, k, _) = longest(&bytes);
    let mut fm = Fm::new(&bytes);
    let table = fm.built(n, k);
    let zero = fm.rig.call("CALL_NOP", Regs::default()).tstates;
    let (mut best, mut worst, mut draw) = (u32::MAX, 0, 0);
    for node in 0..table.len() {
        assert_eq!(fm.cursor(node as u8).status(), 0);
        let spent = pass(&mut fm, (3, 1, (1, 7)), 92).tstates - zero;
        best = best.min(spent);
        worst = worst.max(spent);
        fm.clear();
        draw = draw.max(fm.draw(3, 1, 92, (1, 7)).tstates - zero);
    }
    println!(
        "pass over six rows of the longest statement: least {best}, most {worst}; fm_draw most {draw}"
    );
    assert!((LEAST.0..=LEAST.1).contains(&best), "least {best}");
    assert!((MOST.0..=MOST.1).contains(&worst), "most {worst}");
    assert!((DRAW.0..=DRAW.1).contains(&draw), "fm_draw most {draw}");
    assert!(worst < draw / 3);
}
