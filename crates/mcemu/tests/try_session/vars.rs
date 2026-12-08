//! MCWORK and the proof's log: the routines of try_session.inc against the OS's own symbol table and
//! free memory, by snapshots of every variable before and after. Each test body runs on the stub OS
//! in the default suite and on the reference OS 2.43 when the ROM image is there, with the same
//! asserts; the costs are of the reference OS.

use crate::app::In;
use crate::rig::*;
use crate::vars_rig::*;

#[test]
fn the_workspace_is_the_engines_memory_and_the_screens_block_of_864_bytes() {
    let b = built();
    let at = |name: &str| usize::from(b.label(name));
    assert_eq!(at("EG_SIZE"), 7670, "the engine's part");
    assert_eq!(at("CB_SIZE"), 864, "the screen's block");
    assert_eq!(at("TS_WSIZE"), WORK, "MCWORK");
    assert_eq!(
        (at("CB_ARITY"), at("CB_KEY"), at("CB_LIST")),
        (8, 72, 264),
        "the 8 byte state, the 64 packed arities, the 192 byte key, the list"
    );
    assert_eq!(
        at("CB_LIST") + 3 * at("CB_MAX"),
        at("CB_SIZE"),
        "200 entries of 3 bytes"
    );
}

fn a_new_proof_is_made_at_exactly_8869_bytes_free_and_refused_at_8868_with_nothing_made(
    real: bool,
) {
    for (want, ok) in [(NEW_NEEDS, true), (NEW_NEEDS - 1, false)] {
        let mut c = caller(real);
        leave_free(&mut c, want);
        let before = snapshot(&mut c);
        let back = session_call(&mut c, "ts_open", 0xA5, 0x0001);
        let after = snapshot(&mut c);
        if ok {
            assert_eq!(back.status(), 0, "new");
            assert!(!carry(&back));
            assert_eq!(after.free, 1);
            let filler = before
                .vars
                .iter()
                .find(|v| v.name == b"FILLER")
                .unwrap()
                .data
                .len();
            let ours: Vec<(&[u8], usize)> = after
                .vars
                .iter()
                .filter(|v| v.ty == APPVAR)
                .map(|v| (v.name.as_slice(), v.data.len()))
                .collect();
            assert_eq!(
                ours,
                [
                    (&b"FILLER"[..], filler),
                    (b"MCWORK", WORK),
                    (b"MP0001", 304)
                ],
                "the workspace is made first and the log after it"
            );
            if real {
                pinned("ts_open new", back.tstates, 85_354);
            }
        } else {
            assert_eq!(back.status(), 3, "no memory");
            assert!(carry(&back));
            assert_eq!(after, before, "a refusal makes and changes nothing");
        }
    }
}

fn a_saved_proof_needs_8550_bytes_free_and_a_short_log_is_grown_to_304_before_the_workspace(
    real: bool,
) {
    for (log_len, want, ok) in [
        (304, SAVED_NEEDS, true),
        (304, SAVED_NEEDS - 1, false),
        (100, SAVED_NEEDS + 204, true),
        (100, SAVED_NEEDS + 203, false),
    ] {
        let mut c = caller(real);
        make(&mut c, "MP0002", log_len, 0);
        let bytes = log_bytes(log_len, 3);
        let log_at = entries(&mut c).iter().find(|e| e.2 == b"MP0002").unwrap().3;
        c.m().load_ram(log_at + 2, &bytes);
        leave_free(&mut c, want);
        let before = snapshot(&mut c);
        let back = session_call(&mut c, "ts_open", 0xA5, 0x0002);
        let after = snapshot(&mut c);
        if ok {
            assert_eq!(back.status(), 1, "saved");
            assert_eq!(back.regs.bc, 16 + 3 * 3, "BC is the counted steps' length");
            let log = after.vars.iter().find(|v| v.name == b"MP0002").unwrap();
            assert_eq!(log.data.len(), 304);
            assert_eq!(
                log.data[..log_len],
                bytes[..],
                "the saved bytes are unharmed"
            );
            let work = after.vars.iter().find(|v| v.name == b"MCWORK").unwrap();
            assert_eq!(work.data.len(), WORK);
            assert_eq!(after.free, 1);
            if real {
                // The log's growth by 204 bytes moves the filler the test leaves above it, which is 864 bytes
                // smaller now that the free room asked for is 864 bytes more: 24 T-states a byte, 20,736 less
                // than 473,908. A log of 304 bytes grows nothing and stays 50,591.
                let header = if log_len == 304 { 50_591 } else { 453_172 };
                pinned(&format!("ts_open saved ({log_len})"), back.tstates, header);
            }
        } else {
            assert_eq!(back.status(), 3);
            assert_eq!(
                after, before,
                "a refusal leaves the log and everything as it was"
            );
        }
    }
}

fn a_close_deletes_the_workspace_and_cuts_the_log_to_16_plus_3_a_step_and_twice_is_the_same(
    real: bool,
) {
    for steps in [1u16, 2, 96] {
        let mut c = opened(real, NEW_NEEDS + 5000, 0x0A3F, steps);
        let open = snapshot(&mut c);
        let back = session_call(&mut c, "ts_close", 0xA5, 0xBEEF);
        let done = snapshot(&mut c);
        let len = 16 + 3 * usize::from(steps);
        assert!(
            done.vars.iter().all(|v| v.name != b"MCWORK"),
            "the workspace is deleted"
        );
        let log = done.vars.iter().find(|v| v.name == b"MP0A3F").unwrap();
        assert_eq!(
            log.data,
            log_bytes(304, steps)[..len],
            "the log is cut to its steps, bytes intact"
        );
        assert_eq!(done.free, open.free + WORK + OVERHEAD + (304 - len));
        if real {
            let header = if steps == 96 { 54_603 } else { 86_422 };
            pinned(&format!("ts_close ({steps} steps)"), back.tstates, header);
        }
        let again = session_call(&mut c, "ts_close", 0xA5, 0xBEEF);
        assert_eq!(snapshot(&mut c), done, "a second close changes nothing");
        if real {
            pinned("ts_close again", again.tstates, 6_190);
        }
    }
    let mut c = opened(real, NEW_NEEDS + 5000, 7, 0);
    session_call(&mut c, "ts_close", 0xA5, 0xBEEF);
    let done = snapshot(&mut c);
    assert!(
        done.vars
            .iter()
            .all(|v| v.name != b"MCWORK" && v.name != b"MP0007"),
        "a log with no step is deleted too"
    );
}

fn a_close_with_no_session_deletes_only_a_leftover_workspace_and_the_putaway_path_closes_a_session(
    real: bool,
) {
    let mut c = caller(real);
    make(&mut c, "MP0009", 40, 0x11);
    make(&mut c, "MCWORK", WORK, 0x22);
    let before = snapshot(&mut c);
    session_call(&mut c, "ts_close", 0xA5, 0xBEEF);
    let after = snapshot(&mut c);
    assert!(
        after.vars.iter().all(|v| v.name != b"MCWORK"),
        "the leftover is deleted"
    );
    let kept = |s: &Snapshot| {
        s.vars
            .iter()
            .filter(|v| v.name != b"MCWORK")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kept(&after),
        kept(&before),
        "nothing else changes, the log of no session included"
    );
    let mut c = opened(real, NEW_NEEDS + 5000, 0x0A3F, 2);
    let back = entry_call(
        &mut c,
        "app_putaway",
        In {
            a: 0xA5,
            f: 0xFF,
            ..In::default()
        },
    );
    let done = snapshot(&mut c);
    assert!(done.vars.iter().all(|v| v.name != b"MCWORK"));
    assert_eq!(
        done.vars
            .iter()
            .find(|v| v.name == b"MP0A3F")
            .unwrap()
            .data
            .len(),
        22
    );
    if real {
        pinned("app_putaway with a session", back.tstates, 92_578);
    }
    let again = entry_call(&mut c, "app_putaway", In::default());
    assert_eq!(snapshot(&mut c), done, "putaway twice");
    if real {
        pinned("app_putaway with none", again.tstates, 12_346);
    }
}

fn a_find_gives_the_moved_addresses_with_both_variables_unharmed(real: bool) {
    let mut c2 = opened(real, NEW_NEEDS + 3000, 0x0102, 2);
    let (w_old, log_old) = (
        entry_of(&mut c2, "MCWORK").3 + 2,
        entry_of(&mut c2, "MP0102").3 + 2,
    );
    c2.m().load_ram(w_old, &vec![0x6C; WORK]);
    let found = session_call(&mut c2, "ts_find", 0, 0);
    assert_eq!((found.status(), carry(&found)), (0, false));
    assert_eq!(
        (found.regs.hl, found.regs.de, found.regs.bc),
        (w_old, log_old, 304)
    );
    make(&mut c2, "ABOVE1", 30, 0x02);
    delete(&mut c2, "FILLER");
    let moved = session_call(&mut c2, "ts_find", 0, 0);
    assert_ne!(
        moved.regs.hl, w_old,
        "deleting a variable below moved the workspace"
    );
    assert_eq!(moved.regs.hl, entry_of(&mut c2, "MCWORK").3 + 2);
    assert_eq!(moved.regs.de, entry_of(&mut c2, "MP0102").3 + 2);
    assert_eq!(
        c2.m().read_ram(moved.regs.hl, WORK),
        vec![0x6C; WORK],
        "the workspace is unharmed"
    );
    assert_eq!(
        c2.m().read_ram(moved.regs.de, 304),
        log_bytes(304, 2),
        "and so is the log"
    );
    if real {
        pinned("ts_find", moved.tstates, 12_953);
    }
    delete(&mut c2, "MP0102");
    let no_log = session_call(&mut c2, "ts_find", 0, 0);
    assert_eq!(
        (no_log.status(), carry(&no_log)),
        (4, true),
        "the workspace without its log is no session"
    );
    session_call(&mut c2, "ts_close", 0, 0);
    let none = session_call(&mut c2, "ts_find", 0, 0);
    assert_eq!(
        (none.status(), carry(&none)),
        (4, true),
        "no session, no addresses"
    );
}

fn the_count_sees_appvars_named_mp_and_four_characters_and_no_look_alike(real: bool) {
    let mut c = caller(real);
    let count = |c: &mut Caller| session_call(c, "ts_count", 0xA5, 0);
    let none = count(&mut c);
    assert_eq!(none.status(), 0, "no proof yet");
    if real {
        pinned("ts_count at 0 proofs", none.tstates, REAL_COUNT_EMPTY);
    } else {
        println!(
            "ts_count at 0 proofs on the stub: {} T-states",
            none.tstates
        );
        assert_eq!(
            none.tstates, STUB_COUNT_EMPTY,
            "ts_count on the stub's empty table"
        );
    }
    for name in ["MP000", "MQ0001", "MP00012"] {
        make(&mut c, name, 20, 0);
        assert_eq!(count(&mut c).status(), 0, "{name} is not a proof");
    }
    make(&mut c, "MP0AAA", 20, 0);
    let (top, _, _, _) = entry_of(&mut c, "MP0AAA");
    c.m().load_ram(top, &[0x05]);
    assert_eq!(
        count(&mut c).status(),
        0,
        "a program named MP0AAA is not counted"
    );
    c.m().load_ram(top, &[APPVAR]);
    assert_eq!(count(&mut c).status(), 1, "an AppVar of that name is");
    for i in 1..16u16 {
        make(&mut c, &format!("MP{i:04X}"), 4, 0);
        assert_eq!(count(&mut c).status(), i as u8 + 1, "after MP{i:04X}");
    }
    let back = count(&mut c);
    let all = entries(&mut c)
        .iter()
        .filter(|e| e.1 == APPVAR && e.2.len() == 6 && e.2.starts_with(b"MP"))
        .count();
    assert_eq!((usize::from(back.status()), all), (16, 16));
    if real {
        pinned("ts_count at 16 proofs", back.tstates, 23_935);
    }
}

const FLAGS_AT: u16 = 0x89F0;
const PORTS: [u8; 7] = [0, 1, 2, 3, 4, 5, 7];

/// The ports the OS owns and its 40 flag bytes.
fn os_state(c: &mut Caller) -> (Vec<u8>, Vec<u8>) {
    let ports = PORTS.iter().map(|&p| c.m().in_port(p)).collect();
    (ports, c.m().read_ram(FLAGS_AT, 40))
}

/// What every launch pays at app_start and every putaway at its first instruction: with nothing
/// of a session there, one look-up of MCWORK in the symbol table, which finds nothing.
fn a_close_with_nothing_to_close_is_one_lookup_and_leaves_the_os_as_it_found_it(real: bool) {
    let mut c = caller(real);
    let before = (snapshot(&mut c), os_state(&mut c));
    let near = session_call(&mut c, "ts_close", 0xA5, 0xBEEF);
    assert_eq!(
        (snapshot(&mut c), os_state(&mut c)),
        before,
        "variables, free memory, the OS's ports and flags are as they were"
    );
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
        hl: 0xBEEF,
    };
    let far = entry_call(&mut c, "far_ts_close", input);
    assert_eq!(
        (snapshot(&mut c), os_state(&mut c)),
        before,
        "through the far call too"
    );
    if real {
        pinned("ts_close with no session", near.tstates, 5_228);
        pinned("far_ts_close with no session", far.tstates, 5_465);
    }
}

twin!(
    a_close_with_nothing_to_close_is_one_lookup,
    on_the_reference_os_a_close_with_nothing_to_close_is_one_lookup,
    a_close_with_nothing_to_close_is_one_lookup_and_leaves_the_os_as_it_found_it
);
twin!(
    a_new_proof_is_made_at_8869_bytes_free_and_refused_at_8868_with_nothing_made,
    on_the_reference_os_a_new_proof_is_made_at_8869_bytes_free_and_refused_at_8868,
    a_new_proof_is_made_at_exactly_8869_bytes_free_and_refused_at_8868_with_nothing_made
);
twin!(
    a_saved_proof_needs_8550_bytes_free_and_a_short_log_is_grown_first,
    on_the_reference_os_a_saved_proof_needs_8550_bytes_free,
    a_saved_proof_needs_8550_bytes_free_and_a_short_log_is_grown_to_304_before_the_workspace
);
twin!(
    a_close_cuts_the_log_to_16_plus_3_a_step_and_twice_is_the_same,
    on_the_reference_os_a_close_cuts_the_log_to_16_plus_3_a_step,
    a_close_deletes_the_workspace_and_cuts_the_log_to_16_plus_3_a_step_and_twice_is_the_same
);
twin!(
    a_close_with_no_session_deletes_only_a_leftover_workspace,
    on_the_reference_os_a_close_with_no_session_deletes_only_a_leftover_workspace,
    a_close_with_no_session_deletes_only_a_leftover_workspace_and_the_putaway_path_closes_a_session
);
twin!(
    a_find_gives_the_moved_addresses_of_both_variables,
    on_the_reference_os_a_find_gives_the_moved_addresses,
    a_find_gives_the_moved_addresses_with_both_variables_unharmed
);
twin!(
    the_count_sees_only_appvars_named_mp_and_four_characters,
    on_the_reference_os_the_count_sees_appvars_named_mp_and_four_characters,
    the_count_sees_appvars_named_mp_and_four_characters_and_no_look_alike
);
