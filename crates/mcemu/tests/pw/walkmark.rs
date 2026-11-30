//! The walk's mark in the kernel's ready word: a continue refuses a mark that differs from the
//! walk's in one byte, and a start keeps fm's mark only where it is fm's.

use crate::goal::*;
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;

#[test]
fn a_walk_whose_mark_has_the_right_high_byte_and_a_wrong_low_one_is_not_continued() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, "mp2s");
    let mut rig = opened(&bytes);
    assert_eq!(rig.call(SHAPE, regs_with(n, tc, 1)).status(), MORE);
    let (ready, own) = (rig.label("KV_READY"), rig.label("PW_MARK_OWN"));
    assert_eq!(
        spare_get(&mut rig, ready, 2),
        own.to_le_bytes(),
        "the walk's mark"
    );
    spare_put(&mut rig, ready, &(own ^ 1).to_le_bytes());
    assert_eq!(
        spare_get(&mut rig, ready, 2)[1],
        (own >> 8) as u8,
        "the high byte is the walk's"
    );
    rig.seed_result();
    assert_eq!(rig.more(1).status(), NO_WALK);
}

#[test]
fn a_start_over_a_mark_near_fms_marks_leaves_the_walks_own_unless_it_is_fms() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, "mp2s");
    let probe = opened(&bytes);
    let (owned, walked_mark, own) = (
        probe.label("FM_OWNED"),
        probe.label("FM_WALKED"),
        probe.label("PW_MARK_OWN"),
    );
    assert_eq!(walked_mark, owned + 1);
    assert!(
        owned & 0xFF < 0xFD,
        "the marks around fm's keep its high byte"
    );
    for (before, after) in [
        (owned, walked_mark),
        (owned + 1, walked_mark),
        (owned + 2, own),
        (owned - 1, own),
        (owned & 0xFF, own),
        ((owned & 0xFF) + 1, own),
    ] {
        let mut rig = opened(&bytes);
        let ready = rig.label("KV_READY");
        spare_put(&mut rig, ready, &before.to_le_bytes());
        assert_eq!(
            spare_get(&mut rig, ready, 2),
            before.to_le_bytes(),
            "{before:#x}: seeded"
        );
        assert_eq!(rig.sliced(n, tc, 0).0, ST_OK, "{before:#x}");
        assert_eq!(
            spare_get(&mut rig, ready, 2),
            after.to_le_bytes(),
            "{before:#x}"
        );
    }
}
