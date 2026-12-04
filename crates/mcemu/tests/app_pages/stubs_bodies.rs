//! The kernel's entries on the app's page 3 and the bodies they load are the bytes the same
//! sources assemble to at that origin, for the routines the check job calls and for the one the
//! entry page calls. Equal bytes show placement; the routine is the same source in both.

use crate::app::*;
use crate::realos::BASE;
use crate::stubs::{JOB_PLACED, ROUTINE_BYTES};

/// The kernel routines the check job calls, and kernel_reset, which the entry page calls too.
const ENTRIES: [&str; 6] = [
    "kernel_reset",
    "kernel_init",
    "kernel_crc_begin",
    "kernel_crc_chunk",
    "kernel_verify",
    "kernel_refs",
];

/// An entry starts with `ld ix, body`; the body it names holds the routine.
#[test]
fn every_kernel_entry_the_job_calls_loads_a_body_that_is_the_image_assembled_alone() {
    let built = with_library();
    let pages = mcemu::decode_app(&built.file).unwrap();
    let page = |n: u8| &pages[usize::from(BASE - n)];
    for entry in ENTRIES {
        let at = usize::from(built.label(entry) - 0x4000);
        let name = entry.replacen("kernel_", "", 1) + "_body";
        let body = built.label(&name);
        let [b0, b1] = body.to_le_bytes();
        assert_eq!(
            page(KERNEL_PAGE)[at..at + 4],
            [0xDD, 0x21, b0, b1],
            "{entry} loads {name}"
        );
        assert_eq!(
            JOB_PLACED[at..at + ROUTINE_BYTES],
            page(KERNEL_PAGE)[at..at + ROUTINE_BYTES],
            "{entry} on the kernel page is the bytes of the image assembled alone"
        );
        let from = usize::from(body - 0x4000);
        let own = &JOB_PLACED[from..from + ROUTINE_BYTES];
        assert_ne!(own, [0; ROUTINE_BYTES], "{name} has code in the image");
        assert_eq!(
            &page(KERNEL_PAGE)[from..from + ROUTINE_BYTES],
            own,
            "{name} on the kernel page is the bytes of the image assembled alone"
        );
        assert_ne!(
            &page(DATA_PAGE)[from..from + ROUTINE_BYTES],
            own,
            "{name}'s address on the data page is other code"
        );
    }
}
