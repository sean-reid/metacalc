//! The open of a saved proof: the scan for a step that applies a theorem the status table marks failed, the stack
//! the enter uses with it and what it costs a step.

use crate::app::{In, TRY_PAGE};
use crate::engine::{SRC, fixture};
use crate::rig::*;
use crate::screen::*;
use crate::table;
use crate::vars_rig::*;

pub const FAILED: u8 = 2;
pub const CHECKED: u8 = 1;

fn sum(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |a, &b| a.wrapping_add(u16::from(b)))
}

/// A saved log of theorem `n` whose steps apply the assertions of `words` in turn, laid out as the app reads it.
pub fn log_words(crc: [u8; 4], n: u16, words: &[u16]) -> Vec<u8> {
    let mut out = b"MCTP\x01".to_vec();
    out.extend(crc);
    out.extend(n.to_le_bytes());
    out.push(0xFF);
    out.extend((words.len() as u16).to_le_bytes());
    out.extend([0, 0]);
    for (i, word) in words.iter().enumerate() {
        out.push(0x80 | (i as u8 & 0x7F));
        out.extend(word.to_le_bytes());
    }
    let check = sum(&out[..14]).wrapping_add(sum(&out[16..]));
    out[14..16].copy_from_slice(&check.to_le_bytes());
    out
}

/// The status table holding each value of `held` for its assertion and checked for every other.
pub fn table_held(held: &[(u16, u8)]) -> Vec<u8> {
    let library = fixture().library.as_ref().unwrap();
    let (crc, count) = table::header_of(library);
    let mut values = vec![CHECKED; usize::from(count)];
    for &(number, value) in held {
        values[usize::from(number)] = value;
    }
    table::bytes(crc, count, 0, &values)
}

struct Open {
    status: u8,
    stack: u16,
    tstates: u32,
    scan: u32,
    scan_stack: u16,
    scan_calls: u32,
    calls: u32,
    scan_carry: bool,
    frame: Vec<u8>,
}

/// Enters Try on the saved proof of `idi` with `steps` steps applying `ax-1`, over a table that marks `ax-1`
/// `mark`, with interrupts off. A failed mark is the theorem `idi` applied and held as failed: an axiom held as failed
/// refuses nothing.
fn open(real: bool, steps: u16, mark: u8) -> Open {
    let n = number_in(SRC, "idi");
    let ax = number_in(SRC, "ax-1");
    if mark == FAILED {
        return open_words(
            real,
            &vec![n; usize::from(steps)],
            &[(n, FAILED)],
            true,
            &|_| (),
        );
    }
    open_words(
        real,
        &vec![ax; usize::from(steps)],
        &[(ax, mark)],
        false,
        &|_| (),
    )
}

/// Enters Try on the saved proof of `idi` whose steps apply `words`, over the table holding `held`, as `open` does,
/// and calls the scan again on the machine the enter left, the reader's descriptor describing no assertion and `between`
/// run first. `refused` is what the enter must answer.
fn open_words(
    real: bool,
    words: &[u16],
    held: &[(u16, u8)],
    refused: bool,
    between: &dyn Fn(&mut Caller),
) -> Open {
    let n = number_in(SRC, "idi");
    let library = fixture().library.as_ref().unwrap();
    let crc = table::header_of(library).0;
    let log = log_words(crc, n, words);
    let mut c = caller_on(fixture(), real);
    let stat = table_held(held);
    make(&mut c, table::VAR, stat.len(), 0);
    let at = entry_of(&mut c, table::VAR).3;
    c.m().load_ram(at + 2, &stat);
    let name = format!("MP{n:04X}");
    make(&mut c, &name, log.len(), 0);
    let at = entry_of(&mut c, &name).3;
    c.m().load_ram(at + 2, &log);
    let frame_at = put_frame(&mut c, n);
    let before = snapshot(&mut c);
    let enter = stub(&mut c, "try_enter_far", 0xA5, frame_at, false);
    let frame = frame_bytes(&mut c, frame_at);
    if refused {
        assert_eq!(snapshot(&mut c), before, "a refusal leaves every variable");
    } else {
        assert_ne!(snapshot(&mut c), before, "the open makes the workspace");
    }
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
        hl: frame_at,
    };
    let none = c.app.label("lr_dn");
    c.m().load_ram(none, &[0xFF, 0xFF]);
    between(&mut c);
    let scan = c.call(TRY_PAGE, "ty_failed", input, 0x1111, false, true);
    Open {
        status: enter.status(),
        stack: depth(&enter),
        tstates: enter.tstates,
        scan: scan.tstates,
        scan_stack: depth(&scan),
        scan_calls: c.engine_calls(&scan),
        calls: c.engine_calls(&enter),
        scan_carry: scan.regs.af & 1 != 0,
        frame,
    }
}

fn the_open_of_a_saved_proof_uses_the_stack_the_header_states(real: bool) {
    let want = if real { 46 } else { 32 };
    for (steps, mark) in [(1, CHECKED), (96, CHECKED), (1, FAILED), (96, FAILED)] {
        let o = open(real, steps, mark);
        println!(
            "{}: {steps} steps marked {mark}: stack {}, frame {:?}",
            os_name(real),
            o.stack,
            o.frame
        );
        assert_eq!(o.status, 0);
        assert_eq!(o.scan_carry, mark == FAILED, "the scan's answer");
        let notice = o.frame[4] == 4 && o.frame[5] == 14;
        assert_eq!(notice, mark == FAILED, "the refusal's notice");
        assert_eq!(o.stack, want, "{steps} steps marked {mark}");
    }
}
twin!(
    scan_stack_stub,
    scan_stack_real,
    the_open_of_a_saved_proof_uses_the_stack_the_header_states
);

fn the_scan_costs_what_it_prints_a_step(real: bool) {
    let want = if real { REAL_SCANS } else { STUB_SCANS };
    for (steps, scan, enter) in want {
        let o = open(real, steps, CHECKED);
        println!(
            "{}: {steps} steps: scan {} T-states, enter {} T-states",
            os_name(real),
            o.scan,
            o.tstates
        );
        assert!(!o.scan_carry);
        scan.holds("the scan", o.scan, o.scan_calls);
        enter.holds("the enter", o.tstates, o.calls);
    }
}
twin!(
    scan_cost_stub,
    scan_cost_real,
    the_scan_costs_what_it_prints_a_step
);

/// What a step of the scan spends where it asks store_get_own and not store_get: 349 T-states on either OS, the lookup's 338
/// and the step's own 11.
const OWN_STEP: i32 = 349;

/// The open of a saved proof tests for an archived log in ts_open (5 T-states) and calls ts_handed from te_saved (303 with its loads).
const SAVED_OPEN: i32 = 5 + 303;

/// The enter's figure is main's with the terms the head adds: the stub OS's create fills MCWORK's 864 more bytes, which the
/// reference OS's does not, eg_start's try flag on both, the write of ts_lib, the scan's lookups and the saved open's archived test and ts_handed. The 3 left over is the
/// saved path's `jp nz, te_lost`, 10 T-states, where the fresh path has a `jr nz` not taken, 7.
const STUB_SCANS: [(u16, Account, Account); 3] = [
    (
        1,
        Account::new(4_360, 4_709, 0).moved(OWN_STEP),
        Account::new(270_231, 292_270 + SAVED_OPEN as u32, 1)
            .moved(MCWORK_FILL)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(OWN_STEP)
            .moved(SAVED_OPEN)
            .left(73),
    ),
    (
        33,
        Account::new(139_304, 150_821, 0).moved(33 * OWN_STEP),
        Account::new(427_191, 460_398 + SAVED_OPEN as u32, 1)
            .moved(MCWORK_FILL)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(33 * OWN_STEP)
            .moved(SAVED_OPEN)
            .left(73),
    ),
    (
        96,
        Account::new(404_975, 438_479, 0).moved(96 * OWN_STEP),
        Account::new(732_632, 787_826 + SAVED_OPEN as u32, 1)
            .moved(MCWORK_FILL)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(96 * OWN_STEP)
            .moved(SAVED_OPEN)
            .left(73),
    ),
];
/// The reference OS: the rig's status table does not enter these windows, so the Z80's terms are all of the difference.
const REAL_SCANS: [(u16, Account, Account); 3] = [
    (
        1,
        Account::new(7_268, 7_617, 0).moved(OWN_STEP),
        Account::new(162_812, 164_115 + SAVED_OPEN as u32, 1)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(OWN_STEP)
            .moved(SAVED_OPEN)
            .left(73),
    ),
    (
        33,
        Account::new(235_268, 246_785, 0).moved(33 * OWN_STEP),
        Account::new(412_828, 425_299 + SAVED_OPEN as u32, 1)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(33 * OWN_STEP)
            .moved(SAVED_OPEN)
            .left(73),
    ),
    (
        96,
        Account::new(684_143, 717_647, 0).moved(96 * OWN_STEP),
        Account::new(872_950, 907_408 + SAVED_OPEN as u32, 1)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(96 * OWN_STEP)
            .moved(SAVED_OPEN)
            .left(73),
    ),
];

/// The refusal's notice is on the frame the enter wrote over the screen's.
fn noticed(o: &Open) -> bool {
    o.frame[4] == 4 && o.frame[5] == 14
}

/// A case of the scan: its name, the assertions its steps apply, the values the table holds and whether the proof is refused.
type Case = (&'static str, Vec<u16>, Vec<(u16, u8)>, bool);

/// A step is refused for a theorem the table holds as failed and never for an axiom: the order of the steps, which
/// assertion is held and which is not decide it, and an enter that refuses leaves every variable.
fn a_failed_theorem_refuses_the_proof_and_a_failed_axiom_does_not(real: bool) {
    let ax = number_in(SRC, "ax-1");
    let wi = number_in(SRC, "wi");
    let idi = number_in(SRC, "idi");
    let cases: [Case; 8] = [
        ("an axiom held as 2", vec![ax], vec![(ax, FAILED)], false),
        (
            "two axioms held as 2",
            vec![ax, wi],
            vec![(ax, FAILED), (wi, FAILED)],
            false,
        ),
        (
            "an axiom held as 2, then a theorem held as 2",
            vec![ax, idi],
            vec![(ax, FAILED), (idi, FAILED)],
            true,
        ),
        (
            "a theorem held as 2, then an axiom held as 2",
            vec![idi, ax],
            vec![(ax, FAILED), (idi, FAILED)],
            true,
        ),
        (
            "an axiom held as 2, then a theorem held as checked",
            vec![ax, idi],
            vec![(ax, FAILED)],
            false,
        ),
        (
            "an axiom held as checked, then a theorem held as 2",
            vec![ax, idi],
            vec![(idi, FAILED)],
            true,
        ),
        ("a theorem held as 0", vec![idi], vec![(idi, 0)], false),
        ("a theorem held as 3", vec![idi], vec![(idi, 3)], false),
    ];
    for (name, words, held, refused) in cases {
        let o = open_words(real, &words, &held, refused, &|_| ());
        println!(
            "{}: {name}: carry {}, stack {}",
            os_name(real),
            o.scan_carry,
            o.scan_stack
        );
        assert_eq!(o.status, 0, "{name}: the enter");
        assert_eq!(o.scan_carry, refused, "{name}: the scan's answer");
        assert_eq!(noticed(&o), refused, "{name}: the refusal's notice");
        assert_eq!(o.frame[4] == 2, !refused, "{name}: the frame replays");
    }
}
twin!(
    scan_theorem_stub,
    scan_theorem_real,
    a_failed_theorem_refuses_the_proof_and_a_failed_axiom_does_not
);

/// A step the table holds as failed whose record the reader refuses refuses the proof, axiom or not.
fn a_record_the_reader_refuses_refuses_the_proof(real: bool) {
    let ax = number_in(SRC, "ax-1");
    let open = open_words(real, &[ax], &[(ax, FAILED)], false, &|c| {
        let at = c.app.label("lr_open");
        c.m().load_ram(at, &[0, 0]);
    });
    assert!(open.scan_carry, "the reader is closed");
    assert!(!noticed(&open), "the enter before it opened the proof");
}
twin!(
    scan_unreadable_stub,
    scan_unreadable_real,
    a_record_the_reader_refuses_refuses_the_proof
);

/// What the scan spends on a log of `words` held as `held`, on a machine whose reader describes no assertion.
fn scan_of(real: bool, words: &[u16], held: &[(u16, u8)]) -> u32 {
    let o = open_words(real, words, held, false, &|_| ());
    assert!(!o.scan_carry, "no step refuses");
    o.scan
}

/// What a step the table holds as 2 spends beyond the ordinary step's 349, on either OS, where the record is read: the
/// lookup's own work is the same, the record is one far call into the reader and no OS call. A fill of `ax-1`'s record,
/// of `wi`'s, and a step for the number the reader already describes.
const FILL_AX: u32 = 4_547;
const FILL_WI: u32 = 4_509;
const HIT: u32 = 651;

/// A scan over steps held as failed costs each step's read of its record beyond the ordinary scan of as many steps,
/// whose figure the cost test above pins: a fill when the descriptor holds another assertion, a hit when it holds this one.
fn the_scan_costs_a_step_held_as_failed_more(real: bool) {
    let ax = number_in(SRC, "ax-1");
    let wi = number_in(SRC, "wi");
    let held = [(ax, FAILED), (wi, FAILED)];
    for steps in [1usize, 2, 96] {
        let alternate: Vec<u16> = (0..steps).map(|i| [ax, wi][i % 2]).collect();
        let same = vec![ax; steps];
        let ordinary = scan_of(real, &same, &[]);
        let fills = scan_of(real, &alternate, &held);
        let hits = scan_of(real, &same, &held);
        println!(
            "{}: {steps} steps: ordinary {ordinary}, each held as 2 and read {fills}, the same one held as 2 {hits}",
            os_name(real)
        );
        let alternating = (steps as u32).div_ceil(2) * FILL_AX + (steps as u32 / 2) * FILL_WI;
        assert_eq!(fills - ordinary, alternating, "{steps} steps, each a fill");
        assert_eq!(
            hits - ordinary,
            FILL_AX + (steps as u32 - 1) * HIT,
            "{steps} steps of one assertion, the first a fill"
        );
    }
}
twin!(
    scan_failed_cost_stub,
    scan_failed_cost_real,
    the_scan_costs_a_step_held_as_failed_more
);

/// The record read goes no deeper than the lookup: ty_failed's call, the two words it saves and tyf_lib_record's own
/// depth, which includes its return address, against the lookup's depth under the same call.
fn the_record_read_is_shallower_than_the_lookup(real: bool) {
    let ax = number_in(SRC, "ax-1");
    let read = std::cell::Cell::new(0);
    let o = open_words(real, &[ax], &[(ax, FAILED)], false, &|c| {
        let input = In {
            a: 0xA5,
            f: 0xFF,
            bc: 0x1234,
            de: 0x5678,
            hl: ax,
        };
        let back = c.call(TRY_PAGE, "tyf_lib_record", input, 0x1111, false, true);
        read.set(depth(&back));
    });
    let lookup = if real { 40 } else { 26 };
    println!(
        "{}: tyf_lib_record {} bytes, so {} under ty_failed's call; the lookup {}",
        os_name(real),
        read.get(),
        2 + 4 + read.get(),
        o.scan_stack
    );
    assert_eq!(o.scan_stack, lookup, "the scan's depth is the lookup's");
    assert_eq!(read.get(), 10, "tyf_lib_record's bytes on either OS");
    assert_eq!(2 + 4 + read.get(), 16, "under ty_failed's call");
}
twin!(
    scan_record_depth_stub,
    scan_record_depth_real,
    the_record_read_is_shallower_than_the_lookup
);
