//! The open of a saved proof: the scan for a step that applies a theorem the status table marks failed, the stack
//! the enter uses with it and what it costs a step.

use crate::app::{In, TRY_PAGE};
use crate::engine::{SRC, fixture};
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

/// A saved log of theorem `n` whose every step applies assertion `word`, laid out as the app reads it.
pub fn log_of(crc: [u8; 4], n: u16, steps: u16, word: u16) -> Vec<u8> {
    let mut out = b"MCTP\x01".to_vec();
    out.extend(crc);
    out.extend(n.to_le_bytes());
    out.push(0xFF);
    out.extend(steps.to_le_bytes());
    out.extend([0, 0]);
    for i in 0..steps {
        out.push(0x80 | (i as u8 & 0x7F));
        out.extend(word.to_le_bytes());
    }
    let check = sum(&out[..14]).wrapping_add(sum(&out[16..]));
    out[14..16].copy_from_slice(&check.to_le_bytes());
    out
}

/// The status table with `mark` on every assertion the library has but `ax-1`, which holds `on_ax`.
pub fn table_with(on_ax: u8, ax: u16) -> Vec<u8> {
    let library = fixture().library.as_ref().unwrap();
    let (crc, count) = table::header_of(library);
    let mut values = vec![CHECKED; usize::from(count)];
    values[usize::from(ax)] = on_ax;
    table::bytes(crc, count, 0, &values)
}

struct Open {
    status: u8,
    stack: u16,
    tstates: u32,
    scan: u32,
    scan_calls: u32,
    calls: u32,
    scan_carry: bool,
    frame: Vec<u8>,
}

/// Enters Try on the saved proof of `idi` with `steps` steps applying `ax-1`, over a table that marks `ax-1`
/// `mark`, with interrupts off.
fn open(real: bool, steps: u16, mark: u8) -> Open {
    let n = number_in(SRC, "idi");
    let ax = number_in(SRC, "ax-1");
    let library = fixture().library.as_ref().unwrap();
    let crc = table::header_of(library).0;
    let log = log_of(crc, n, steps, ax);
    let mut c = caller_on(fixture(), real);
    let stat = table_with(mark, ax);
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
    let refused = mark == FAILED;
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
    let scan = c.call(TRY_PAGE, "ty_failed", input, 0x1111, false, true);
    Open {
        status: enter.status(),
        stack: depth(&enter),
        tstates: enter.tstates,
        scan: scan.tstates,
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
        let notice = o.frame[4] == 4 && o.frame[5] == 16;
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

/// The enter's figure is main's with the terms the head adds: the stub OS's create fills MCWORK's 864 more bytes, which the
/// reference OS's does not, eg_start's try flag on both, the write of ts_lib and the scan's lookups. The 3 left over is the
/// saved path's `jp nz, te_lost`, 10 T-states, where the fresh path has a `jr nz` not taken, 7.
const STUB_SCANS: [(u16, Account, Account); 3] = [
    (
        1,
        Account::new(4_360, 4_709, 0).moved(OWN_STEP),
        Account::new(270_231, 292_200, 1)
            .moved(MCWORK_FILL)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(OWN_STEP)
            .left(3),
    ),
    (
        33,
        Account::new(139_304, 150_821, 0).moved(33 * OWN_STEP),
        Account::new(427_191, 460_328, 1)
            .moved(MCWORK_FILL)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(33 * OWN_STEP)
            .left(3),
    ),
    (
        96,
        Account::new(404_975, 438_479, 0).moved(96 * OWN_STEP),
        Account::new(732_632, 787_756, 1)
            .moved(MCWORK_FILL)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(96 * OWN_STEP)
            .left(3),
    ),
];
/// The reference OS: the rig's status table does not enter these windows, so the Z80's terms are all of the difference.
const REAL_SCANS: [(u16, Account, Account); 3] = [
    (
        1,
        Account::new(7_268, 7_617, 0).moved(OWN_STEP),
        Account::new(162_812, 164_045, 1)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(OWN_STEP)
            .left(3),
    ),
    (
        33,
        Account::new(235_268, 246_785, 0).moved(33 * OWN_STEP),
        Account::new(412_828, 425_229, 1)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(33 * OWN_STEP)
            .left(3),
    ),
    (
        96,
        Account::new(684_143, 717_647, 0).moved(96 * OWN_STEP),
        Account::new(872_950, 907_338, 1)
            .moved(TRY_FLAG_START)
            .moved(TRY_LIB)
            .moved(96 * OWN_STEP)
            .left(3),
    ),
];
