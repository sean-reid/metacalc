use crate::isolation::{Allowed, pattern, prime, stray};
use crate::scan::*;
use crate::scanlib::*;
use crate::secrig::ST_NONE;
use crate::support::*;
use crate::treelibs::{axioms, variables};

const NO_TREES: &str = "$c wff |- ( ) -> $.\n$v p q $.\nwp $f wff p $.\nwq $f wff q $.\nax-a $a |- ( p -> q ) $.\nax-b $a |- p $.\n";
const TABLE: u16 = 0xA810;
const PACKED: u16 = 0xA8A0;
const LOW_TABLE: u16 = 0x9010;
const LOW_PACKED: u16 = 0x90A0;
const MARK: u8 = 0xA5;

fn rig_over(bytes: &[u8]) -> Rig {
    let mut rig = Rig::with_library(bytes);
    rig.m.out_port(5, 0);
    prime(&mut rig);
    rig.open_ok();
    rig
}

fn arities_of(bytes: &[u8]) -> Vec<u8> {
    let lib = decoded(bytes);
    lib.sections
        .unwrap()
        .trees
        .unwrap()
        .syntax
        .iter()
        .map(|s| s.arity as u8)
        .collect()
}

/// One call of lib_pack with the destination filled with a marker; the status and the 66 bytes
/// around the destination afterwards (one before, 64, one after).
fn pack_call(rig: &mut Rig, table: &[u8], regs: Option<Regs>) -> (Out, Vec<u8>) {
    pack_call_at(rig, table, regs, (TABLE, PACKED))
}

/// `pack_call` with the table and the destination at `at`.
fn pack_call_at(
    rig: &mut Rig,
    table: &[u8],
    regs: Option<Regs>,
    (table_at, packed_at): (u16, u16),
) -> (Out, Vec<u8>) {
    let mut full = table.to_vec();
    full.resize(128, 0xEE);
    rig.poke(table_at, &full);
    rig.poke(packed_at - 1, &[MARK; 66]);
    let regs = regs.unwrap_or(Regs {
        a: 0xA5,
        bc: 0x1234,
        de: packed_at,
        hl: table_at,
        ..Regs::default()
    });
    let out = rig.call("LIB_PACK", regs);
    let after = rig.peek(packed_at - 1, 66);
    (out, after)
}

#[test]
fn lib_pack_packs_the_table_four_bits_each_and_writes_the_64_bytes_only() {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    let mut rig = rig_over(&bytes);
    let (out, after) = pack_call(&mut rig, &host.arities, None);
    assert_eq!(out.status(), 0, "packed");
    assert_ne!(out.af & 0x40, 0, "Z set with A 0");
    assert!(host.arities.len() > 4, "a table with several entries");
    assert!(
        host.arities.iter().any(|&a| a > 0) && host.arities.contains(&0),
        "arities of both zero and more"
    );
    assert_eq!(after[0], MARK, "the byte before");
    assert_eq!(after[65], MARK, "the byte after");
    assert_eq!(after[1..65], pack(&host.arities)[..], "the packed table");
    assert_eq!(
        rig.peek(TABLE, 128)[..host.arities.len()],
        host.arities[..],
        "the table is read only"
    );
}

#[test]
fn an_odd_and_an_even_count_pack_alike_and_the_entries_past_the_count_are_not_read() {
    for n in [126usize, 127] {
        let many = axioms(n);
        let table = arities_of(&many);
        assert_eq!(table.len(), n);
        let mut rig = rig_over(&many);
        let mut with_junk = table.clone();
        with_junk.resize(128, 0xFF);
        let (out, after) = pack_call(&mut rig, &with_junk, None);
        assert_eq!(out.status(), 0, "{n} entries and junk after them");
        assert_eq!(after[1..65], pack(&table)[..], "{n} entries");
    }
}

#[test]
fn an_arity_of_16_is_refused_in_the_last_entry_and_in_the_first_and_15_is_not() {
    let many = axioms(127);
    let table = arities_of(&many);
    let mut rig = rig_over(&many);
    for at in [0usize, 63, 64, 126] {
        let mut t = table.clone();
        t[at] = 15;
        let (out, after) = pack_call(&mut rig, &t, None);
        assert_eq!(out.status(), 0, "15 at {at}");
        assert_eq!(after[1..65], pack(&t)[..], "15 at {at}");
        t[at] = 16;
        let (out, _) = pack_call(&mut rig, &t, None);
        assert_eq!(out.status(), ST_REFUSED, "16 at {at}");
        assert_eq!(out.af & 0x40, 0, "Z clear for a refusal");
    }
}

#[test]
fn a_library_with_more_than_127_syntax_axioms_is_refused_and_one_with_none_to_pack_is_not() {
    let many = axioms(130);
    let table = arities_of(&many);
    let mut rig = rig_over(&many);
    let (out, after) = pack_call(&mut rig, &table[..128], None);
    assert_eq!(out.status(), ST_REFUSED, "130 syntax axioms");
    assert_eq!(after[65], MARK, "nothing written past the destination");
    let (out, after) = pack_call(&mut rig, &[], None);
    assert_eq!(out.status(), ST_REFUSED, "still 130");
    assert_eq!(
        after[1..65],
        [MARK; 64],
        "a refusal at the count writes nothing"
    );

    let bare = variables(3);
    assert!(
        arities_of(&bare).is_empty(),
        "a trees section with no syntax axiom"
    );
    let mut rig = rig_over(&bare);
    let (out, after) = pack_call(&mut rig, &[7; 128], None);
    assert_eq!(out.status(), 0, "no syntax axiom to pack");
    assert_eq!(out.af & 0x40, 0x40, "Z set for a pack");
    assert_eq!(
        after[1..65],
        [0; 64],
        "the whole destination is the zero it packs"
    );
    assert_eq!(after[0], MARK, "the byte before it is untouched");
    assert_eq!(after[65], MARK, "the byte after it is untouched");
}

#[test]
fn a_closed_reader_a_bad_place_and_a_library_without_trees_are_refused_with_nothing_written() {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    let mut closed = Rig::with_library(&bytes);
    closed.m.out_port(5, 0);
    prime(&mut closed);
    let (out, after) = pack_call(&mut closed, &host.arities, None);
    assert_eq!(out.status(), 4, "before lib_open");
    assert_eq!(after[1..65], [MARK; 64], "nothing written");

    let mut rig = rig_over(&bytes);
    let state = label_in(DEFAULT, "LIB_STATE");
    for (what, hl, de) in [
        ("table in bank C", 0xC000, PACKED),
        ("table across the end of bank B", 0xBFC1, PACKED),
        ("table in the state", state + 8, PACKED),
        ("destination in bank C", TABLE, 0xC000),
        ("destination across the end of bank B", TABLE, 0xBFC1),
        ("destination in the state", TABLE, state + 8),
    ] {
        let regs = Regs {
            a: 0xA5,
            hl,
            de,
            ..Regs::default()
        };
        let (out, after) = pack_call(&mut rig, &host.arities, Some(regs));
        assert_eq!(out.status(), 2, "{what}");
        assert_eq!(after[1..65], [MARK; 64], "{what}: nothing written");
    }
    let regs = Regs {
        a: 0xA5,
        hl: TABLE,
        de: 0xBFC0,
        ..Regs::default()
    };
    let (out, _) = pack_call(&mut rig, &host.arities, Some(regs));
    assert_eq!(
        out.status(),
        0,
        "a destination that ends at the last byte of bank B"
    );

    let none: Vec<_> = (0..parse(NO_TREES).stmts.len() as u32).collect();
    let no_trees = mcpack::library::pack_kernel(&parse(NO_TREES), &none).unwrap();
    let mut rig = rig_over(&no_trees);
    assert_eq!(rig.sections().1 & 4, 0, "no trees section");
    let (out, after) = pack_call(&mut rig, &[], None);
    assert_eq!(out.status(), ST_NONE, "no trees section");
    assert_eq!(after[1..65], [MARK; 64], "nothing written");
}

#[test]
fn lib_pack_keeps_ports_the_interrupt_state_and_the_state_block_and_goes_2_bytes_below_its_return_address_above_the_state_block_and_4_below_it()
 {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    let mut bad = host.arities.clone();
    bad[1] = 16;
    let state = u32::from(label_in(DEFAULT, "LIB_STATE"));
    let state_end = state + u32::from(label_in(DEFAULT, "LIB_STATE_SIZE"));
    assert!(u32::from(LOW_PACKED) + 64 <= state && u32::from(TABLE) >= state_end);
    for (at, below) in [((TABLE, PACKED), 2), ((LOW_TABLE, LOW_PACKED), 4)] {
        for ei in [false, true] {
            for (what, table, status) in [("ok", &host.arities, 0), ("refused", &bad, ST_REFUSED)] {
                let mut rig = rig_over(&bytes);
                rig.ei = ei;
                for (at, byte) in rig.m.ram_page(OS_PAGE).iter_mut().enumerate() {
                    *byte = pattern(OS_PAGE, at);
                }
                let (p5, p7) = (rig.m.in_port(5), rig.m.in_port(7));
                let before = rig.named(
                    "LIB_STATE",
                    usize::from(label_in(DEFAULT, "LIB_STATE_SIZE")),
                );
                let mut allowed = Allowed::of(DEFAULT);
                allowed.extra.push((APP_PAGE, at.1, 64));
                allowed.extra.push((APP_PAGE, at.0, 128));
                allowed.extra.push((APP_PAGE, at.1 - 1, 66));
                let (out, _) = pack_call_at(&mut rig, table, None, at);
                assert_eq!(out.status(), status, "{what}");
                assert_eq!(out.iff, u8::from(ei), "{what}: interrupts");
                assert_eq!((out.port5, out.port7), (p5, p7), "{what}: ports");
                let after = rig.named(
                    "LIB_STATE",
                    usize::from(label_in(DEFAULT, "LIB_STATE_SIZE")),
                );
                let moved: Vec<usize> = (0..after.len())
                    .filter(|&i| after[i] != before[i])
                    .collect();
                let lr_bufp =
                    usize::from(label_in(DEFAULT, "LR_BUFP") - label_in(DEFAULT, "LIB_STATE"));
                let lr_scratch =
                    usize::from(label_in(DEFAULT, "LR_SCRATCH") - label_in(DEFAULT, "LIB_STATE"));
                assert!(
                    moved.iter().all(|&i| (lr_bufp..lr_bufp + 2).contains(&i)
                        || (lr_scratch..lr_scratch + 2).contains(&i)),
                    "{what}: the state block changed outside lr_bufp and lr_scratch: {moved:?}"
                );
                assert!(!moved.is_empty(), "{what}: the call wrote its scratch");
                let page = rig.m.ram_page(OS_PAGE).to_vec();
                let lowest = (0..page.len()).find(|&at| page[at] != pattern(OS_PAGE, at));
                let used = lowest.map_or(0, |l| page.len() - l);
                println!(
                    "lib_pack {what}, interrupts {ei}, table at {:04X}: {used} bytes of stack, the return address included",
                    at.0
                );
                assert_eq!(used, 2 + below, "{what}: {below} below the return address");
                let found = stray(&mut rig, &allowed);
                assert!(found.is_empty(), "{what}: {found:x?}");
            }
        }
    }
}

#[test]
fn exactly_128_syntax_axioms_are_refused_and_127_are_not() {
    for (n, want) in [(127usize, 0u8), (128, ST_REFUSED)] {
        let many = axioms(n);
        let mut table = arities_of(&many);
        table.resize(128, 0);
        let mut rig = rig_over(&many);
        let (out, after) = pack_call(&mut rig, &table, None);
        assert_eq!(out.status(), want, "{n} syntax axioms");
        if want != 0 {
            assert_eq!(after[1..65], [MARK; 64], "{n}: nothing written");
        }
    }
}
