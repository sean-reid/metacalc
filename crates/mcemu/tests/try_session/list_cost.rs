//! What a call of ts_list leaves alone, the T-states it takes on the reference OS and the stack it takes on both.

use crate::list_rig::built;
use crate::list_rig::*;
use crate::os_rig::stack_depth;
use crate::regions::declared;
use crate::rig::*;
use crate::vars_rig::*;

const PORTS: [u8; 6] = [0, 1, 2, 3, 4, 5];
const FLAGS_AT: u16 = 0x89F0;

/// Every byte ts_list may write, as the build's label file names them: its 39 bytes of FM_SCRATCH, the reader's state and
/// bounce, the far call's variables and the 128 byte buffer.
fn may_write() -> Vec<(u16, u16)> {
    let b = built();
    let at = |name: &str| b.label(name);
    let size = |name: &str| b.label(name);
    vec![
        (at("TL_VARS"), at("TL_VARS") + size("TL_SIZE")),
        (at("LIB_STATE"), at("LIB_STATE") + size("LIB_STATE_SIZE")),
        (at("LIB_BOUNCE"), at("LIB_BOUNCE") + size("LIB_BOUNCE_SIZE")),
        (at("FAR_VARS"), at("FAR_VARS") + size("FAR_VARS_SIZE")),
        (BUF, BUF + 128),
    ]
}

/// Every variable as the OS holds it: its type, name and page byte, and its bytes; an archived one's are the two flash pages it
/// can lie on, since the data pointer of its entry reads whatever page is mapped.
fn variables(c: &mut Caller) -> Vec<(u8, Vec<u8>, u8, Vec<u8>)> {
    entries(c)
        .into_iter()
        .map(|(top, ty, name, ptr)| {
            let page = c.m().read_ram(top - 5, 1)[0];
            let data = if page == 0 {
                let size = usize::from(word(c, ptr));
                c.m().read_ram(ptr + 2, size)
            } else {
                [page, page + 1]
                    .iter()
                    .flat_map(|&p| c.m().read_flash(p, 0, 0x4000))
                    .collect()
            };
            (ty, name, page, data)
        })
        .collect()
}

/// Every declared region's bytes, the variables, the symbol table, the OS's pointers and ports and flags, and ts_flag.
type State = (
    Vec<(u16, Vec<u8>)>,
    (Vec<(u8, Vec<u8>, u8, Vec<u8>)>, usize),
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
);

fn state(c: &mut Caller) -> State {
    let regions: Vec<(u16, Vec<u8>)> = declared(&built().labels)
        .into_iter()
        .map(|(a, e)| (a, c.m().read_ram(a, usize::from(e - a))))
        .collect();
    let (low, top) = (word(c, P_TEMP), SYM_TABLE + 1);
    let table = c.m().read_ram(low, usize::from(top - low));
    let ptrs: Vec<u8> = [FPS, OPS, P_TEMP, PROG_PTR]
        .iter()
        .flat_map(|&a| c.m().read_ram(a, 2))
        .collect();
    let mut os: Vec<u8> = PORTS.iter().map(|&p| c.m().in_port(p)).collect();
    os.extend(c.m().read_ram(FLAGS_AT, 40));
    os.extend(c.m().read_ram(OP1, 11));
    let snap = (variables(c), free(c));
    (
        regions,
        snap,
        [table, ptrs].concat(),
        os,
        c.m().read_ram(built().label("ts_flag"), 2),
    )
}

fn after_a_call_nothing_has_changed_but_the_buffer_and_the_scratch_the_header_names(real: bool) {
    let plants = [
        sound(3, 2),
        sound(8, 1).archived(),
        changed_one(4),
        Plant::new(th(9), b"not a proof".to_vec()),
        Plant::new(th(12), b"not a proof either".to_vec()).archived(),
    ];
    let mut c = machine(real);
    plant_all(&mut c, real, &plants);
    make(&mut c, "MPG000", 30, 0x44);
    let flag = built().label("ts_flag");
    c.m().load_ram(flag, &[0x5A, 0xC3]);
    c.m().load_ram(OP1, &[0x77; 11]);
    seed(&mut c);
    let before = state(&mut c);
    let got = call(&mut c, false, false);
    assert_eq!((got.rows.len(), got.found), (5, 5), "five rows");
    let after = state(&mut c);
    assert_eq!(after.1, before.1, "every variable and the free bytes");
    assert_eq!(after.2, before.2, "the symbol table and the OS's pointers");
    assert_eq!(after.3, before.3, "the OS's ports, flags and OP1");
    assert_eq!(after.4, vec![0x5A, 0xC3], "ts_flag and ts_num");
    let allowed = may_write();
    let mut strays = Vec::new();
    let mut touched = 0;
    for ((at, was), (_, now)) in before.0.iter().zip(&after.0) {
        for (i, (a, b)) in was.iter().zip(now).enumerate() {
            let addr = at + i as u16;
            if a != b {
                match allowed.iter().find(|r| (r.0..r.1).contains(&addr)) {
                    Some(_) => touched += 1,
                    None => strays.push(addr),
                }
            }
        }
    }
    assert!(
        strays.is_empty(),
        "bytes written outside what the header names: {strays:04X?}"
    );
    assert!(
        touched > 40,
        "the scratch and the reader's state changed, {touched} bytes"
    );
}

fn changed_one(n: usize) -> Plant {
    let mut p = sound(n, 1);
    p.bytes[7] ^= 1;
    p
}

twin!(
    after_a_call_only_the_buffer_and_the_scratch_have_changed_on_the_stub,
    on_the_reference_os_after_a_call_only_the_buffer_and_the_scratch_have_changed,
    after_a_call_nothing_has_changed_but_the_buffer_and_the_scratch_the_header_names
);

/// The T-states of a call over `plants` on the reference OS, printed.
fn cost(label: &str, plants: &[Plant], rows: usize) -> u32 {
    let mut c = machine(true);
    plant_all(&mut c, true, plants);
    let got = call(&mut c, false, false);
    assert_eq!(
        (got.rows.len(), usize::from(got.found)),
        (rows, plants.len().min(255)),
        "{label}"
    );
    println!("{label}: {} T-states", got.back.tstates);
    got.back.tstates
}

/// A variable that is not a proof, named for theorem `k`.
fn other(k: usize) -> Plant {
    Plant::new(th(k), b"not a proof".to_vec())
}

/// The T-states of the orders that make the walk's insertion work hardest, printed; the largest. The numbers falling
/// moves every row at each insertion, rising searches every row, and the others made after the sound ones search past them.
fn worst_of_the_orders() -> u32 {
    let falling: Vec<Plant> = (1..=32).rev().map(|k| sound(k, 3)).collect();
    let rising: Vec<Plant> = (1..=32).map(|k| sound(k, 3)).collect();
    let sound_then_other: Vec<Plant> = (1..=16)
        .map(|k| sound(k, 3))
        .chain((17..=32).map(other))
        .collect();
    let other_then_sound: Vec<Plant> = (17..=32)
        .map(other)
        .chain((1..=16).rev().map(|k| sound(k, 3)))
        .collect();
    let thirty_three: Vec<Plant> = (1..=33).map(|k| sound(k, 3)).collect();
    let thirty_three_archived: Vec<Plant> =
        thirty_three.iter().map(|p| p.clone().archived()).collect();
    let measured = [
        cost("32 in RAM, the numbers falling", &falling, 32),
        cost("32 in RAM, the numbers rising", &rising, 32),
        cost("32 in RAM, sound ones then others", &sound_then_other, 32),
        cost(
            "32 in RAM, others then sound ones falling",
            &other_then_sound,
            32,
        ),
        cost("33 in RAM, the 33rd sorting last", &thirty_three, 32),
        cost(
            "33 archived, the 33rd sorting last",
            &thirty_three_archived,
            32,
        ),
    ];
    measured.into_iter().max().expect("measurements")
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_cost_on_the_reference_os() {
    let sixteen: Vec<Plant> = (1..=16).map(|k| sound(k, 3)).collect();
    let one_archived: Vec<Plant> = sixteen
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 5 {
                p.clone().archived()
            } else {
                p.clone()
            }
        })
        .collect();
    let all_archived: Vec<Plant> = sixteen.iter().map(|p| p.clone().archived()).collect();
    let none = cost("0 proofs", &[], 0);
    let one = cost("16 proofs, 1 archived", &one_archived, 16);
    let arc = cost("16 proofs, 16 archived", &all_archived, 16);
    assert!(
        arc < 600_000,
        "the walk with 16 archived passes 100 ms: {arc} T-states"
    );
    let ram = worst_of_the_orders();
    let most = most_variables();
    let most_archived: Vec<Plant> = most.iter().map(|p| p.clone().archived()).collect();
    let at_255 = cost("255 in RAM, 210 of them reaching the reader", &most, 32);
    let at_255_archived = cost("255 archived", &most_archived, 32);
    for (what, measured, header) in [
        ("0 proofs", none, COST[0]),
        ("16 proofs, 1 archived", one, COST[1]),
        ("16 proofs, 16 archived", arc, COST[2]),
        ("the worst order of 32 or 33", ram, COST[3]),
        ("255 in RAM", at_255, COST[4]),
        ("255 archived", at_255_archived, COST[5]),
    ] {
        pinned(what, measured, header);
    }
}

/// The figures of the header of try_list.inc, in T-states at 6 MHz.
const COST: [u32; 6] = [8_940, 219_774, 288_714, 658_476, 2_866_293, 4_038_273];

/// 255 variables: the library's 45 sound proofs, then 210 whose headers are sound for numbers the library does not hold, so that
/// each reaches the reader's record, made with the numbers rising so that each insertion searches every row.
fn most_variables() -> Vec<Plant> {
    let mut plants: Vec<Plant> = (1..=THEOREMS).map(|k| sound(k, 3)).collect();
    plants.extend((0..255 - THEOREMS).map(|i| {
        let number = 0x2000 + i as u16;
        Plant::new(number, head(crc(), number, 1, 19))
    }));
    plants
}

/// The bytes of stack and the interrupt state of a call over `plants`, with interrupts off.
fn depth_of(real: bool, plants: &[Plant]) -> u16 {
    let mut c = machine(real);
    plant_all(&mut c, real, plants);
    c.watch = (STACK_TOP - STACK_ROOM, STACK_ROOM);
    let got = call(&mut c, false, true);
    assert!(!got.back.writes.is_empty(), "the watch armed");
    assert_eq!(got.back.regs.iff1, 0, "interrupts as they were at entry");
    stack_depth(&got.back)
}

fn the_stack_of_each_path_is_the_header_figure(real: bool) {
    let foreign = Plant::new(th(2), b"not a proof".to_vec());
    let (flash, record, overrun) = if real { (34, 18, 20) } else { (20, 18, 20) };
    let scenarios = [
        ("no proof", vec![], 12),
        ("a foreign variable in RAM", vec![foreign.clone()], 12),
        ("a sound proof in RAM", vec![sound(3, 2)], record),
        (
            "a foreign variable archived",
            vec![foreign.archived()],
            flash,
        ),
        (
            "a sound proof archived",
            vec![sound(3, 2).archived()],
            flash,
        ),
        (
            "a sound proof whose theorem's hypotheses run past the reader's window",
            vec![sound(THEOREMS, 2)],
            overrun,
        ),
        (
            "the same archived",
            vec![sound(THEOREMS, 2).archived()],
            flash,
        ),
        (
            "33 proofs, the last inserting at the front",
            (1..=33).rev().map(|k| sound(k, 1)).collect(),
            record,
        ),
    ];
    for (what, plants, want) in scenarios {
        assert_eq!(depth_of(real, &plants), want, "{what}");
    }
}

twin!(
    the_stack_of_each_path_is_the_headers_on_the_stub,
    on_the_reference_os_the_stack_of_each_path_is_the_headers,
    the_stack_of_each_path_is_the_header_figure
);

fn interrupts_are_as_they_were_at_entry_and_the_rows_are_right_with_them_on(real: bool) {
    let plants = [sound(3, 2), sound(8, 1).archived(), sound(1, 4)];
    for ei in [false, true] {
        let mut c = machine(real);
        plant_all(&mut c, real, &plants);
        let got = call(&mut c, ei, false);
        assert_eq!(
            got.back.regs.iff1 != 0,
            ei,
            "interrupts after a call that started with them {ei}"
        );
        assert_eq!(
            got.rows,
            rows_of(&model(&plants).0),
            "rows with interrupts {ei}"
        );
    }
}

twin!(
    interrupts_are_as_they_were_on_the_stub,
    on_the_reference_os_interrupts_are_as_they_were,
    interrupts_are_as_they_were_at_entry_and_the_rows_are_right_with_them_on
);

/// IY is the flag base the OS keeps there and is as it was; the reader's calls take the shadow registers, which the header says
/// are destroyed.
fn iy_is_kept_and_the_shadow_registers_are_the_readers(real: bool) {
    let plants = [sound(3, 2), Plant::new(th(9), b"not a proof".to_vec())];
    let mut c = machine(real);
    plant_all(&mut c, real, &plants);
    let got = call(&mut c, false, false);
    assert_eq!(got.rows.len(), 2, "two rows");
    let r = got.back.regs;
    println!("shadow set after: {:04X?}", [r.af2, r.bc2, r.de2, r.hl2]);
    assert_eq!(r.iy, FLAGS_AT, "IY");
    assert_ne!(
        [r.af2, r.bc2, r.de2, r.hl2],
        [0x2222, 0x3333, 0x4444, 0x5555],
        "the reader used the shadow set"
    );
}

twin!(
    iy_is_kept_on_the_stub,
    on_the_reference_os_iy_is_kept,
    iy_is_kept_and_the_shadow_registers_are_the_readers
);

/// With the reader closed the CRC read is refused: every header past the version check is changed, the others are what they were.
fn a_closed_reader_changes_every_header_past_the_version_check(real: bool) {
    let mut version_two = sound(5, 1);
    version_two.bytes[4] = 2;
    let plants = [
        sound(3, 2),
        sound(4, 1).archived(),
        version_two,
        Plant::new(th(9), b"not a proof".to_vec()),
    ];
    let mut c = machine(real);
    plant_all(&mut c, real, &plants);
    let open = built().label("lr_open");
    assert_ne!(word(&mut c, open), 0, "the reader is open");
    c.m().load_ram(open, &[0, 0]);
    let got = call(&mut c, false, false);
    let flags = |n: usize| {
        let number = th(n).to_le_bytes();
        let row = got.rows.iter().find(|r| r[..2] == number);
        row.expect("a row for the variable")[2]
    };
    assert_eq!(got.rows.len(), 4, "four rows");
    assert_eq!(
        [flags(3), flags(4), flags(5), flags(9)],
        [1, 1 | 4, 2, 3],
        "changed, changed and archived, damaged, foreign"
    );
    assert!(got.rows.iter().all(|r| r[3] == 0), "no steps kept");
}

twin!(
    a_closed_reader_changes_every_header_past_the_version_check_on_the_stub,
    on_the_reference_os_a_closed_reader_changes_every_header_past_the_version_check,
    a_closed_reader_changes_every_header_past_the_version_check
);
