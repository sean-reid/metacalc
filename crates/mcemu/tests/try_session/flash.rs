//! The OS's flash copy through ts_os_flash on both OSes: what it reads of an archived variable's entry, where it ends, and
//! what it does across the end of a page.

use crate::app::In;
use crate::os_rig::*;
use crate::rig::*;
use crate::vars_rig::*;

const DEST: u16 = 0x9340;

fn proof_bytes() -> Vec<u8> {
    (0..100).map(|i| 0xA0 + (i % 64) as u8).collect()
}

/// Copies `count` bytes from `at` on `page` to DEST with the buffer marked, interrupts on or off.
fn copy(c: &mut Caller, page: u8, at: u16, count: u16, ei: bool) -> Back {
    c.m().load_ram(DEST, &[0xC3; 40]);
    let input = In {
        a: page,
        f: 0xFF,
        bc: count,
        de: DEST,
        hl: at,
    };
    c.call(crate::realos::BASE, "ts_os_flash", input, 0x1111, ei, false)
}

fn the_copy_reads_the_size_word_and_the_data_of_an_archived_variable_and_says_where_it_ended(
    real: bool,
) {
    let mut c = caller(real);
    let bytes = proof_bytes();
    make(&mut c, "MP0A3F", bytes.len(), 0);
    let at = entry_of(&mut c, "MP0A3F").3;
    c.m().load_ram(at + 2, &bytes);
    archive(&mut c, real, "MP0A3F");
    set_name(&mut c, "MP0A3F");
    let found = entry_call(&mut c, "ts_os_find", In::default());
    let (page, de, len) = (
        (found.regs.bc >> 8) as u8,
        found.regs.de,
        found.regs.bc & 0xFF,
    );
    assert_ne!(page, 0, "archived");
    let size_word = de + 10 + len;
    for ei in [false, true] {
        let back = copy(&mut c, page, size_word, 18, ei);
        assert_eq!(back.regs.af & 1, 0, "carry clear");
        assert_eq!(back.regs.bc, 0, "BC is 0");
        assert_eq!(back.regs.de, DEST + 18, "DE is past the bytes written");
        assert_eq!(back.regs.hl, size_word + 18, "HL is past the bytes read");
        println!("interrupts at the call {ei}, after {}", back.regs.iff1 != 0);
        assert_eq!(back.regs.iff1 != 0, ei, "interrupts as the caller had them");
        let got = c.m().read_ram(DEST, 40);
        assert_eq!(&got[..2], &[100, 0], "the size word");
        assert_eq!(&got[2..18], &bytes[..16], "the first 16 data bytes");
        assert!(got[18..].iter().all(|&b| b == 0xC3), "nothing past the 18");
    }
}

/// An entry whose size word lies at each of the addresses around the end of its page, the 18 bytes copied from there.
fn the_copy_runs_on_to_the_next_page_wherever_the_entry_crosses(real: bool) {
    for size_word in [0x7FF6u16, 0x7FFD, 0x7FFE, 0x7FFF, 0x8000, 0x8004] {
        let mut c = caller(real);
        let bytes = proof_bytes();
        let (page, de) = archive_straddling(&mut c, real, "MP0A3F", &bytes, size_word);
        let (page, at) = if size_word >= 0x8000 {
            (page + 1, size_word - 0x4000)
        } else {
            (page, size_word)
        };
        if size_word == 0x7FF6 {
            for (n, ends) in [(9u16, 0x7FFFu16), (10, 0x8000), (11, 0x4001)] {
                let back = copy(&mut c, page, at, n, false);
                assert_eq!(back.regs.hl, ends, "HL after {n} bytes from 7FF6");
            }
        }
        let back = copy(&mut c, page, at, 18, false);
        let got = c.m().read_ram(DEST, 40);
        assert_eq!(
            &got[..2],
            &[100, 0],
            "the size word at {size_word:04X} (entry at {de:04X})"
        );
        assert_eq!(
            &got[2..18],
            &bytes[..16],
            "the data after the size word at {size_word:04X}"
        );
        assert!(got[18..].iter().all(|&b| b == 0xC3), "nothing past the 18");
        assert_eq!(back.regs.de, DEST + 18);
        let ends = u32::from(at) + 18;
        let want = if ends > 0x8000 { ends - 0x4000 } else { ends };
        println!(
            "size word at {size_word:04X}: HL after {:04X}",
            back.regs.hl
        );
        assert_eq!(
            u32::from(back.regs.hl),
            want,
            "HL after the copy from {size_word:04X}"
        );
    }
}

twin!(
    the_copy_reads_an_archived_entry_on_the_stub,
    on_the_reference_os_the_copy_reads_an_archived_entry,
    the_copy_reads_the_size_word_and_the_data_of_an_archived_variable_and_says_where_it_ended
);
twin!(
    the_copy_runs_on_to_the_next_page_on_the_stub,
    on_the_reference_os_the_copy_runs_on_to_the_next_page,
    the_copy_runs_on_to_the_next_page_wherever_the_entry_crosses
);
