//! The checks pw_goal makes before it builds anything: the library is open, the buffer lies in
//! bank B, the walk's variables hold their sum, the token pointer is inside the scratch, and the
//! goal's run starts inside the proof. Each refusal leaves the buffer and the scratch as they were.

use crate::goal::*;
use crate::host::mirror;
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcpack::library::decode;

const CLOSED: u8 = 4;
const ARG: u8 = 2;

fn fixture_rig() -> Rig {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s") as usize;
    walked(&bytes, n)
}

/// A call of goal `g` with the buffer seeded: the status and whether the buffer is as seeded.
fn goal_call(rig: &mut Rig, regs: Regs) -> (u8, bool) {
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    let out = rig.call(GOAL, regs);
    (out.status(), rig.peek(BLOCK, 255) == [NOT_FOUND; 255])
}

fn flip(rig: &mut Rig, at: u16) {
    let was = spare_get(rig, at, 1)[0];
    spare_put(rig, at, &[was ^ 0x5A]);
}

#[test]
fn a_goal_on_a_closed_library_is_refused_as_closed() {
    let mut rig = fixture_rig();
    let at = rig.label("LR_OPEN");
    let magic = rig.label("OPEN_MAGIC");
    assert_eq!(rig.peek(at, 2), magic.to_le_bytes(), "the library is open");
    assert_eq!(goal_call(&mut rig, goal_regs(0, 0)).0, 0, "an open library");
    let mut rig = fixture_rig();
    rig.poke(at, &[0, 0]);
    assert_eq!(rig.peek(at, 2), [0, 0], "the library is closed");
    let (status, kept) = goal_call(&mut rig, goal_regs(0, 0));
    assert_eq!(status, CLOSED, "a closed library");
    assert!(kept, "the buffer");
}

#[test]
fn a_buffer_that_ends_one_byte_past_bank_b_is_refused_and_one_that_ends_at_it_is_not() {
    let mut regs = goal_regs(0, 0);
    regs.de = 0xBF01;
    let mut rig = fixture_rig();
    assert_eq!(rig.call(GOAL, regs).status(), 0, "the buffer ends at $C000");
    let mut rig = fixture_rig();
    regs.de = 0xBF02;
    assert_eq!(
        rig.call(GOAL, regs).status(),
        ARG,
        "the buffer ends at $C001"
    );
}

#[test]
fn the_last_persistent_byte_and_the_sums_high_byte_are_checked_before_a_goal() {
    let sum = fixture_rig().label("PV_SUM");
    let vars = fixture_rig().label("PW_VARS");
    assert_eq!(sum, vars + 0x30, "the sum follows the persistent bytes");
    for (name, at) in [
        ("the last persistent byte", sum - 1),
        ("the sum's high byte", sum + 1),
    ] {
        let mut rig = fixture_rig();
        assert_eq!(
            goal_call(&mut rig, goal_regs(0, 0)).0,
            0,
            "{name}: untouched"
        );
        let mut rig = fixture_rig();
        flip(&mut rig, at);
        let (status, kept) = goal_call(&mut rig, goal_regs(0, 0));
        assert_eq!(status, NO_TABLE, "{name}");
        assert!(kept, "{name}: the buffer");
    }
}

#[test]
fn a_token_pointer_at_the_scratch_end_is_refused_before_the_build_writes_anything() {
    let rig = fixture_rig();
    let (tokp, base, end) = (
        rig.label("FV_TOKP"),
        rig.label("PG_BASE"),
        rig.label("PG_SCRATCH_END"),
    );
    assert_eq!(end, 0xFE00, "the scratch ends below the OS's memory");
    for (at, refused) in [(end, true), (end - 1, false)] {
        let mut rig = fixture_rig();
        spare_put(&mut rig, tokp, &at.to_le_bytes());
        spare_put(&mut rig, base, &[0xA5, 0xA5]);
        assert_eq!(
            spare_get(&mut rig, tokp, 2),
            at.to_le_bytes(),
            "the pointer"
        );
        let (status, kept) = goal_call(&mut rig, goal_regs(0, 0));
        if refused {
            assert_eq!(status, NO_SCRATCH, "the pointer at {at:#x}");
            assert!(kept, "the buffer");
            assert_eq!(
                spare_get(&mut rig, base, 2),
                [0xA5, 0xA5],
                "the scratch's base"
            );
        } else {
            println!("the pointer at {at:#x}: status {status}");
            assert_eq!(
                spare_get(&mut rig, base, 2),
                at.to_le_bytes(),
                "the scratch's base"
            );
        }
    }
}

#[test]
fn a_run_that_starts_before_the_proof_is_refused() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s") as usize;
    let table = mirror(&decode(&bytes).unwrap(), &bytes, n).unwrap();
    let mut seen = 0;
    for (g, row) in table.rows.iter().enumerate().take(table.rows.len() - 1) {
        if row.by & 0x8000 != 0 {
            continue;
        }
        let mut rig = walked(&bytes, n);
        assert_eq!(
            goal_call(&mut rig, goal_regs(g as u8, 0)).0,
            0,
            "goal {g} unpatched"
        );
        let mut rig = walked(&bytes, n);
        let (proof, begin) = (rig.label("PV_PROOF"), rig.label("PW_BEGIN"));
        let first = u16::from_le_bytes(spare_get(&mut rig, proof, 2).try_into().unwrap());
        let at = begin + 2 * g as u16;
        assert_eq!(
            spare_get(&mut rig, at, 2),
            row.begin.to_le_bytes(),
            "goal {g}"
        );
        spare_put(&mut rig, at, &(first - 1).to_le_bytes());
        assert_eq!(
            spare_get(&mut rig, at, 2),
            (first - 1).to_le_bytes(),
            "goal {g} patched"
        );
        let (status, kept) = goal_call(&mut rig, goal_regs(g as u8, 0));
        assert_eq!(status, STEP, "goal {g}");
        assert!(kept, "goal {g}: the buffer");
        seen += 1;
    }
    println!("{seen} replacement goals");
    assert!(seen >= 1, "a goal built by replacement");
}
