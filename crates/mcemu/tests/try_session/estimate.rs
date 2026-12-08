//! tyi_estimate, the Try screen's estimate of what a finish still costs, against its line: carry is set when the sum, in units
//! of 256 T-states, passes TYI_LINE (2343). The sum is TYI_BASE (117), then TYI_STORED (94) for each condition stored, then
//! for each unknown left TYI_UNK (23) and TYI_COND (55) for each condition not marked done. The workspace is placed by the
//! test and the routine is called on the Try page.

use crate::app::{In, TRY_PAGE};
use crate::engine::fixture;
use crate::rig::*;

const WS: u16 = WS_BELOW;
const BASE: u32 = 117;
const STORED: u32 = 94;
const UNK: u32 = 23;
const COND: u32 = 55;
const LINE: u32 = 2343;

/// The routine's answer for `conds` conditions of which `open` are not marked done, and `unknowns` left unbound: whether it
/// carries. The registers go in with A and the flags non-zero and the carry the wrong way for the answer expected.
fn over(conds: u8, open: u8, unknowns: u8, expect: bool) -> bool {
    assert!(open <= conds);
    let mut c = Caller::boot(fixture());
    c.m().load_ram(WS, &[0; 0x400]);
    c.m().load_ram(WS + k("V_NCOND") as u16, &[conds]);
    let done = WS + k("EG_DONE") as u16;
    for i in usize::from(open)..usize::from(conds) {
        let at = done + (i / 8) as u16;
        let byte = c.m().read_ram(at, 1)[0];
        c.m().load_ram(at, &[byte | 1 << (i % 8)]);
    }
    c.m().load_ram(k("TY_BASE") as u16, &WS.to_le_bytes());
    let input = In {
        a: 0xA5,
        f: if expect { 0xFE } else { 0xFF },
        bc: u16::from(unknowns) << 8 | 0x34,
        de: 0x5678,
        hl: 0x9ABC,
    };
    let back = c.call(TRY_PAGE, "tyi_estimate", input, 0x1111, false, false);
    back.regs.af & 1 != 0
}

fn sum(conds: u8, open: u8, unknowns: u8) -> u32 {
    BASE + STORED * u32::from(conds) + u32::from(unknowns) * (UNK + COND * u32::from(open))
}

#[track_caller]
fn at(conds: u8, open: u8, unknowns: u8, want: u32) {
    assert_eq!(sum(conds, open, unknowns), want, "the case's sum");
    let carry = want > LINE;
    assert_eq!(
        over(conds, open, unknowns, carry),
        carry,
        "{conds} conditions, {open} open, {unknowns} unknowns: {want} against the line {LINE}"
    );
}

#[test]
fn the_line_itself_is_under() {
    at(9, 0, 60, LINE);
    at(11, 5, 4, LINE);
    at(15, 7, 2, LINE);
    at(17, 11, 1, LINE);
}

#[test]
fn one_over_the_line_is_over() {
    at(21, 0, 11, LINE + 1);
}

#[test]
fn a_sum_past_16_bits_is_over() {
    assert!(sum(200, 200, 255) > 0xFFFF);
    assert!(over(200, 200, 255, true));
    at(1, 0, 255, sum(1, 0, 255));
}

#[test]
fn no_unknowns_and_no_conditions_is_under() {
    at(0, 0, 0, BASE);
}
