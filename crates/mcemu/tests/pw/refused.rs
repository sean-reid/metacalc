//! What the kernel's ready mark, the spare page, the block and the ports are after a refused
//! entry, and after a start that reaches the tables.

use crate::guard::prime;
use crate::host::Spare;
use crate::limits::counts;
use crate::proofs::*;
use crate::rig::*;
use crate::state::*;
use crate::support::*;

const WALKED: &str = "mp2s";
const TOTAL_OF_WALKED: u32 = 5;

/// What kernel_verify answers for a proof that verifies.
const VERIFIED: u8 = 0;

fn mark(rig: &mut Rig) -> u16 {
    Spare::of(rig).u16(rig.label("KV_READY"))
}

fn set_mark(rig: &mut Rig, value: u16) {
    let at = usize::from(rig.label("KV_READY") - 0xC000);
    rig.m.ram_page(SPARE_PAGE)[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

/// The four entry states the other sweeps use: port 5, port 7, interrupts on, speed.
const ENTRY_STATES: [(u8, u8, bool, u8); 4] = [
    (0, 0x81, false, 0),
    (2, 0x81, true, 1),
    (7, 0x84, true, 0),
    (4, 0x87, false, 1),
];

fn with_ports(bytes: &[u8], (port5, port7, ei, speed): (u8, u8, bool, u8)) -> Rig {
    let mut rig = Rig::with_image(PW);
    rig.m.out_port(5, port5);
    rig.m.out_port(7, port7);
    rig.ei = ei;
    prime_spare(&mut rig);
    rig.load(bytes);
    rig.open_ok();
    rig.m.out_port(0x20, speed);
    rig
}

#[test]
fn a_start_that_reaches_the_tables_sets_fm_walked_over_fms_mark_and_its_own_over_any_other() {
    let all = exits();
    let magic = constant_of(PW.labels, "READY_MAGIC") as u16;
    let owned = constant_of(PW.labels, "FM_OWNED") as u16;
    let walked = constant_of(PW.labels, "FM_WALKED") as u16;
    let own = constant_of(PW.labels, "PW_MARK_OWN") as u16;
    let mut cleared = 0;
    for name in ["ok", "underflow", "forward reference", "361 links"] {
        let e = all.iter().find(|e| e.name == name).unwrap();
        for (what, value) in [
            ("a stale value", 0x1234),
            ("the kernel's magic", magic),
            ("fm's", owned),
            ("zero", 0),
        ] {
            for budget in [0u16, 3] {
                let mut rig = rigged(e, 0, 0x81, false);
                set_mark(&mut rig, value);
                let mut regs = exit_regs(e);
                regs.bc = budget;
                let mut out = rig.call(SHAPE, regs);
                let at = format!("{name} from {what} at budget {budget}");
                let left = if value == owned { walked } else { own };
                assert_eq!(mark(&mut rig), left, "{at}: after the start");
                cleared += 1;
                while out.status() == MORE {
                    out = rig.more(budget);
                }
                assert_eq!(out.status(), e.status, "{at}");
                assert_eq!(mark(&mut rig), left, "{at}: after the walk");
            }
        }
    }
    assert_eq!(cleared, 4 * 4 * 2, "the starts that cleared the mark");
}

#[test]
fn a_continue_and_a_find_leave_the_ready_mark_as_it_is() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, WALKED);
    let walked = constant_of(PW.labels, "FM_WALKED") as u16;
    let own = constant_of(PW.labels, "PW_MARK_OWN") as u16;
    for value in [walked, own] {
        let mut rig = opened(&bytes);
        assert_eq!(rig.call(SHAPE, regs_with(n, tc, 4)).status(), MORE);
        set_mark(&mut rig, value);
        let mut mores = 0;
        loop {
            let out = rig.more(4);
            assert_eq!(mark(&mut rig), value, "after a continue");
            mores += 1;
            if out.status() != MORE {
                assert_eq!(out.status(), ST_OK);
                break;
            }
        }
        assert!(mores > 1, "a continue went on more than once");
        assert_eq!(rig.more(4).status(), NO_WALK);
        assert_eq!(mark(&mut rig), value, "after a refused continue");
        assert_eq!(rig.find(1).status(), ST_OK);
        assert_eq!(mark(&mut rig), value, "after a find");
        assert_eq!(rig.find(0).status(), PLACE);
        assert_eq!(mark(&mut rig), value, "after a refused find");
        let mut fresh = opened(&bytes);
        set_mark(&mut fresh, value);
        assert_eq!(fresh.find(1).status(), NO_TABLE);
        assert_eq!(fresh.more(4).status(), NO_WALK);
        assert_eq!(mark(&mut fresh), value, "after the refusals of the check");
    }
}

#[test]
fn a_continue_and_a_find_refuse_a_mark_that_is_neither_of_the_walks_and_change_nothing() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, WALKED);
    let magic = constant_of(PW.labels, "READY_MAGIC") as u16;
    let owned = constant_of(PW.labels, "FM_OWNED") as u16;
    let walked = constant_of(PW.labels, "FM_WALKED") as u16;
    for value in [magic, owned, walked + 1, 0x1234, 0] {
        let mut rig = opened(&bytes);
        assert_eq!(rig.call(SHAPE, regs_with(n, tc, 4)).status(), MORE);
        set_mark(&mut rig, value);
        let page = rig.m.ram_page(SPARE_PAGE).to_vec();
        rig.seed_result();
        let block = rig.peek(BUF, 0x200);
        assert_eq!(rig.more(4).status(), NO_WALK, "a continue at {value:X}");
        assert_eq!(rig.find(1).status(), NO_TABLE, "a find at {value:X}");
        assert_eq!(mark(&mut rig), value);
        assert_eq!(
            rig.m.ram_page(SPARE_PAGE).to_vec(),
            page,
            "{value:X}: the spare page"
        );
        assert_eq!(rig.peek(BUF, 0x200), block, "{value:X}: the block");
        set_mark(&mut rig, walked);
        let mut out = rig.more(4);
        while out.status() == MORE {
            out = rig.more(4);
        }
        assert_eq!(
            out.status(),
            ST_OK,
            "the walk goes on once the mark is the walk's"
        );
    }
}

#[test]
fn kernel_init_then_a_walk_then_kernel_verify_is_refused_by_the_kernel() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, WALKED);
    let malformed = constant_of(PW_KERNEL.labels, "ST_MALFORMED") as u8;
    let magic = constant_of(PW_KERNEL.labels, "READY_MAGIC") as u16;
    let ready = |bytes: &[u8]| {
        let mut rig = Rig::with_image(PW_KERNEL);
        rig.load(bytes);
        rig.open_ok();
        assert_eq!(rig.kernel_init(), 0);
        assert_eq!(mark(&mut rig), magic, "the kernel is ready");
        rig
    };
    let mut rig = ready(&bytes);
    assert_eq!(
        rig.kernel_verify(usize::from(n)),
        VERIFIED,
        "the kernel verifies before the walk"
    );
    let mut rig = ready(&bytes);
    rig.seed_result();
    let (status, mores) = rig.sliced(n, tc, 4);
    assert_eq!((status, mores > 0), (ST_OK, true));
    let own = constant_of(PW_KERNEL.labels, "PW_MARK_OWN") as u16;
    assert_eq!(mark(&mut rig), own);
    assert_eq!(rig.kernel_verify(usize::from(n)), malformed, "after a walk");
    for (regs, want) in [
        (
            regs_with(number_of(&bytes, "ax-mp") + 1000, tc, 0),
            ST_INDEX,
        ),
        (regs_with(n, tc.wrapping_add(1), 0), SYNTAX),
        (regs_with(number_of(&bytes, "ax-mp"), tc, 0), NONE),
    ] {
        let mut rig = ready(&bytes);
        assert_eq!(rig.call(SHAPE, regs).status(), want);
        assert_eq!(
            mark(&mut rig),
            magic,
            "a start refused with {want} before its first write"
        );
        assert_eq!(
            rig.kernel_verify(usize::from(n)),
            VERIFIED,
            "after a start refused with {want}"
        );
    }
}

/// The starts every one of the statuses 4, 2, 5, 3, 9, 42 and 44 is met by, before the first write
/// to the spare page.
fn early() -> Vec<Exit> {
    exits()
        .into_iter()
        .filter(|e| matches!(e.status, 4 | 2 | 5 | 3 | 9 | 42 | 44) && !reaches_session(e.name))
        .collect()
}

#[test]
fn a_start_refused_before_its_first_write_leaves_the_spare_page_the_block_and_the_table() {
    let walked = fixture();
    let tc = provable(&walked).unwrap();
    let n = number_of(&walked, WALKED);
    let early = early();
    assert_eq!(early.len(), 10);
    let statuses: std::collections::BTreeSet<u8> = early.iter().map(|e| e.status).collect();
    assert_eq!(
        statuses.into_iter().collect::<Vec<_>>(),
        [2, 3, 4, 5, 9, 42, 44]
    );
    for e in &early {
        for value in ["FM_WALKED", "PW_MARK_OWN"] {
            let mut rig = Rig::with_image(PW);
            prime(&mut rig);
            rig.load(&walked);
            rig.open_ok();
            let value = rig.label(value);
            assert_eq!(
                rig.sliced(n, tc, 0).0,
                ST_OK,
                "the walk that leaves the table"
            );
            set_mark(&mut rig, value);
            let before_finds: Vec<Vec<u8>> = (1..=TOTAL_OF_WALKED)
                .map(|place| {
                    rig.seed_find();
                    assert_eq!(rig.find(place).status(), ST_OK);
                    rig.find_bytes()
                })
                .collect();
            let root = found(&before_finds[0]);
            assert_eq!((root.goal, root.size, root.depth), (4, 5, 0), "{}", e.name);
            rig.load(&e.bytes);
            if e.open {
                rig.open_ok();
            } else {
                let at = rig.label("LR_OPEN");
                rig.poke(at, &[0, 0]);
            }
            rig.seed_result();
            let bounce = usize::from(rig.label("LIB_BOUNCE") - 0xC000);
            let mut page = rig.m.ram_page(SPARE_PAGE).to_vec();
            page[bounce..bounce + 256].fill(0);
            let around = rig.peek(BUF, 0x200);
            let mut regs = exit_regs(e);
            regs.bc = 3;
            let out = rig.call(SHAPE, regs);
            assert_eq!(out.status(), e.status, "{}", e.name);
            let mut after = rig.m.ram_page(SPARE_PAGE).to_vec();
            after[bounce..bounce + 256].fill(0);
            let changed: Vec<usize> = (0..page.len()).filter(|&i| page[i] != after[i]).collect();
            assert_eq!(changed, Vec::<usize>::new(), "{}: the spare page", e.name);
            assert_eq!(mark(&mut rig), value, "{}: the ready mark", e.name);
            assert_eq!(rig.peek(BUF, 0x200), around, "{}: the block", e.name);
            for (k, place) in (1..=TOTAL_OF_WALKED).enumerate() {
                rig.seed_find();
                assert_eq!(rig.find(place).status(), ST_OK, "{}: place {place}", e.name);
                assert_eq!(
                    rig.find_bytes(),
                    before_finds[k],
                    "{}: place {place}",
                    e.name
                );
            }
        }
    }
}

/// The caller's own stack, at the top of the page when port 5 shows the spare page there.
const STACK_AT_TOP: usize = 16;

/// The bytes of the spare page that a refused entry may write when port 7 shows that page in bank
/// B (82h to 87h are one page): the driver's variables and the entry's own stores into the
/// reader's state, lr_bufp, lr_scratch and lr_tr. None when bank B shows another page.
fn bank_b_writes(rig: &Rig, port7: u8) -> Vec<std::ops::Range<usize>> {
    if port7 < 0x82 {
        return Vec::new();
    }
    let at = |name: &str, len: usize| {
        let from = usize::from(rig.label(name) - 0x8000);
        from..from + len
    };
    vec![
        at("TEST_TARGET", 0x30),
        at("LR_BUFP", 2),
        at("LR_SCRATCH", 2),
        at("LR_TR", 3),
    ]
}

/// Where a block may not lie: in bank C, on the reader's state, and across the end of bank B.
fn bad_blocks(rig: &Rig) -> [(&'static str, u16); 3] {
    [
        ("bank C", 0xC000),
        ("on the state", rig.label("LIB_STATE")),
        ("across the end of bank B", 0xBFFC),
    ]
}

#[test]
fn a_continue_and_a_find_refuse_a_block_in_bank_c_on_the_state_or_across_the_end_of_bank_b() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, WALKED);
    let mut refusals = 0;
    for state in ENTRY_STATES {
        let (port5, port7, ei, speed) = state;
        for find in [false, true] {
            let mut rig = with_ports(&bytes, state);
            let first = rig.call(SHAPE, regs_with(n, tc, if find { 0 } else { 4 }));
            assert_eq!(
                first.status(),
                if find { ST_OK } else { MORE },
                "{state:?} find {find}"
            );
            for (name, at) in bad_blocks(&rig) {
                rig.seed_result();
                rig.seed_find();
                let page = rig.m.ram_page(SPARE_PAGE).to_vec();
                let around = rig.peek(BUF, 0x200);
                let before = rig.m.in_port(0x20);
                let out = if find {
                    let mut regs = Rig::find_regs(1);
                    regs.de = at;
                    rig.call(FIND, regs)
                } else {
                    let mut regs = regs_with(0x1111, 0x5A, 4);
                    regs.de = at;
                    rig.call(MORE_ENTRY, regs)
                };
                let what = format!("{name} find {find} at {port5}/{port7:#x}/{ei}/{speed}");
                assert_eq!(out.status(), ST_ARG, "{what}");
                assert_eq!((out.ix, out.iy), (0x1357, 0x2468), "{what}");
                assert_eq!(
                    (out.port5, out.port7, out.iff),
                    (port5, port7, u8::from(ei)),
                    "{what}"
                );
                assert_eq!(rig.m.in_port(0x20), before, "{what}: speed");
                assert!(out.af & 0x40 == 0, "{what}: zero flag");
                let now = rig.m.ram_page(SPARE_PAGE).to_vec();
                let shown = page.len() - STACK_AT_TOP;
                let allowed = bank_b_writes(&rig, port7);
                let changed: Vec<usize> = (0..shown)
                    .filter(|&i| page[i] != now[i] && !allowed.iter().any(|r| r.contains(&i)))
                    .collect();
                assert_eq!(changed, Vec::<usize>::new(), "{what}: the spare page");
                assert_eq!(
                    rig.peek(BUF, 0x200),
                    around,
                    "{what}: the block's neighbours"
                );
                refusals += 1;
            }
            if find {
                rig.seed_find();
                assert_eq!(rig.find(1).status(), ST_OK, "the table survived");
                assert_eq!(found(&rig.find_bytes()).size, 5);
            } else {
                rig.seed_result();
                let mut out = rig.more(4);
                while out.status() == MORE {
                    out = rig.more(4);
                }
                assert_eq!(out.status(), ST_OK, "the walk went on");
                assert_eq!(rig.result(), counts(9, 5, 4, 5), "{state:?}");
            }
        }
    }
    assert_eq!(refusals, 4 * 2 * 3);
}

fn prime_spare(rig: &mut Rig) {
    let first = usize::from(rig.label("LIB_BOUNCE") - 0xC000);
    let page = rig.m.ram_page(SPARE_PAGE);
    for (at, byte) in page.iter_mut().enumerate() {
        if !(first..first + 256).contains(&at) {
            *byte = crate::guard::pattern(SPARE_PAGE, at);
        }
    }
}
