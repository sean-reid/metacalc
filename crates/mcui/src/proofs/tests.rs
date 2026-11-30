use super::*;

/// A saved proof of theorem `n` with one step, as far as the set reads it.
fn proof(n: u16) -> SavedProof {
    let mut bytes = vec![0; 16];
    bytes[9..11].copy_from_slice(&n.to_le_bytes());
    bytes[12] = 1;
    SavedProof { library: 0, bytes }
}

#[test]
fn the_set_never_holds_more_than_sixteen_whichever_way_a_proof_comes_in() {
    let mut set = Proofs::new(0);
    for n in 0..20 {
        set.store(&proof(n));
    }
    assert_eq!((set.iter().count(), set.count()), (16, 16));
    assert!(set.find(0, 15).is_some() && set.find(0, 16).is_none());
    assert_eq!(set.restore(proof(16)), Err(RestoreError::Full));
    assert_eq!(set.restore(proof(3)), Ok(()));
    assert_eq!((set.iter().count(), set.count()), (16, 16));

    let mut set = Proofs::new(0);
    for n in 0..16 {
        assert_eq!(set.restore(proof(n)), Ok(()));
    }
    assert_eq!(
        set.count(),
        16,
        "proofs restored count, whatever the table said"
    );
    assert!(!set.admits(0, 16) && set.admits(0, 5));
    set.store(&proof(16));
    assert_eq!(set.iter().count(), 16);
}
