//! The stub's free memory holds A5h: the heap at boot and after a RAM clear, the gap an insert or a
//! grow opens, and the bytes a delete, a cut or an archive frees. The bytes beside each are as
//! they were.

use mcemu::{Machine, STUB_ROM, Stop};

const HEAP_START: u16 = 0x9D95;
const VAT_TOP: u16 = 0xFE66;
const FILL: u8 = 0xA5;
const MARK: u8 = 0x3C;
const SPARE_MARK: u8 = 0x5E;
const VS_CELLS: u16 = 0x8200;
const ENTRY: u16 = 0x9000;
const LIMIT: u32 = 5_000_000;
const INSERT_MEM: u16 = 0x42F7;
const DEL_MEM: u16 = 0x4357;
const FPS: u16 = 0x9824;
const APPVAR: u8 = 0x15;
const HEAP_LEN: usize = (VAT_TOP as usize) + 1 - (HEAP_START as usize);

/// T-states of the bcalls below on the stub's code alone, 5 bytes at the second variable's pointer.
const INSERT_COST: u32 = 4_445;
const DELETE_COST: u32 = 4_300;
/// The CPU clock a boot ends on.
const BOOT_CLOCK: u32 = 220;

fn machine() -> Machine {
    Machine::new(STUB_ROM).expect("stub ROM boots")
}

/// Calls a stub service with HL and DE set, and returns the T-states of the whole run.
fn service(m: &mut Machine, svc: u16, hl: u16, de: u16) -> u32 {
    let [h0, h1] = hl.to_le_bytes();
    let [d0, d1] = de.to_le_bytes();
    let [s0, s1] = svc.to_le_bytes();
    m.load_ram(ENTRY, &[0x21, h0, h1, 0x11, d0, d1, 0xEF, s0, s1, 0x76]);
    let run = m.run(ENTRY, LIMIT);
    assert_eq!(run.stop, Stop::Halted, "the call ends in its HALT");
    run.tstates
}

fn insert(m: &mut Machine, at: u16, n: u16) -> u32 {
    service(m, INSERT_MEM, n, at)
}

fn cut(m: &mut Machine, at: u16, n: u16) -> u32 {
    service(m, DEL_MEM, at, n)
}

/// A, B and C of 10, 20 and 30 bytes holding 11h, 22h and 33h, with every free byte up to the
/// symbol table marked.
struct Scene {
    m: Machine,
    ptr: [u16; 3],
    end: u16,
    low: u16,
}

fn scene() -> Scene {
    let mut m = machine();
    for (name, len, byte) in [("A", 10, 0x11), ("B", 20, 0x22), ("C", 30, 0x33)] {
        m.create_var(name, &vec![byte; len]).expect("room");
    }
    let ptr = ["A", "B", "C"].map(|n| m.read_var(n).expect("exists").pointer);
    let end = m.heap_end();
    let low = end + u16::try_from(m.free_ram()).unwrap();
    m.load_ram(end, &vec![MARK; usize::from(low - end)]);
    assert_eq!(ptr, [HEAP_START, HEAP_START + 12, HEAP_START + 34]);
    assert_eq!(end, HEAP_START + 66);
    Scene { m, ptr, end, low }
}

/// The variables' names and data, in creation order.
fn contents(m: &mut Machine) -> Vec<(String, Vec<u8>)> {
    m.var_list()
        .into_iter()
        .map(|(_, name, var)| (name, var.data))
        .collect()
}

fn expected() -> Vec<(String, Vec<u8>)> {
    [("A", 10, 0x11), ("B", 20, 0x22), ("C", 30, 0x33)]
        .map(|(n, len, b)| (n.to_string(), vec![b; len]))
        .to_vec()
}

fn pointers(m: &mut Machine) -> Vec<u16> {
    m.var_list().iter().map(|v| v.2.pointer).collect()
}

fn byte(m: &mut Machine, at: u16) -> u8 {
    m.read_ram(at, 1)[0]
}

/// The n bytes at `at` are the fill, first and last, the byte below is `below` and the byte above
/// is `above`.
#[track_caller]
fn assert_gap(m: &mut Machine, at: u16, n: u16, below: u8, above: u8) {
    assert_eq!(byte(m, at - 1), below, "the byte below the gap");
    assert_eq!(byte(m, at), FILL, "the gap's first byte");
    assert_eq!(byte(m, at + n - 1), FILL, "the gap's last byte");
    assert_eq!(m.read_ram(at, usize::from(n)), vec![FILL; usize::from(n)]);
    assert_eq!(byte(m, at + n), above, "the byte above the gap");
}

/// Every byte from `from` up to the symbol table is still the marker.
#[track_caller]
fn assert_marked(m: &mut Machine, from: u16, low: u16) {
    let n = usize::from(low - from);
    assert!(n > 100, "a long stretch of free heap");
    assert_eq!(m.read_ram(from, n), vec![MARK; n], "free heap past the end");
}

#[test]
fn the_whole_free_heap_is_the_fill_at_boot_and_nothing_beside_it() {
    let mut m = machine();
    assert_eq!(m.read_ram(HEAP_START, HEAP_LEN), vec![FILL; HEAP_LEN]);
    assert_eq!(byte(&mut m, HEAP_START - 1), 0, "the byte below the heap");
    assert_eq!(byte(&mut m, VAT_TOP + 1), 0, "the byte above the heap");
}

#[test]
fn the_whole_free_heap_is_the_fill_after_a_ram_clear_and_nothing_beside_it() {
    let mut m = machine();
    m.create_var("KEEP", &[7; 40]).unwrap();
    m.ram_page(0).fill(0x11);
    m.ram_page(1).fill(0x22);
    m.clear_ram();
    assert_eq!(m.read_ram(HEAP_START, HEAP_LEN), vec![FILL; HEAP_LEN]);
    assert_eq!(m.read_ram(0x8000, 0x1D95), vec![0; 0x1D95], "RAM below");
    assert_eq!(m.read_ram(VAT_TOP + 1, 0x199), vec![0; 0x199], "RAM above");
    assert_eq!(m.free_ram(), HEAP_LEN, "the whole heap is free");
}

#[test]
fn a_ram_clear_fills_the_heap_whatever_banks_are_mapped() {
    let mut m = machine();
    m.ram_page(0).fill(MARK);
    m.ram_page(1).fill(MARK);
    m.ram_page(3).fill(SPARE_MARK);
    let (port5, port7) = (m.in_port(5), m.in_port(7));
    m.out_port(5, 3);
    m.out_port(7, 0x82);
    assert_eq!(
        m.read_ram(HEAP_START, 1),
        [SPARE_MARK],
        "bank B shows the spare page"
    );
    assert_eq!(
        m.read_ram(0xC000, 1),
        [SPARE_MARK],
        "bank C shows the spare page"
    );
    m.clear_ram();
    assert!(
        m.ram_page(3).iter().all(|&b| b == SPARE_MARK),
        "the mapped page is as it was"
    );
    m.out_port(5, port5);
    m.out_port(7, port7);
    assert_eq!(m.read_ram(HEAP_START, HEAP_LEN), vec![FILL; HEAP_LEN]);
    assert_eq!(m.read_ram(0x8000, 0x1D95), vec![0; 0x1D95], "RAM below");
    assert_eq!(m.read_ram(VAT_TOP + 1, 0x199), vec![0; 0x199], "RAM above");
    let split = usize::from(HEAP_START) - 0x8000;
    assert!(
        m.ram_page(1)[split..].iter().all(|&b| b == FILL),
        "page 1 holds the heap's start"
    );
    assert!(
        m.ram_page(0)[..0x3E67].iter().all(|&b| b == FILL),
        "page 0 holds the heap's end"
    );
}

/// The heap's bytes, the stub's heap end, symbol table bottom, reserve and archive cells, and the
/// OS's FPS, OPS, temp and program pointers, to compare across a call that must change nothing.
fn state(m: &mut Machine) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    (
        m.read_ram(HEAP_START, HEAP_LEN),
        m.read_ram(VS_CELLS, 8),
        m.read_ram(FPS, 12),
    )
}

#[track_caller]
fn assert_same(m: &mut Machine, before: &(Vec<u8>, Vec<u8>, Vec<u8>)) {
    let after = state(m);
    let first = before.0.iter().zip(&after.0).position(|(a, b)| a != b);
    assert_eq!(
        first, None,
        "a heap byte changed, offset from {HEAP_START:04X}"
    );
    assert_eq!(after.1, before.1, "the stub's cells");
    assert_eq!(after.2, before.2, "the OS's pointers");
}

/// An insert and a cut of 5 bytes, then every free byte marked again, so the stub's length words
/// hold 5 and a fill that read them would write A5h.
fn used_scene() -> Scene {
    let mut s = scene();
    insert(&mut s.m, s.ptr[1], 5);
    cut(&mut s.m, s.ptr[1], 5);
    assert_eq!(s.m.heap_end(), s.end, "the heap is as it was");
    s.m.load_ram(s.ptr[0], &vec![MARK; usize::from(s.low - s.ptr[0])]);
    s
}

#[test]
fn an_insert_of_zero_bytes_changes_no_byte() {
    let mut s = used_scene();
    let before = state(&mut s.m);
    assert_eq!(before.0[0], MARK, "the heap holds the marker");
    insert(&mut s.m, s.ptr[1], 0);
    assert_same(&mut s.m, &before);
}

#[test]
fn a_cut_of_zero_bytes_changes_no_byte() {
    let mut s = used_scene();
    let before = state(&mut s.m);
    assert_eq!(before.0[0], MARK, "the heap holds the marker");
    cut(&mut s.m, s.ptr[1], 0);
    assert_same(&mut s.m, &before);
}

#[test]
fn an_insert_in_the_middle_of_the_heap_opens_a_gap_of_the_fill() {
    let mut s = scene();
    insert(&mut s.m, s.ptr[1], 5);
    assert_gap(&mut s.m, s.ptr[1], 5, 0x11, 20);
    assert_eq!(contents(&mut s.m), expected(), "no variable's data changed");
    let [a, b, c] = s.ptr;
    assert_eq!(pointers(&mut s.m), [a, b + 5, c + 5], "B and C moved up 5");
    assert_marked(&mut s.m, s.end + 5, s.low);
}

#[test]
fn an_insert_inside_a_variables_data_opens_a_gap_of_the_fill() {
    let mut s = scene();
    let at = s.ptr[1] + 2 + 7;
    insert(&mut s.m, at, 9);
    assert_gap(&mut s.m, at, 9, 0x22, 0x22);
    assert_marked(&mut s.m, s.end + 9, s.low);
    assert_eq!(byte(&mut s.m, s.end + 8), 0x33, "C's last byte moved up");
}

#[test]
fn an_insert_at_the_end_of_the_heap_opens_a_gap_of_the_fill() {
    let mut s = scene();
    insert(&mut s.m, s.end, 7);
    assert_gap(&mut s.m, s.end, 7, 0x33, MARK);
    assert_eq!(contents(&mut s.m), expected(), "no variable's data changed");
    assert_marked(&mut s.m, s.end + 7, s.low);
}

#[test]
fn a_grow_in_the_middle_opens_a_gap_of_the_fill_in_the_variable() {
    let mut s = scene();
    s.m.grow_var(APPVAR, "B", 6);
    let at = s.ptr[1] + 2 + 20;
    assert_gap(&mut s.m, at, 6, 0x22, 30);
    let got = contents(&mut s.m);
    assert_eq!(got[0], expected()[0]);
    assert_eq!(got[1].1, [vec![0x22; 20], vec![FILL; 6]].concat());
    assert_eq!(got[2], expected()[2]);
    assert_marked(&mut s.m, s.end + 6, s.low);
}

#[test]
fn a_grow_of_the_last_variable_opens_a_gap_of_the_fill_at_the_heap_end() {
    let mut s = scene();
    s.m.grow_var(APPVAR, "C", 7);
    assert_gap(&mut s.m, s.end, 7, 0x33, MARK);
    let got = contents(&mut s.m);
    assert_eq!(got[2].1, [vec![0x33; 30], vec![FILL; 7]].concat());
    assert_eq!(got[..2], expected()[..2]);
    assert_marked(&mut s.m, s.end + 7, s.low);
}

/// What a delete of a variable of `freed` bytes leaves: the freed bytes are the fill, the byte
/// below them is `below`, the first byte past the old end is as it was, and the rest of the
/// variables are as they were.
#[track_caller]
fn assert_freed(s: &mut Scene, freed: u16, below: u8, kept: &[&str]) {
    let end = s.m.heap_end();
    assert_eq!(
        end,
        s.end - freed,
        "the heap end fell by the variable's bytes"
    );
    assert_eq!(byte(&mut s.m, end - 1), below, "the byte below the new end");
    assert_eq!(byte(&mut s.m, end), FILL, "the first freed byte");
    assert_eq!(byte(&mut s.m, s.end - 1), FILL, "the last freed byte");
    assert_eq!(
        s.m.read_ram(end, usize::from(freed)),
        vec![FILL; usize::from(freed)]
    );
    assert_eq!(byte(&mut s.m, s.end), MARK, "the byte past the old end");
    assert_marked(&mut s.m, s.end, s.low);
    let want: Vec<_> = expected()
        .into_iter()
        .filter(|(n, _)| kept.contains(&n.as_str()))
        .collect();
    assert_eq!(
        contents(&mut s.m),
        want,
        "the other variables are as they were"
    );
}

#[test]
fn deleting_the_first_variable_fills_the_freed_bytes_and_not_the_table() {
    let mut s = scene();
    assert!(s.m.delete_var("A"));
    assert_freed(&mut s, 12, 0x33, &["B", "C"]);
    assert_ne!(
        s.m.read_ram(s.low, 8),
        vec![FILL; 8],
        "the table's freed bytes"
    );
}

#[test]
fn deleting_a_middle_variable_fills_the_freed_bytes() {
    let mut s = scene();
    assert!(s.m.delete_var("B"));
    assert_freed(&mut s, 22, 0x33, &["A", "C"]);
}

#[test]
fn deleting_the_last_variable_fills_the_freed_bytes() {
    let mut s = scene();
    assert!(s.m.delete_var("C"));
    assert_freed(&mut s, 32, 0x22, &["A", "B"]);
}

#[test]
fn archiving_a_variable_fills_the_bytes_it_frees() {
    let mut s = scene();
    s.m.archive_var("B");
    let end = s.m.heap_end();
    assert_eq!(end, s.end - 22);
    assert_eq!(byte(&mut s.m, end - 1), 0x33);
    assert_eq!(s.m.read_ram(end, 22), vec![FILL; 22]);
    assert_eq!(byte(&mut s.m, s.end), MARK);
    assert_marked(&mut s.m, s.end, s.low);
    let b = s.m.read_var("B").expect("B is archived");
    assert!(b.archived);
    assert_eq!(b.data, vec![0x22; 20], "the archive holds B's bytes");
}

#[test]
fn a_cut_in_the_middle_fills_the_freed_bytes_at_the_end() {
    let mut s = scene();
    cut(&mut s.m, s.ptr[1] + 2 + 10, 6);
    let end = s.end - 6;
    assert_eq!(byte(&mut s.m, end - 1), 0x33, "C's last byte moved down");
    assert_eq!(s.m.read_ram(end, 6), vec![FILL; 6]);
    assert_eq!(byte(&mut s.m, s.end), MARK);
    assert_marked(&mut s.m, s.end, s.low);
    assert_eq!(pointers(&mut s.m)[2], s.ptr[2] - 6, "C moved down 6");
}

#[test]
fn a_cut_at_the_end_of_the_heap_fills_what_it_frees() {
    let mut s = scene();
    cut(&mut s.m, s.end - 8, 8);
    let end = s.end - 8;
    assert_eq!(byte(&mut s.m, end - 1), 0x33, "live data below the end");
    assert_eq!(s.m.read_ram(end, 8), vec![FILL; 8]);
    assert_eq!(byte(&mut s.m, s.end), MARK);
    assert_marked(&mut s.m, s.end, s.low);
}

#[test]
fn the_fill_survives_a_snapshot_and_a_restore() {
    let mut s = scene();
    let snap = s.m.snapshot();
    insert(&mut s.m, s.ptr[1], 5);
    assert_gap(&mut s.m, s.ptr[1], 5, 0x11, 20);
    s.m.restore(&snap);
    assert_eq!(s.m.heap_end(), s.end, "the insert is undone");
    assert_ne!(s.m.read_ram(s.ptr[2], 5), vec![FILL; 5]);
    insert(&mut s.m, s.ptr[2], 3);
    assert_gap(&mut s.m, s.ptr[2], 3, 0x22, 30);
    assert!(s.m.delete_var("A"));
    assert_eq!(s.m.read_ram(s.end + 3 - 12, 12), vec![FILL; 12]);
    let again = s.m.snapshot();
    s.m.restore(&snap);
    s.m.restore(&again);
    insert(&mut s.m, s.ptr[0], 4);
    assert_eq!(s.m.read_ram(s.ptr[0], 4), vec![FILL; 4]);
}

#[test]
fn an_insert_and_a_delete_cost_what_the_stubs_code_alone_costs() {
    let mut s = scene();
    let boot = machine().clock();
    let inserted = insert(&mut s.m, s.ptr[1], 5);
    let filled = s.m.read_ram(s.ptr[1], 5);
    let deleted = cut(&mut s.m, s.ptr[1], 5);
    let freed = s.m.read_ram(s.end, 5);
    println!("boot {boot}, insert {inserted}, delete {deleted} T-states");
    assert_eq!(filled, vec![FILL; 5], "the insert's gap was filled");
    assert_eq!(freed, vec![FILL; 5], "the cut's freed bytes were filled");
    assert_eq!(boot, BOOT_CLOCK, "a boot");
    assert_eq!(inserted, INSERT_COST, "an insert");
    assert_eq!(deleted, DELETE_COST, "a delete");
}

/// Calls a stub service on a machine that booted the stub image as an OS, where nothing stops
/// at a HALT: the call ends in a jump to itself, which the run's limit cuts.
fn os_service(m: &mut Machine, svc: u16, hl: u16, de: u16) {
    let [h0, h1] = hl.to_le_bytes();
    let [d0, d1] = de.to_le_bytes();
    let [s0, s1] = svc.to_le_bytes();
    m.load_ram(
        ENTRY,
        &[0x21, h0, h1, 0x11, d0, d1, 0xEF, s0, s1, 0x18, 0xFE],
    );
    let mut regs = m.regs();
    regs.sp = 0xFFFF;
    m.set_regs(&regs);
    assert_eq!(m.run(ENTRY, 200_000).stop, Stop::Limit);
}

#[test]
fn a_machine_that_boots_an_os_image_has_no_fill_and_no_hook() {
    let mut m = Machine::new_os(STUB_ROM).expect("the stub image boots as an OS");
    m.run_time(50_000);
    let boot = m.read_ram(HEAP_START, HEAP_LEN);
    assert!(!boot.contains(&FILL), "no fill at reset");
    m.load_ram(HEAP_START, &[MARK; 16]);
    os_service(&mut m, INSERT_MEM, 5, HEAP_START);
    let end = m.read_ram(FPS, 2);
    assert_eq!(
        u16::from_le_bytes([end[0], end[1]]),
        HEAP_START + 5,
        "the insert ran"
    );
    assert_eq!(
        m.read_ram(HEAP_START, 16),
        vec![MARK; 16],
        "the gap is as it was"
    );
    os_service(&mut m, DEL_MEM, HEAP_START, 5);
    let end = m.read_ram(FPS, 2);
    assert_eq!(
        u16::from_le_bytes([end[0], end[1]]),
        HEAP_START,
        "the cut ran"
    );
    assert_eq!(
        m.read_ram(HEAP_START, 16),
        vec![MARK; 16],
        "the freed bytes are as they were"
    );
    m.clear_ram();
    assert_eq!(m.read_ram(HEAP_START, HEAP_LEN), vec![0; HEAP_LEN]);
}
