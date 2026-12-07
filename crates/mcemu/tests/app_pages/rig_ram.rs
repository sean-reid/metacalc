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

/// The sources of the Tree view's rigs and tests, with the number of RAM literals each names: one that names a RAM address would
/// have to name a block above, and a count that moves is a literal to place.
const UNIT: [(&str, &str, usize); 11] = [
    ("tree_rig.rs", include_str!("tree_rig.rs"), 0),
    ("tree_arrows.rs", include_str!("tree_arrows.rs"), 0),
    ("tree_keys.rs", include_str!("tree_keys.rs"), 0),
    ("tree_wake.rs", include_str!("tree_wake.rs"), 0),
    ("tree_sweep.rs", include_str!("tree_sweep.rs"), 0),
    ("tree_sweep_ship.rs", include_str!("tree_sweep_ship.rs"), 0),
    ("try_tree.rs", include_str!("try_tree.rs"), 0),
    ("try_tree_go.rs", include_str!("try_tree_go.rs"), 0),
    ("try_tree_cost.rs", include_str!("try_tree_cost.rs"), 0),
    (
        "try_tree_move_cost.rs",
        include_str!("try_tree_move_cost.rs"),
        0,
    ),
    ("try_key_cost.rs", include_str!("try_key_cost.rs"), 0),
];

/// The literals of `text` that are `0x` and four hex digits, in the RAM that user programs and the rigs share.
fn ram_literals(text: &str) -> Vec<u16> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    for at in 0..bytes.len().saturating_sub(5) {
        if &bytes[at..at + 2] != b"0x" {
            continue;
        }
        let digits = &text[at + 2..at + 6];
        let more = bytes.get(at + 6).is_some_and(u8::is_ascii_hexdigit);
        if digits.bytes().all(|b| b.is_ascii_hexdigit()) && !more {
            let value = u16::from_str_radix(digits, 16).expect("four hex digits");
            if (0x8000..0xC000).contains(&value) {
                out.push(value);
            }
        }
    }
    out
}

#[test]
fn the_tree_views_rigs_name_no_ram_the_blocks_do_not_hold() {
    assert_eq!(
        ram_literals("a 0x86EC b 0x4000 c 0xBFFF d 0xC000 e 0x8E400"),
        [0x86EC, 0xBFFF]
    );
    let held = |at: u16| {
        BLOCKS
            .iter()
            .any(|&(start, len)| (start..start + len).contains(&at))
    };
    assert!(!held(0x86EC), "saveSScreen is the OS's, not a rig block");
    for (file, text, known) in UNIT {
        assert!(text.lines().count() > 50, "{file} is read");
        let literals = ram_literals(text);
        assert_eq!(literals.len(), known, "{file}: the RAM literals it names");
        for at in literals {
            assert!(
                held(at),
                "{file} names {at:04X}, which no block of BLOCKS holds"
            );
        }
    }
}
