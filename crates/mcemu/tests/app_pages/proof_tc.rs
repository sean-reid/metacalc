//! The id of `|-` the proof screen keeps with the library's CRC, the error notice's number when fm_drop fails, and a
//! library with constants and no variables.

use crate::proof_depth::held;
use crate::proof_libs::one_stage;
use crate::proof_refusals::{fan31, notice_of};
use crate::proof_rig::*;
use crate::shellrig::*;
use mcui::Key;

/// The slot that counts the reader's calls to lib_symbol_name, and the call it would refuse: more than any open makes.
const SLOT: usize = 0;
const NEVER: u8 = 250;

/// An open of the fan's theorem settled, with lib_symbol_name's calls counted from the start.
fn counted() -> (Prover, Vec<u8>) {
    let (built, n) = fan31();
    let mut p = Prover::theorem(built, n);
    p.w.list.fail_at(SLOT, "far_lib_symbol_name", NEVER, 1);
    p.why();
    let pending = p.pending_frame();
    p.settle();
    (p, pending)
}

fn calls(p: &mut Prover) -> u16 {
    p.w.list.fail_calls(SLOT)
}

fn var(p: &mut Prover, name: &str, len: usize) -> Vec<u8> {
    let at = p.w.list.run.shell.app.label(name);
    p.w.list.run.peek(at, len)
}

fn put(p: &mut Prover, name: &str, bytes: &[u8]) {
    p.w.list.run.shell.at_rest();
    let at = p.w.list.run.shell.app.label(name);
    p.w.list.run.shell.app.poke(at, bytes);
}

/// The id, its mark and the CRC it was found for, as the screen keeps them.
fn kept(p: &mut Prover) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    (
        var(p, "PVW_TC", 1),
        var(p, "PVW_TCOK", 1),
        var(p, "PVW_TCCRC", 4),
    )
}

fn reopen(p: &mut Prover) {
    p.press(CLEAR, Key::Clear);
    p.why();
    p.settle();
}

#[test]
fn the_first_open_scans_the_names_and_the_second_open_of_the_same_library_does_not() {
    let (mut p, pending) = counted();
    let first = calls(&mut p);
    let (tc, ok, crc) = kept(&mut p);
    assert!(first >= 1, "the scan read {first} names");
    assert_eq!(ok, [1], "the id is found");
    assert_eq!(
        crc,
        var(&mut p, "APP_CRC", 4),
        "kept with the library's CRC"
    );
    reopen(&mut p);
    assert_eq!(calls(&mut p), first, "the second open reads no name");
    assert_eq!(kept(&mut p), (tc, ok, crc), "the id is kept");
}

#[test]
fn an_id_kept_for_another_library_is_scanned_for_again_and_replaced() {
    let (mut p, pending) = counted();
    let first = calls(&mut p);
    let (tc, ok, crc) = kept(&mut p);
    let other: Vec<u8> = crc.iter().map(|b| !b).collect();
    put(&mut p, "PVW_TCCRC", &other);
    put(&mut p, "PVW_TC", &[tc[0] ^ 0x55]);
    reopen(&mut p);
    assert_eq!(
        calls(&mut p),
        2 * first,
        "a miss scans again, as the first open did"
    );
    assert_eq!(
        kept(&mut p),
        (tc, ok, crc),
        "the id and the CRC are the library's"
    );
}

#[test]
fn a_power_down_between_two_opens_keeps_the_id_and_a_lost_one_is_found_again() {
    let (mut p, pending) = counted();
    let first = calls(&mut p);
    let was = kept(&mut p);
    p.power_down_and_wake(&pending, true);
    assert_eq!(calls(&mut p), first, "SCR_VARS survived: no scan");
    assert_eq!(kept(&mut p), was);
    put(&mut p, "PVW_TCOK", &[0]);
    put(&mut p, "PVW_TC", &[0]);
    p.power_down_and_wake(&pending, true);
    assert_eq!(calls(&mut p), 2 * first, "a lost mark scans again");
    assert_eq!(kept(&mut p), was, "and finds the same id");
}

#[test]
fn an_fm_drop_that_fails_gives_the_error_notice_its_own_status() {
    let (built, n) = fan31();
    for status in [2u8, 7, 0x80] {
        let mut p = held(built, n);
        p.w.list.fail_at(1, "far_fm_drop", 1, status);
        p.allow(1);
        let run = &mut p.w.list.run;
        run.run(200_000);
        assert_eq!(run.top_kind(), KIND_NOTICE, "status {status}");
        let frame = run.frames().last().unwrap().clone();
        assert_eq!(frame[..3], [KIND_NOTICE, 2, status], "the notice's number");
    }
}

#[test]
fn a_library_with_constants_and_no_variables_gives_the_syntax_notice() {
    let src = "$c wff p $.\nax $a wff p $.\nth $p wff p $= ax $.\n";
    let (built, n) = one_stage("proof-no-vars", src, "th");
    let frame = notice_of(built, n, "syntax");
    assert_eq!(frame[..3], [KIND_NOTICE, 6, 0]);
}
