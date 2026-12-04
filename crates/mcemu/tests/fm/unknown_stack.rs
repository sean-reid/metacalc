//! The bytes of fm's stack the entries reach on a statement that holds unknowns, against the
//! header's figures.

use crate::fixture;
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::unknown::*;
use crate::unknown_cost::{Raw, pair};
use crate::unknown_fold::fold_cases;
use mcui::canvas::GUTTER;

/// The header's two stack figures: the deepest of the entries on a store with no unknown, and fm_fit
/// on a store that holds one.
const NO_UNKNOWN: &str = "The tests measure";
const WITH_UNKNOWN: &str = "with no unknown, and";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Entry {
    Put,
    Nodes,
    Fold,
    Draw,
    Clip,
    Pass,
    Span,
    Fit,
    FitEach,
    FitMany,
}

const ENTRIES: [Entry; 10] = [
    Entry::Put,
    Entry::Nodes,
    Entry::Fold,
    Entry::Draw,
    Entry::Clip,
    Entry::Pass,
    Entry::Span,
    Entry::Fit,
    Entry::FitEach,
    Entry::FitMany,
];

/// The bytes of fm's stack an entry reaches, found by filling the stack with a mark first and
/// counting what the call overwrote, with two marks. A statement is put alone in the store, except
/// for fm_fit_each and the second fm_fit, which run on a store of all of `raws`.
fn reached(bytes: &[u8], raws: &[Raw], entry: Entry) -> usize {
    let many = matches!(entry, Entry::FitEach | Entry::FitMany);
    let mut deepest = 0;
    for mark in [0xA5u8, 0x5A] {
        let mut fm = Fm::new(bytes);
        let top = fm.rig.label("FM_STACK_TOP") - SPARE_BASE;
        let low = usize::from(fm.rig.label("FM_STACK") - SPARE_BASE);
        let fill = |fm: &mut Fm| fm.rig.m.ram_page(SPARE_PAGE)[low..usize::from(top)].fill(mark);
        let used = |fm: &mut Fm| {
            let page = fm.rig.m.ram_page(SPARE_PAGE);
            let unused = page[low..usize::from(top)]
                .iter()
                .take_while(|&&b| b == mark)
                .count();
            usize::from(top) - low - unused
        };
        let stores: Vec<&[Raw]> = if many {
            vec![raws]
        } else {
            raws.chunks(1).collect()
        };
        for store in stores {
            assert_eq!(fm.drop_all().status(), 0);
            for raw in store {
                let regs = raw.stage(&mut fm);
                if entry == Entry::Put {
                    fill(&mut fm);
                }
                assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0);
            }
            if entry == Entry::Put {
                deepest = deepest.max(used(&mut fm));
                continue;
            }
            if many {
                fill(&mut fm);
                if entry == Entry::FitEach {
                    assert_eq!(fm.fit_each(2, 94, 94).status(), 0);
                } else {
                    assert_eq!(fm.fit(2, 94, 94).status(), 0);
                    assert_eq!(fm.fit(3 * store.len(), 94, 94).status(), 0);
                }
                deepest = deepest.max(used(&mut fm));
                continue;
            }
            assert_eq!(fm.select(0xFF).status(), 0);
            if entry == Entry::Nodes {
                fill(&mut fm);
                assert_eq!(fm.nodes().status(), 0);
                deepest = deepest.max(used(&mut fm));
                continue;
            }
            let nodes = count(fm.nodes());
            let some = |fm: &mut Fm, every: usize| {
                for node in (0..nodes.min(120)).step_by(every) {
                    assert_eq!(fm.fold(node, 2).status(), 0);
                }
            };
            match entry {
                Entry::Fold => {
                    fill(&mut fm);
                    some(&mut fm, 1);
                }
                Entry::Draw => {
                    some(&mut fm, 3);
                    fill(&mut fm);
                    for (x, row, width, window) in [(GUTTER, 1, 94, (1, 7)), (1, 0, 30, (0, 8))] {
                        assert_eq!(fm.draw(x, row, width, window).status(), 0);
                    }
                }
                Entry::Clip => {
                    some(&mut fm, 2);
                    fill(&mut fm);
                    assert_eq!(fm.clip(1, 30).status(), 0);
                }
                Entry::Span => {
                    some(&mut fm, 3);
                    fill(&mut fm);
                    for node in (0..nodes).step_by(2) {
                        assert_eq!(fm.span(node, 94).status(), 0);
                    }
                }
                Entry::Pass => {
                    some(&mut fm, 3);
                    fm.clear();
                    assert_eq!(fm.draw(1, 0, 94, (0, 8)).status(), 0);
                    for node in 0..nodes.min(40) {
                        assert_eq!(fm.cursor(node as u8).status(), 0);
                        fill(&mut fm);
                        let regs = Regs {
                            de: (94 << 8) | 1,
                            bc: 8,
                            ..Regs::default()
                        };
                        assert_eq!(fm.rig.call("FM_PASS", regs).status(), 0);
                        deepest = deepest.max(used(&mut fm));
                    }
                }
                _ => {
                    fill(&mut fm);
                    assert_eq!(fm.fit(2, 94, 94).status(), 0);
                    assert_eq!(fm.fit(1, 30, 30).status(), 0);
                }
            }
            deepest = deepest.max(used(&mut fm));
        }
    }
    deepest
}

fn stack_figures(bytes: &[u8], raws: &[Raw]) -> Vec<(Entry, usize)> {
    ENTRIES
        .iter()
        .map(|&e| (e, reached(bytes, raws, e)))
        .collect()
}

#[test]
fn the_entries_reach_this_much_of_fms_stack_on_a_statement_with_unknowns() {
    let bytes = fixture::nodes_library();
    let (plain, long) = pair(&bytes, number_of(&bytes, "longest"), 0xFF);
    let lab = lab();
    let cases: Vec<Raw> = fold_cases()
        .iter()
        .map(|(_, t)| Raw::of(&lab.build(t)))
        .collect();
    let long_got = stack_figures(&bytes, &[long]);
    let case_got = stack_figures(&lab.bytes, &cases);
    let variables = stack_figures(&bytes, &[plain]);
    println!(
        "fm's stack, bytes reached: {long_got:?} on the longest statement with unknowns, \
         {case_got:?} on the fold cases, {variables:?} on the longest with variables; the header \
         says {} and {}",
        header_figure(NO_UNKNOWN),
        header_figure(WITH_UNKNOWN)
    );
    let figures = |got: &[(Entry, usize)]| got.iter().map(|g| g.1).collect::<Vec<_>>();
    assert_eq!(
        figures(&long_got),
        [14, 8, 8, 12, 14, 10, 12, 20, 20, 20],
        "the longest statement with unknowns"
    );
    assert_eq!(
        figures(&case_got),
        [14, 8, 8, 12, 14, 10, 12, 24, 24, 24],
        "the fold cases"
    );
    assert_eq!(
        figures(&variables),
        [14, 8, 8, 12, 8, 10, 10, 14, 14, 14],
        "the longest statement with variables"
    );
    let deepest = |got: &[(Entry, usize)]| got.iter().map(|g| g.1).max().unwrap();
    assert_eq!(
        usize::try_from(header_figure(NO_UNKNOWN)),
        Ok(deepest(&variables)),
        "the header's figure for a store with no unknown"
    );
    let fit_many = |got: &[(Entry, usize)]| got.iter().find(|g| g.0 == Entry::FitMany).unwrap().1;
    assert_eq!(
        usize::try_from(header_figure(WITH_UNKNOWN)),
        Ok(fit_many(&case_got)),
        "the header's figure for fm_fit on a store that holds an unknown"
    );
    assert_eq!(
        deepest(&case_got).max(deepest(&long_got)),
        fit_many(&case_got),
        "fm_fit is the deepest entry"
    );
}
