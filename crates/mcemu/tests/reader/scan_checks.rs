use crate::damaged::{offset_of, row_of, with};
use crate::scan::primed;
use crate::scan_order::{BOUND_MAX, P, Q, WALK, WI, fixture};
use crate::scanlib::*;
use crate::support::*;
use crate::treelibs::axioms;
use mcpack::library::CANDIDATE_ORDER;

/// The syntax axioms of `axioms(n)` with their arities, as the table of a call packs them.
fn arities_of(bytes: &[u8]) -> Vec<u8> {
    decoded(bytes)
        .sections
        .unwrap()
        .trees
        .unwrap()
        .syntax
        .iter()
        .map(|s| s.arity as u8)
        .collect()
}

#[test]
fn the_checks_of_a_call_come_in_the_order_the_header_gives() {
    let f = fixture(WALK);
    let goal = vec![WI, P, Q];
    let table = Some(f.host.arities.as_slice());
    let status = |bytes: &[u8], block: [u16; 4], goal: &[u8]| {
        primed(bytes)
            .scan_call(READER, block, goal, table, None)
            .status
    };
    let (past, arities) = (BOUND_MAX + 99, READER.arities);
    let without = with(&f.bytes, |b| {
        let row = row_of(b, CANDIDATE_ORDER);
        b[row] = 0x63;
    });
    let tops = f.host.arities.len();
    let start = offset_of(&f.bytes, CANDIDATE_ORDER) as usize + 4 + 2 * tops;
    let mut broken = f.bytes.clone();
    broken[start..start + 2].copy_from_slice(&(f.host.order.len() as u16 + 1).to_le_bytes());
    assert_eq!(status(&without, [0, BOUND_MAX, 0, arities], &goal), 2);
    assert_eq!(status(&without, [0, past, 9, arities], &goal), 9);
    assert_eq!(status(&f.bytes, [0, past, 9, arities], &[WI, P]), 5);
    assert_eq!(status(&broken, [0, BOUND_MAX, 9, arities], &[WI, P]), 2);
    assert_eq!(status(&broken, [99, BOUND_MAX, 9, arities], &goal), 3);
    assert_eq!(status(&f.bytes, [99, BOUND_MAX, 9, arities], &goal), 5);
}

#[test]
fn a_library_of_more_than_127_syntax_axioms_answers_13_after_the_bound_and_before_the_goal() {
    let many = axioms(130);
    let table = arities_of(&many);
    assert_eq!(table.len(), 130);
    let status = |block: [u16; 4], goal: &[u8]| {
        primed(&many)
            .scan_call(READER, block, goal, Some(&table), None)
            .status
    };
    let arities = READER.arities;
    let (whole, split) = (&[P][..], &[P, P][..]);
    assert_eq!(status([0, 10, 9, arities], whole), 13);
    assert_eq!(status([0, 9999, 9, arities], whole), 5, "the bound first");
    assert_eq!(status([0, 9999, 9, arities], split), 5, "the bound first");
    assert_eq!(status([0, 10, 9, arities], split), 13, "13 before the goal");
    let f = fixture(WALK);
    let status = |block: [u16; 4], goal: &[u8]| {
        primed(&f.bytes)
            .scan_call(READER, block, goal, Some(&f.host.arities), None)
            .status
    };
    assert_eq!(
        status([0, 10, 9, arities], split),
        2,
        "127 or fewer: the goal"
    );
}

#[test]
fn runs_that_overlap_answer_3_and_the_unforged_library_answers_as_the_model() {
    let f = fixture(WALK);
    let tops = f.host.arities.len();
    let goal = vec![WI, P, Q];
    let bare = f.host.starts[tops];
    assert_eq!(
        (
            f.host.starts[usize::from(WI)],
            f.host.starts[usize::from(WI) + 1],
            bare
        ),
        (2, 7, 9),
        "wi's run, and the bare run that begins two entries after it"
    );
    let start_at = |s: usize| offset_of(&f.bytes, CANDIDATE_ORDER) as usize + 4 + 2 * s;
    let model = model_hits(&f.catalog, &f.syntax, &goal, usize::from(BOUND_MAX));
    let mut rig = primed(&f.bytes);
    let (got, _) = rig.scan_all(READER, &goal, &f.host, BOUND_MAX, 9);
    assert_eq!(got, model, "the unforged library");
    assert!(!model.is_empty());
    let block = [3u16, BOUND_MAX, 9, READER.arities];
    let mut want = Vec::new();
    for w in block {
        want.extend(w.to_le_bytes());
    }
    for (what, end, status_is_3) in [
        ("the first run ends where the bare run begins", bare, false),
        (
            "the first run reaches one entry into the bare run",
            bare + 1,
            true,
        ),
        (
            "the first run covers the bare run",
            f.host.order.len() as u16,
            true,
        ),
    ] {
        let mut bytes = f.bytes.clone();
        let at = start_at(usize::from(WI) + 1);
        bytes[at..at + 2].copy_from_slice(&end.to_le_bytes());
        let mut rig = primed(&bytes);
        let s = rig.scan_call(READER, block, &goal, Some(&f.host.arities), None);
        assert_eq!(s.status == 3, status_is_3, "{what}: status {}", s.status);
        if status_is_3 {
            assert_eq!(rig.peek(READER.block, 8), want, "{what}: the block");
        } else {
            let walk: Vec<u16> =
                f.host.order[usize::from(f.host.starts[usize::from(WI)])..].to_vec();
            let hits: Vec<(usize, u16)> = walk
                .iter()
                .enumerate()
                .map(|(place, &n)| (place, n))
                .filter(|&(_, n)| {
                    n < BOUND_MAX
                        && f.host.conclusions[usize::from(n)]
                            .as_ref()
                            .is_some_and(|t| f.host.fits(&goal, t))
                        && !f.host.syntax.contains(&n)
                })
                .collect();
            assert_eq!(
                hits.iter().map(|h| h.1).collect::<Vec<_>>(),
                model,
                "{what}: the walk is the section's order from the run's start"
            );
            let (place, first) = *hits
                .iter()
                .find(|&&(place, _)| place >= usize::from(block[0]))
                .expect("a hit after the start");
            assert_eq!(
                (s.status, s.hl, s.next),
                (ST_OK, first, place as u16 + 1),
                "{what}: the first hit from place 3"
            );
        }
    }
}
