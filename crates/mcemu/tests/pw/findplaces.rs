use crate::find::{check_places, expected};
use crate::proofs::*;
use crate::rig::*;
use crate::shape::*;
use crate::support::*;
use mcpack::library::decode;
use std::collections::BTreeMap;

/// Every place of theorem `label` (or of the case's `tgt`) found with the bytes around the block
/// seeded, returning for each place its subgoal count. The block is compared with the model's
/// figures by `check_places`; here every byte past what the count writes must still be the marker.
fn untouched_past_the_count(rig: &mut Rig, total: u32) -> Vec<usize> {
    let mut counts = Vec::new();
    for place in 1..=total {
        rig.poke(BLOCK - 1, &[MARK; FIND_SIZE + 2]);
        assert_eq!(rig.find(place).status(), ST_OK, "place {place}");
        let all = rig.peek(BLOCK - 1, FIND_SIZE + 2);
        let n = usize::from(all[1 + 11]);
        assert_eq!(all[0], MARK, "place {place}: the byte before the block");
        assert_eq!(
            all[FIND_SIZE + 1],
            MARK,
            "place {place}: the byte after the block"
        );
        let block = &all[1..=FIND_SIZE];
        assert_eq!(
            block[16 + n..FIND_PLACES],
            vec![MARK; FIND_PLACES - 16 - n],
            "place {place}: between the numbers and the places"
        );
        assert_eq!(
            block[FIND_PLACES + 3 * n..],
            vec![MARK; FIND_SIZE - FIND_PLACES - 3 * n],
            "place {place}: after the places"
        );
        counts.push(n);
    }
    counts
}

#[test]
fn a_node_writes_its_numbers_and_places_and_no_byte_between_or_past_them() {
    let bytes = fixture();
    let library = decode(&bytes).unwrap();
    let lib = model_of("fixture", &bytes);
    let tc = provable(&bytes).unwrap();
    let mut rig = opened(&bytes);
    let mut by_count: BTreeMap<usize, usize> = BTreeMap::new();
    for n in (0..library.assertions.len())
        .filter(|&n| library.assertions[n].theorem && library.assertions[n].label != "wtest")
    {
        let (z, goals, pairs) = walked_with_tree(&mut rig, &lib, &library, &bytes, tc, n);
        let list: Vec<u32> = (1..=z.total).collect();
        check_places(&mut rig, &goals, &pairs, &z, &list);
        for c in untouched_past_the_count(&mut rig, z.total) {
            *by_count.entry(c).or_default() += 1;
        }
    }
    assert_eq!(
        by_count,
        BTreeMap::from([(0, 18), (1, 1), (2, 8), (3, 1)]),
        "nodes by subgoal count"
    );
}

#[test]
fn a_shared_goal_twice_among_the_subgoals_takes_its_size_for_each_use() {
    let bytes = fixture();
    let library = decode(&bytes).unwrap();
    let lib = model_of("fixture", &bytes);
    let tc = provable(&bytes).unwrap();
    let mut rig = opened(&bytes);
    for (label, total) in [("use2", 3), ("use3", 4)] {
        let n = usize::from(number_of(&bytes, label));
        let (z, goals, pairs) = walked_with_tree(&mut rig, &lib, &library, &bytes, tc, n);
        assert_eq!(z.total, total, "{label}: the precondition");
        check_places(&mut rig, &goals, &pairs, &z, &[1]);
        rig.seed_find();
        assert_eq!(rig.find(1).status(), ST_OK);
        let at = found(&rig.find_bytes());
        let k = at.subgoals.len();
        assert_eq!(k as u32, total - 1, "{label}: one subgoal for each use");
        assert!(
            at.subgoals.iter().all(|&g| g == at.subgoals[0]),
            "{label}: the same goal each time"
        );
        assert_eq!(
            at.places,
            (2..=total).collect::<Vec<u32>>(),
            "{label}: a leaf of size 1 for each use"
        );
    }
}

#[test]
fn a_shared_goal_under_two_parents_has_a_place_under_each() {
    let (bytes, n) = crate::limits::one(
        &["ax-c"],
        &[
            Num(0),
            Num(0),
            Num(0),
            Num(1),
            Num(1),
            Num(2),
            Save,
            Num(1),
            Num(2),
            Num(0),
            Num(3),
            Num(1),
            Num(2),
            Num(2),
        ],
    );
    let library = decode(&bytes).unwrap();
    let lib = model_of("shared", &bytes);
    let tc = provable(&bytes).unwrap();
    let mut rig = opened(&bytes);
    let (z, goals, pairs) = walked_with_tree(&mut rig, &lib, &library, &bytes, tc, usize::from(n));
    assert_eq!((z.total, z.rows.len()), (11, 8), "the precondition");
    let all: Vec<u32> = (1..=z.total).collect();
    check_places(&mut rig, &goals, &pairs, &z, &all);
    let mut at = |place| {
        rig.seed_find();
        assert_eq!(rig.find(place).status(), ST_OK);
        found(&rig.find_bytes())
    };
    let (under_first, under_second) = (at(3), at(8));
    assert_eq!(under_first.goal, under_second.goal, "the same goal");
    assert_eq!(
        (under_first.parent, under_second.parent),
        (2, 7),
        "under two parents"
    );
    assert_eq!((at(1).places, at(2).places), (vec![2, 7], vec![3, 6]));
    assert_eq!(at(7).places, vec![8, 11]);
}

#[test]
fn a_node_of_31_subgoals_writes_the_last_byte_of_the_block_and_the_next_is_untouched() {
    let case = crate::caps::fanout(&[31, 31]);
    let library = decode(&case.bytes).unwrap();
    let lib = model_of("fanout", &case.bytes);
    let tc = provable(&case.bytes).unwrap();
    let mut rig = opened(&case.bytes);
    let n = usize::from(case.n);
    let (z, goals, pairs) = walked_with_tree(&mut rig, &lib, &library, &case.bytes, tc, n);
    let want = expected(&goals, &pairs, &z, 1);
    assert_eq!(want.subgoals.len(), 31, "the precondition");
    let last = want.places[30];
    assert_eq!(
        last, 63,
        "the precondition: 31 subtrees of 2 under the root"
    );
    check_places(&mut rig, &goals, &pairs, &z, &[1, 2, 3, last]);
    rig.poke(BLOCK - 1, &[MARK; FIND_SIZE + 2]);
    assert_eq!(rig.find(1).status(), ST_OK);
    let all = rig.peek(BLOCK - 1, FIND_SIZE + 2);
    assert_eq!(all[1 + 11], 31, "the precondition");
    assert_eq!(all[0], MARK, "the byte before the block");
    assert_eq!(all[FIND_SIZE + 1], MARK, "the first byte it must not write");
    let block = &all[1..=FIND_SIZE];
    assert_eq!(
        block[FIND_SIZE - 3..],
        [last as u8, (last >> 8) as u8, 0],
        "the 31st place ends the block"
    );
    assert_eq!(found(block).places.len(), 31);
}
