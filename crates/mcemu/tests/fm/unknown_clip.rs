//! fm_clip over statements that hold unknowns, with the cut before, on and after an unknown,
//! against the model's Layout::clipped.

use crate::clip::{frame_of as clip_frame, kinds};
use crate::fit::widths_of;
use crate::folds::{fold_sets, put};
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::ui_support::same_frame;
use crate::unknown::*;
use crate::unknown_fold::*;
use mcui::canvas::GUTTER;
use mcui::fold::{Folds, Piece, fit_one, layout};

/// Where the cut fell against the unknowns of the laid out statement.
#[derive(Default, Debug)]
pub struct Cuts {
    pub runs: usize,
    pub fits: usize,
    pub before: usize,
    pub on: usize,
    pub after: usize,
    pub on_ellipsis: usize,
    pub on_hidden: usize,
    pub found: Found,
    pub refit: usize,
}

/// Puts `lead` as the conclusion when there is one, then `b`, and selects `b` with its nodes built.
fn reload(fm: &mut Fm, lead: Option<&Built>, b: &Built, what: &str) {
    assert_eq!(fm.drop_all().status(), 0);
    if let Some(l) = lead {
        assert_eq!(fm.put_built(l).status(), 0, "{what}: lead");
    }
    assert_eq!(fm.put_built(b).status(), 0, "{what}: put");
    let k = if lead.is_some() { 0 } else { 0xFF };
    assert_eq!(fm.select(k).status(), 0, "{what}: select");
    assert_eq!(fm.nodes().status(), 0, "{what}: nodes");
}

/// What the selected statement shows, in order: true for an ellipsis, false for a token or an
/// unknown. A hidden record has no gap.
fn shown(fm: &mut Fm) -> Vec<bool> {
    fm.records()
        .iter()
        .filter(|r| r[2] != 0)
        .map(|r| r[3] & 0x80 != 0 && r[3] & 0x10 == 0)
        .collect()
}

/// The record that becomes the clip's ellipsis: the one after the record of the last piece kept,
/// a hidden one included, or the first when no piece is kept.
fn cut_record(before: &[St], n: usize) -> usize {
    match n {
        0 => 0,
        n => {
            before
                .iter()
                .enumerate()
                .filter(|(_, s)| **s != St::Hidden)
                .nth(n - 1)
                .map(|(t, _)| t)
                .expect("a piece kept")
                + 1
        }
    }
}

fn after_cut(before: &[St], cut: usize) -> Vec<St> {
    (0..before.len())
        .map(|t| match t {
            t if t < cut => before[t],
            t if t == cut => St::Ellipsis,
            _ => St::Hidden,
        })
        .collect()
}

/// Clips `b` folded as `folds` to `rows` lines at `width` and compares with the model; then fits
/// it again, which drops the clip and reapplies the folds from the records the clip left.
pub fn compare_clip(
    fm: &mut Fm,
    lead: Option<&Built>,
    b: &Built,
    folds: &Folds,
    (rows, width): (usize, usize),
    counted_first: bool,
    tally: &mut Cuts,
) {
    let expr = &b.expr;
    let what = format!("rows {rows}, width {width}, counted first {counted_first}");
    reload(fm, lead, b, &what);
    put(fm, expr, &Folds::none(expr), folds);
    if counted_first {
        assert_eq!(fm.rows(width).status(), 0);
    }
    let plain = layout(expr, folds, width);
    let st = states(expr, folds);
    let seeds = Regs {
        a: 0x55,
        bc: ((rows as u16) << 8) | 0x77,
        de: (width as u16) << 8,
        ..Regs::default()
    };
    let before = fm.records();
    let out = fm.rig.call("FM_CLIP", seeds);
    assert_eq!(out.status(), 0, "{what}: fm_clip");
    if plain.rows() <= rows {
        assert_eq!(count(out), plain.rows(), "{what}: lines");
        if counted_first {
            assert_eq!(
                fm.records(),
                before,
                "{what}: a statement that fits is untouched"
            );
        }
        tally.fits += 1;
        tally.runs += 1;
        return;
    }
    let want = plain.clipped(width, rows);
    let n = want.pieces.len() - 1;
    for (p, piece) in plain.pieces.iter().enumerate() {
        if matches!(piece, Piece::Tok(t) if is_unknown(t)) {
            tally.before += usize::from(p > n);
            tally.on += usize::from(p == n);
            tally.after += usize::from(p < n);
        }
    }
    let cut = cut_record(&st, n);
    let what = format!("{what}, n {n}, cut {cut}, states {st:?}");
    let names = token_names(b);
    let at_cut = is_unknown(&names[cut]);
    tally.on_ellipsis += usize::from(at_cut && st[cut] == St::Ellipsis);
    tally.on_hidden += usize::from(at_cut && st[cut] == St::Hidden);
    assert_eq!(
        at_cut && st[cut] == St::Shown,
        plain
            .pieces
            .get(n)
            .is_some_and(|p| matches!(p, Piece::Tok(t) if is_unknown(t))),
        "{what}: the cut is on an unknown"
    );
    let counted = fm.rows(width);
    assert_eq!(
        (counted.status(), count(counted)),
        (0, want.rows()),
        "{what}: fm_rows"
    );
    assert_ne!(fm.header_flags() & 4, 0, "{what}: marked clipped");
    assert_eq!(shown(fm), kinds(&want), "{what}: what is shown");
    tally
        .found
        .add(check_records(fm, b, &after_cut(&st, cut), &what));
    fm.clear();
    assert_eq!(
        fm.draw(GUTTER, 0, width, (0, 8)).status(),
        0,
        "{what}: draw"
    );
    same_frame(&what, &fm.frame(), &clip_frame(&want));
    if lead.is_none() {
        let (w2, rows2) = (40, 2);
        let (hyp, concl) = widths_of(0, w2);
        assert_eq!(fm.fit(rows2, hyp, concl).status(), 0, "{what}: refit");
        let again = fit_one(expr, concl, rows2);
        let flags: Vec<bool> = (0..expr.len()).map(|n| again.is_folded(n)).collect();
        assert_eq!(fm.flags(), flags, "{what}: folds after the refit");
        assert_eq!(fm.rows(concl).status(), 0);
        assert_eq!(fm.header_flags() & 4, 0, "{what}: the refit drops the clip");
        tally.found.add(check_records(
            fm,
            b,
            &states(expr, &again),
            &format!("{what}: after the refit"),
        ));
        tally.refit += 1;
    }
    tally.runs += 1;
}

pub fn clip_cases() -> Vec<(&'static str, T)> {
    let mut cases = crate::unknown_fold::fold_cases();
    cases.push((
        "a run of unknowns",
        n(
            "wi",
            vec![
                n("wi", vec![T::U(1), T::U(2)]),
                n("wi", vec![T::U(30), T::U(254)]),
            ],
        ),
    ));
    cases
}

#[test]
fn a_clip_before_on_and_after_an_unknown_is_the_models_and_keeps_the_unknown() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let mut tally = Cuts::default();
    let mut runs = 0;
    for (_, t) in clip_cases() {
        let b = lab.build(&t);
        let expr = &b.expr;
        let sets = fold_sets(expr, 0x51DE + b.tokens.len() as u64, false);
        for (_, folds) in sets.iter().take(8) {
            for width in [60, 40, 30, 20, 12] {
                for rows in [1, 2, 3] {
                    for counted_first in [true, false] {
                        runs += 1;
                        let at = (rows, width);
                        compare_clip(&mut fm, None, &b, folds, at, counted_first, &mut tally);
                    }
                }
            }
        }
    }
    println!("unknown clip: {tally:?}");
    assert_eq!(tally.runs, runs);
    assert!(
        tally.before >= 400,
        "cut before an unknown: {}",
        tally.before
    );
    assert!(tally.on >= 130, "cut on an unknown: {}", tally.on);
    assert!(tally.after >= 220, "cut after an unknown: {}", tally.after);
    assert!(tally.on_ellipsis >= 15, "cut on an ellipsis of an unknown");
    assert!(tally.on_hidden >= 15, "cut on a hidden unknown");
    assert!(tally.found.shown >= 440 && tally.found.hidden >= 1600);
    assert!(tally.found.ellipsis >= 360 && tally.fits >= 800);
    assert_eq!(tally.refit, tally.runs - tally.fits);
}

#[test]
fn an_ordinary_statement_put_after_an_unknown_one_is_clipped_as_the_model_clips_it() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let lead = lab.build(&clip_cases()[0].1);
    assert!(!lead.trailer.is_empty());
    let ordinary = lab.build(&n(
        "wi",
        vec![
            n("wa", vec![v("ph"), n("wo", vec![v("ps"), v("ch")])]),
            n("wi", vec![n("wn", vec![v("ph")]), v("ps")]),
        ],
    ));
    assert!(ordinary.trailer.is_empty());
    let mut tally = Cuts::default();
    let sets = fold_sets(&ordinary.expr, 77, false);
    for (_, folds) in sets.iter().take(8) {
        for width in [60, 40, 30, 20, 12] {
            for rows in [1, 2, 3] {
                for counted_first in [true, false] {
                    let at = (rows, width);
                    compare_clip(
                        &mut fm,
                        Some(&lead),
                        &ordinary,
                        folds,
                        at,
                        counted_first,
                        &mut tally,
                    );
                }
            }
        }
    }
    println!("ordinary after unknown, clip: {tally:?}");
    assert_eq!(tally.runs, 240);
    assert!(tally.fits >= 120);
    assert_eq!(
        tally.found.shown + tally.found.hidden + tally.found.ellipsis,
        0
    );
    assert!(tally.runs - tally.fits >= 80, "clipped runs");
}

#[test]
fn a_statement_with_an_unknown_is_folded_and_clipped_after_nodes_were_built_for_a_plain_one() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let plain = lab.build(&n("wi", vec![v("ph"), v("ps")]));
    assert!(plain.trailer.is_empty());
    let (mut folded, mut clipped) = (0, 0);
    for (_, t) in clip_cases() {
        let b = lab.build(&t);
        let expr = &b.expr;
        let sets = fold_sets(expr, 0x51DE + b.tokens.len() as u64, false);
        for (_, folds) in sets.iter().take(3) {
            let what = format!("{:?}", b.tokens);
            assert_eq!(fm.drop_all().status(), 0);
            assert_eq!(fm.put_built(&plain).status(), 0);
            assert_eq!(fm.put_built(&b).status(), 0);
            assert_eq!(fm.select(0).status(), 0);
            assert_eq!(fm.nodes().status(), 0);
            assert_eq!(fm.select(0xFF).status(), 0);
            assert_eq!(fm.nodes().status(), 0);
            assert_eq!(fm.select(0).status(), 0);
            assert_eq!(
                fm.memory("FV_UM", 1),
                [0],
                "{what}: the last nodes were plain"
            );
            put(&mut fm, expr, &Folds::none(expr), folds);
            let width = 20;
            assert_eq!(fm.rows(width).status(), 0, "{what}: fm_rows");
            check_records(&mut fm, &b, &states(expr, folds), &what);
            folded += 1;
            let want = layout(expr, folds, width).clipped(width, 1);
            assert_eq!(fm.clip(1, width).status(), 0, "{what}: fm_clip");
            if fm.header_flags() & 4 != 0 {
                assert_eq!(fm.rows(width).status(), 0);
                let st = states(expr, folds);
                let cut = cut_record(&st, want.pieces.len() - 1);
                check_records(&mut fm, &b, &after_cut(&st, cut), &what);
                fm.clear();
                assert_eq!(fm.draw(GUTTER, 0, width, (0, 8)).status(), 0);
                same_frame(&what, &fm.frame(), &clip_frame(&want));
                clipped += 1;
            }
        }
    }
    assert_eq!(folded, 18);
    assert!(clipped >= 5, "clipped: {clipped}");
}

#[test]
fn a_clip_of_a_statement_with_an_unknown_leaves_the_records_of_the_statements_after_it() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    let cases = clip_cases();
    let a = lab.build(&cases[0].1);
    let c = lab.build(&cases[1].1);
    assert!(!a.trailer.is_empty() && !c.trailer.is_empty());
    let own = 4 * a.tokens.len();
    let mut clipped = 0;
    for (rows, width) in [(1, 20), (2, 20), (1, 12), (2, 30)] {
        assert_eq!(fm.drop_all().status(), 0);
        assert_eq!(fm.put_built(&a).status(), 0);
        assert_eq!(fm.put_built(&c).status(), 0);
        assert_eq!(fm.select(0xFF).status(), 0);
        assert_eq!(fm.nodes().status(), 0);
        let before = fm.memory("FM_TOKENS", own + 4 * c.tokens.len() + 256);
        assert_eq!(fm.clip(rows, width).status(), 0);
        clipped += usize::from(fm.header_flags() & 4 != 0);
        let after = fm.memory("FM_TOKENS", own + 4 * c.tokens.len() + 256);
        assert_eq!(
            after[own..],
            before[own..],
            "rows {rows}, width {width}: what follows the clipped statement"
        );
    }
    assert!(clipped >= 3, "clipped runs: {clipped}");
}
