//! The RAM each rig of this target puts counters, hooks and call drivers in: no two share an address. The shell rig's
//! hook block and the 69 bytes of saveSScreen the drivers and stacks of the OS calls and the forced draw use lie below
//! bank B and above the screens' variables.

use crate::checking_real_exit::{KEY_WAIT_COUNTER, KEY_WAIT_HOOK};
use crate::checkrig::RIG_RAM;
use crate::frame_rig::CALL_RAM;
use crate::idlerig_script::{END, IDLE};
use crate::list_rig::{COUNTERS, FAIL_COUNTERS, FAIL_HOOKS, HOOKS};
use crate::proof_rig::{GATE, GATE_COUNT};
use crate::shellrig::HOOK_BLOCK;

/// Start and length of each block.
const BLOCKS: [(u16, u16); 10] = [
    RIG_RAM,
    (COUNTERS, 10),
    (HOOKS, 5 * 0x10),
    (FAIL_COUNTERS, 4 * 2),
    (FAIL_HOOKS, 4 * 0x20),
    (KEY_WAIT_COUNTER, KEY_WAIT_HOOK - KEY_WAIT_COUNTER + 0x10),
    (IDLE, END - IDLE),
    (GATE, GATE_COUNT - GATE + 1),
    HOOK_BLOCK,
    CALL_RAM,
];

const fn disjoint(blocks: &[(u16, u16)]) -> bool {
    let mut i = 0;
    while i < blocks.len() {
        let mut j = i + 1;
        while j < blocks.len() {
            let (a, b) = (blocks[i], blocks[j]);
            if a.0 < b.0 + b.1 && b.0 < a.0 + a.1 {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

const _: () = assert!(disjoint(&BLOCKS), "two rigs share RAM");

#[test]
fn the_rigs_ram_blocks_are_in_bank_b_and_do_not_overlap() {
    assert!(disjoint(&BLOCKS));
    assert!(
        !disjoint(&[(0xBC00, 0x90), (0xBC40, 10)]),
        "the check can fail"
    );
    for (at, len) in BLOCKS {
        assert!(
            at >= 0x8000 && u32::from(at) + u32::from(len) <= 0xC000,
            "{at:04X}"
        );
    }
}
