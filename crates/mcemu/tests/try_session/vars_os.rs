//! The OS calls the session leans on, called one at a time through the app's own routines on the
//! stub OS and on the reference OS 2.43 with the same asserts: where an entry's fields lie, what
//! _InsertMem and _DelMem move and what they leave alone, and what _MemChk answers.

use crate::app::In;
use crate::realos::BASE;
use crate::rig::*;
use crate::vars_rig::*;

/// Where a driver of four bytes runs from: above the call driver, below the call's stack.
const MEMCHK_AT: u16 = 0x8992;
const MEMCHK: [u8; 4] = [0xEF, 0xE5, 0x42, 0xC9];

fn bytes(c: &mut Caller, at: u16, n: usize) -> Vec<u8> {
    c.m().read_ram(at, n)
}

/// The pointers the OS keeps: FPS, OPS, pTemp and progPtr.
fn pointers(c: &mut Caller) -> [u16; 4] {
    [FPS, OPS, P_TEMP, PROG_PTR].map(|a| word(c, a))
}

/// The data pointer of each of the three variables the tests make, in order.
fn data_of(c: &mut Caller) -> [u16; 3] {
    ["AAAAAA", "BBBBBB", "CCCCCC"].map(|n| entry_of(c, n).3)
}

fn three(real: bool) -> Caller {
    let mut c = caller(real);
    for (name, size, fill) in [
        ("AAAAAA", 10, 0x11),
        ("BBBBBB", 20, 0x22),
        ("CCCCCC", 30, 0x33),
    ] {
        make(&mut c, name, size, fill);
    }
    c
}

fn insert(c: &mut Caller, at: u16, n: u16) -> Back {
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: at,
        hl: n,
    };
    entry_call(c, "ts_os_insert", input)
}

fn cut(c: &mut Caller, at: u16, n: u16) -> Back {
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: n,
        hl: at,
    };
    entry_call(c, "ts_os_cut", input)
}

fn entry_layout(real: bool) {
    let mut c = three(real);
    let (top, ty, name, data) = entry_of(&mut c, "BBBBBB");
    assert_eq!((ty, name.as_slice()), (APPVAR, &b"BBBBBB"[..]));
    let b = bytes(&mut c, top - 6, 7);
    println!(
        "{} OS: the entry of BBBBBB, E-6 to E: {b:02X?}",
        os_name(real)
    );
    assert_eq!(b[6], APPVAR, "the type is at E");
    assert_eq!(b[5], 0, "T2 at E-1");
    assert_eq!(b[4], 0, "the version at E-2");
    assert_eq!(
        u16::from_le_bytes([b[3], b[2]]),
        data,
        "the data pointer, low byte at E-3 and high byte at E-4"
    );
    assert_eq!(b[1], 0, "the page at E-5");
    assert_eq!(b[0], 6, "the name length at E-6");
    assert_eq!(
        bytes(&mut c, top - 12, 6),
        b"BBBBBB".iter().rev().copied().collect::<Vec<_>>(),
        "the name from E-7 downward, first character highest"
    );
    assert_eq!(
        c.m().read_ram(data, 4),
        [20, 0, 0x22, 0x22],
        "the pointer names the size word"
    );
}

fn insert_opens_a_gap(real: bool) {
    let mut c = three(real);
    let before = snapshot(&mut c);
    let ptrs = pointers(&mut c);
    let [a, b, cc] = data_of(&mut c);
    // At the end of A's data, which is B's size word and so B's own pointer.
    let at = a + 2 + 10;
    assert_eq!(at, b, "the gap opens exactly at B's data pointer");
    let old = bytes(&mut c, at, 5);
    let back = insert(&mut c, at, 5);
    assert_eq!(back.regs.iy, 0x89F0, "IY is kept");
    let after = pointers(&mut c);
    assert_eq!(
        (after[0], after[1], after[2], after[3]),
        (ptrs[0] + 5, ptrs[1], ptrs[2], ptrs[3]),
        "only the end of the heap moves"
    );
    assert_eq!(free(&mut c), before.free - 5);
    assert_eq!(
        data_of(&mut c),
        [a, b + 5, cc + 5],
        "A stays, B and C move up 5"
    );
    if real {
        assert_eq!(bytes(&mut c, at, 5), old, "the gap holds what was there");
    } else {
        assert_eq!(bytes(&mut c, at, 5), [0xA5; 5], "the stub fills the gap");
    }
    assert_eq!(
        bytes(&mut c, b + 5, 22),
        [vec![20, 0], vec![0x22; 20]].concat(),
        "B moved whole"
    );
    assert_eq!(
        bytes(&mut c, cc + 5, 32),
        [vec![30, 0], vec![0x33; 30]].concat(),
        "and so did C"
    );
    assert_eq!(bytes(&mut c, a, 12), [vec![10, 0], vec![0x11; 10]].concat());
    cut(&mut c, at, 5);
    assert_eq!(snapshot(&mut c), before, "the cut puts the variables back");
    assert_eq!(pointers(&mut c), ptrs);
    assert_eq!(data_of(&mut c), [a, b, cc]);
}

fn insert_inside_and_at_the_end(real: bool) {
    let mut c = three(real);
    let before = snapshot(&mut c);
    let ptrs = pointers(&mut c);
    let [a, b, cc] = data_of(&mut c);
    insert(&mut c, a + 2 + 4, 7);
    assert_eq!(
        data_of(&mut c),
        [a, b + 7, cc + 7],
        "inside A's data, A's pointer stays"
    );
    assert_eq!(
        bytes(&mut c, a, 2),
        [10, 0],
        "and the OS leaves A's size word alone"
    );
    cut(&mut c, a + 2 + 4, 7);
    assert_eq!(snapshot(&mut c), before);
    let end = ptrs[0];
    insert(&mut c, end, 9);
    assert_eq!(
        (data_of(&mut c), word(&mut c, FPS), free(&mut c)),
        ([a, b, cc], end + 9, before.free - 9),
        "at the end of the heap nothing moves"
    );
    cut(&mut c, end, 9);
    assert_eq!(snapshot(&mut c), before);
    assert_eq!(pointers(&mut c), ptrs);
}

fn cut_at_the_tail(real: bool) {
    let mut c = three(real);
    let before = snapshot(&mut c);
    let [a, b, cc] = data_of(&mut c);
    let back = cut(&mut c, a + 2 + 5, 5);
    assert_eq!(back.regs.iy, 0x89F0, "IY is kept");
    assert_eq!(data_of(&mut c), [a, b - 5, cc - 5]);
    assert_eq!(free(&mut c), before.free + 5);
    assert_eq!(
        bytes(&mut c, b - 5, 22),
        [vec![20, 0], vec![0x22; 20]].concat(),
        "B moved down whole"
    );
    assert_eq!(
        bytes(&mut c, a, 7),
        [vec![10, 0], vec![0x11; 5]].concat(),
        "A's first five bytes stay; its size word is the caller's to fix"
    );
}

fn mem_chk_answers(real: bool) {
    for left in [None, Some(3), Some(2), Some(1), Some(0)] {
        let mut c = three(real);
        if let Some(n) = left {
            leave_free(&mut c, n);
        }
        c.m().load_ram(MEMCHK_AT, &MEMCHK);
        let input = In {
            a: 0xA5,
            f: 0xFF,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
        };
        let back = c.call_at(BASE, MEMCHK_AT, "_MemChk", input, 0x1111, false, false);
        let free = free(&mut c);
        assert!(
            left.map_or(free > 3, |n| free == n),
            "the free bytes asked for"
        );
        println!(
            "{} OS, free {free}: af {:04X} bc {:04X} de {:04X} hl {:04X}",
            os_name(real),
            back.regs.af,
            back.regs.bc,
            back.regs.de,
            back.regs.hl
        );
        assert_eq!(usize::from(back.regs.hl), free, "HL is the free bytes");
        assert_eq!(back.regs.bc, word(&mut c, FPS), "BC is the end of the heap");
        assert_eq!(back.regs.de, 0x5678, "DE is kept");
        assert_eq!(back.regs.af >> 8, 0xA5, "A is kept");
        assert_eq!(
            back.regs.af & 1,
            u16::from(free == 0),
            "carry says no memory"
        );
        assert_eq!(back.regs.iy, 0x89F0, "IY is kept");
    }
}

twin!(
    an_entry_is_laid_out_as_the_reference_os_lays_it_out,
    on_the_reference_os_an_entry_is_laid_out_as_the_os_lays_it_out,
    entry_layout
);
twin!(
    an_insert_opens_a_gap_and_moves_what_lies_above_it,
    on_the_reference_os_an_insert_opens_a_gap_and_moves_what_lies_above_it,
    insert_opens_a_gap
);
twin!(
    an_insert_inside_a_variable_or_at_the_heap_end,
    on_the_reference_os_an_insert_inside_a_variable_or_at_the_heap_end,
    insert_inside_and_at_the_end
);
twin!(
    a_cut_at_the_tail_of_a_variable_moves_the_ones_above_it_down,
    on_the_reference_os_a_cut_at_the_tail_of_a_variable_moves_the_ones_above_it_down,
    cut_at_the_tail
);
twin!(
    mem_chk_answers_the_free_bytes_and_the_end_of_the_heap,
    on_the_reference_os_mem_chk_answers_the_free_bytes_and_the_end_of_the_heap,
    mem_chk_answers
);
