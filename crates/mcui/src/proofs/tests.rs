use super::*;

/// A saved proof of theorem `n` with `steps` steps, as far as the set reads it.
fn proof_of(n: u16, steps: u8) -> SavedProof {
    let mut bytes = vec![0; 16 + 3 * usize::from(steps)];
    bytes[9..11].copy_from_slice(&n.to_le_bytes());
    bytes[12] = steps;
    SavedProof { library: 0, bytes }
}

fn proof(n: u16) -> SavedProof {
    proof_of(n, 1)
}

fn numbers(set: &Proofs) -> Vec<u16> {
    set.vars().map(Var::number).collect()
}

#[test]
fn the_set_never_holds_more_than_sixteen_whichever_way_a_proof_comes_in() {
    let mut set = Proofs::new();
    for n in 0..20 {
        set.store(&proof(n));
    }
    assert_eq!((set.iter().count(), set.count()), (16, 16));
    assert!(set.find(15).is_some() && set.find(16).is_none());
    assert_eq!(set.restore(proof(16)), Err(RestoreError::Full));
    assert_eq!(set.restore(proof(3)), Ok(()));
    assert_eq!((set.iter().count(), set.count()), (16, 16));

    let mut set = Proofs::new();
    for n in 0..16 {
        assert_eq!(set.restore(proof(n)), Ok(()));
    }
    assert_eq!(set.count(), 16);
    assert!(!set.admits(16) && set.admits(5));
    set.store(&proof(16));
    assert_eq!(set.iter().count(), 16);
}

#[test]
fn the_goal_the_screen_was_on_reads_from_byte_11() {
    let goal = |byte: u8| {
        let mut saved = proof(0);
        saved.bytes[11] = byte;
        saved.goal()
    };
    assert_eq!(goal(0xfe), None);
    assert_eq!(goal(0xff), None);
    assert_eq!(goal(95), Some(95));
    assert_eq!(goal(96), Some(96));
    assert_eq!(goal(0), Some(0));
    assert_eq!(goal(0xfd), Some(0xfd));
    let short = SavedProof {
        library: 0,
        bytes: vec![0; 11],
    };
    assert_eq!(short.goal(), None);
}

#[test]
fn the_count_is_every_variable_held_in_any_state() {
    let mut set = Proofs::new();
    set.plant(7, proof(7).bytes, true);
    set.plant(8, b"foreign".to_vec(), false);
    set.plant(9, Vec::new(), false);
    assert_eq!(set.count(), 3);
    for n in 100..114 {
        set.plant(n, vec![1], false);
    }
    assert_eq!(set.count(), 17, "a link transfer can pass 16");
    assert!(set.admits(7) && !set.admits(200));
    set.plant(7, vec![2, 3], false);
    assert_eq!(set.count(), 17, "a variable of the number is replaced");
    assert!(!set.find(7).unwrap().archived());
    set.remove(7);
    set.remove(7);
    assert_eq!((set.count(), set.find(7).is_none()), (16, true));
}

#[test]
fn a_planted_variable_replaces_the_one_of_its_number_in_place() {
    let mut set = Proofs::new();
    for n in [5, 3, 9] {
        set.plant(n, vec![n as u8], false);
    }
    set.plant(3, vec![30], true);
    assert_eq!(numbers(&set), [5, 3, 9]);
    let var = set.find(3).unwrap();
    assert_eq!((var.bytes(), var.archived()), (&[30u8][..], true));
}

#[test]
fn a_proof_with_no_step_left_is_dropped_whatever_held_it() {
    let mut set = Proofs::new();
    set.store(&proof(4));
    set.store(&proof_of(4, 2));
    assert_eq!(set.find(4).unwrap().bytes().len(), 22);
    set.store(&proof_of(4, 0));
    assert_eq!(set.count(), 0);
    set.store(&proof_of(5, 0));
    assert_eq!(set.count(), 0, "one begun with no step is not kept");
    set.restore(proof(6)).unwrap();
    set.store(&proof_of(6, 0));
    assert_eq!(set.count(), 0, "a restored one is dropped as well");
}

#[test]
fn a_new_proof_is_refused_at_sixteen_variables_of_any_state_unless_one_has_its_number() {
    let mut set = Proofs::new();
    for n in 0..16 {
        set.plant(n, b"x".to_vec(), n % 2 == 0);
    }
    set.store(&proof(40));
    assert_eq!(set.count(), 16);
    assert!(set.find(40).is_none());
    set.store(&proof_of(1, 3));
    assert_eq!(set.find(1).unwrap().bytes().len(), 25);
    assert_eq!(set.count(), 16);
}

#[test]
fn an_archived_variable_is_never_replaced_or_dropped() {
    let mut set = Proofs::new();
    set.plant(2, proof(2).bytes, true);
    let before = set.find(2).unwrap().bytes().to_vec();
    set.store(&proof_of(2, 4));
    set.store(&proof_of(2, 0));
    let var = set.find(2).unwrap();
    assert_eq!((var.bytes(), var.archived()), (&before[..], true));
    assert_eq!(set.count(), 1);
}

#[test]
fn the_finished_mark_is_byte_eleven_at_feh_alone() {
    let mut set = Proofs::new();
    for (number, mark, done) in [
        (1, 0xfe, true),
        (2, 0xfd, false),
        (3, 0xff, false),
        (4, 0x00, false),
    ] {
        let mut bytes = vec![0; 16];
        bytes[11] = mark;
        set.plant(number, bytes, false);
        assert_eq!(set.find(number).unwrap().done(), done, "{mark:02x}");
    }
    let mut elsewhere = vec![0xfe; 16];
    elsewhere[11] = 0;
    set.plant(5, elsewhere, false);
    set.plant(6, vec![0xfe; 11], false);
    let mut short = vec![0; 15];
    short[11] = 0xfe;
    set.plant(7, short, false);
    assert!(![5, 6, 7].iter().any(|&n| set.find(n).unwrap().done()));
}

#[test]
fn with_no_library_held_every_variable_lists_by_number() {
    let mut set = Proofs::new();
    for n in [30, 10, 20] {
        set.plant(n, proof(n).bytes, n == 20);
    }
    let rows = set.listing(&[]);
    assert_eq!(
        rows.iter()
            .map(|r| (r.number, r.state, r.steps, r.archived))
            .collect::<Vec<_>>(),
        [
            (10, VarState::Foreign, Some(1), false),
            (20, VarState::Foreign, Some(1), true),
            (30, VarState::Foreign, Some(1), false),
        ]
    );
}
