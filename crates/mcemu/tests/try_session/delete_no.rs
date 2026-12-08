//! The delete that must not happen: each case notes a proof with ts_del_note, changes the machine, and calls ts_delete with the
//! noted words. The answer is the refusal, the one OS call is the find, and the machine after the call is the machine before it,
//! byte for byte. The edge of the rule is stated too: what the sum word does not catch is deleted.

use crate::app::TRY_PAGE;
use crate::delete_rig::*;
use crate::list_rig::{Plant, built, machine};
use crate::os_rig::archive;
use crate::rig::Caller;
use crate::vars_rig::*;

const SUM: u16 = 0x8A47;
const LEN: u16 = 19;
const THEOREM: usize = 10;

fn target() -> Plant {
    let p = proof_of(THEOREM, 1, SUM, 0x40);
    assert_eq!(p.bytes.len(), usize::from(LEN));
    assert_eq!(p.bytes[14..16], SUM.to_le_bytes());
    p
}

/// A machine holding the target in the middle of its population, and what ts_del_note says of it.
fn planted(real: bool) -> (Caller, Plant) {
    let t = target();
    let mut c = machine(real);
    create_all(&mut c, real, &population(Pos::Middle, &t));
    assert_eq!(
        note(&mut c, t.number, "planted"),
        (0, false, LEN, SUM),
        "the note"
    );
    (c, t)
}

/// Calls ts_delete with the words and requires the refusal and an unchanged machine. `early` says the refusal comes before the
/// routine reads the variable: it has pushed nothing after the find, and a later one has.
#[track_caller]
fn refused(c: &mut Caller, t: &Plant, what: &str, words: (u16, u16), early: bool) {
    refused_with(c, t, what, words, early, false);
}

/// `refused` with interrupts on or off at entry.
#[track_caller]
fn refused_with(c: &mut Caller, t: &Plant, what: &str, words: (u16, u16), early: bool, ei: bool) {
    let (state_before, raw_before) = (state(c), raw(c));
    point_op1_at(c, "MCWORK");
    let run = traced_with(c, "ts_delete", t.number, words.0, words.1, ei, 0xFE);
    assert_eq!(
        (run.back.status(), run.carry()),
        (1, true),
        "{what}: the refusal"
    );
    assert_find_only(&run, t.number, what);
    assert_eq!(
        run.pushes_after_the_find(c) == 0,
        early,
        "{what}: refused {} reading the variable",
        if early { "before" } else { "after" }
    );
    assert_eq!(
        state(c),
        state_before,
        "{what}: the variables or the regions"
    );
    assert_eq!(raw(c), raw_before, "{what}: the pointers, table or heap");
}

type Change = fn(&mut Caller, bool, &Plant);

fn flip(c: &mut Caller, t: &Plant, at: u16) {
    let (d, _) = data_of(c, &t.name());
    let b = c.m().read_ram(d + 2 + at, 1)[0];
    c.m().load_ram(d + 2 + at, &[b ^ 0x01]);
}

fn replace(c: &mut Caller, real: bool, with: &Plant) {
    delete(c, &with.name());
    create(c, real, &Item::proof(with));
}

const CHANGES: [(&str, Change); 17] = [
    ("removed", |c, _, t| delete(c, &t.name())),
    ("archived", |c, real, t| {
        archive(c, real, &t.name());
        let row = state(c).table;
        assert_ne!(
            row[index_of(&row, &t.name())].page,
            0,
            "archived: it is archived"
        );
    }),
    ("one byte longer", |c, _, t| {
        resize_to(c, &t.name(), LEN + 1)
    }),
    ("one byte shorter", |c, _, t| {
        resize_to(c, &t.name(), LEN - 1)
    }),
    ("256 bytes longer", |c, _, t| {
        resize_to(c, &t.name(), LEN + 256)
    }),
    ("MCTP, the M changed", |c, _, t| flip(c, t, 0)),
    ("MCTP, the C changed", |c, _, t| flip(c, t, 1)),
    ("MCTP, the T changed", |c, _, t| flip(c, t, 2)),
    ("MCTP, the P changed", |c, _, t| flip(c, t, 3)),
    ("the sum word's low byte changed", |c, _, t| flip(c, t, 14)),
    ("the sum word's high byte changed", |c, _, t| flip(c, t, 15)),
    (
        "replaced by a proof of 22 bytes with the same sum",
        |c, real, _| {
            replace(c, real, &proof_of(THEOREM, 2, SUM, 0x40));
        },
    ),
    (
        "replaced by a proof of 16 bytes with the same sum",
        |c, real, _| {
            replace(c, real, &proof_of(THEOREM, 0, SUM, 0x40));
        },
    ),
    (
        "replaced by a proof of 304 bytes with the same sum",
        |c, real, _| {
            replace(c, real, &proof_of(THEOREM, 96, SUM, 0x40));
        },
    ),
    (
        "replaced by a proof of 19 bytes with another sum",
        |c, real, _| {
            replace(c, real, &proof_of(THEOREM, 1, SUM ^ 0x0001, 0x40));
        },
    ),
    (
        "replaced by a proof of 19 bytes, the sum's high byte changed",
        |c, real, _| {
            replace(c, real, &proof_of(THEOREM, 1, SUM ^ 0x0100, 0x40));
        },
    ),
    ("nothing changed, called with nothing noted", |_, _, _| {}),
];

fn a_proof_that_is_not_the_one_noted_is_refused(real: bool) {
    for (what, change) in CHANGES {
        let (mut c, t) = planted(real);
        change(&mut c, real, &t);
        let words = if what.ends_with("nothing noted") {
            (0, 0)
        } else {
            (LEN, SUM)
        };
        let early = matches!(what, "removed" | "archived");
        refused(&mut c, &t, what, words, early);
    }
}

twin!(
    a_proof_that_is_not_the_one_noted_is_refused_on_the_stub,
    on_the_reference_os_a_proof_that_is_not_the_one_noted_is_refused,
    a_proof_that_is_not_the_one_noted_is_refused
);

fn a_proof_cut_to_15_bytes_is_refused_when_15_was_noted(real: bool) {
    let (mut c, t) = planted(real);
    resize_to(&mut c, &t.name(), 15);
    // The byte after the variable is the next one's, and the sum word the routine would read ends on it.
    let (d, _) = data_of(&mut c, &t.name());
    let past = c.m().read_ram(d + 2 + 14, 2);
    let sum = u16::from_le_bytes([past[0], past[1]]);
    assert_eq!(
        past[0], t.bytes[14],
        "the sum word's low byte is still in the variable"
    );
    refused(
        &mut c,
        &t,
        "cut to 15, noted 15 and the sum read past its end",
        (15, sum),
        false,
    );
    refused(
        &mut c,
        &t,
        "cut to 15, noted 15, the sum as noted",
        (15, SUM),
        false,
    );
}

twin!(
    a_proof_cut_to_15_bytes_is_refused_when_15_was_noted_on_the_stub,
    on_the_reference_os_a_proof_cut_to_15_bytes_is_refused_when_15_was_noted,
    a_proof_cut_to_15_bytes_is_refused_when_15_was_noted
);

/// With the magic changed the sum word is read where the check stopped, so a header whose bytes 10 to 15 are all the same
/// holds the noted sum wherever it is read from.
fn a_changed_magic_byte_is_refused_whatever_follows_it(real: bool) {
    for at in 0..4 {
        let mut t = target();
        t.bytes[10..16].fill(0x5A);
        let mut c = machine(real);
        create_all(&mut c, real, &population(Pos::Middle, &t));
        let what = format!("magic byte {at} changed");
        assert_eq!(
            note(&mut c, t.number, &what),
            (0, false, LEN, 0x5A5A),
            "{what}: the note"
        );
        flip(&mut c, &t, at);
        refused(&mut c, &t, &what, (LEN, 0x5A5A), false);
    }
}

twin!(
    a_changed_magic_byte_is_refused_whatever_follows_it_on_the_stub,
    on_the_reference_os_a_changed_magic_byte_is_refused_whatever_follows_it,
    a_changed_magic_byte_is_refused_whatever_follows_it
);

fn words_that_never_matched_delete_nothing(real: bool) {
    let (mut c, t) = planted(real);
    let (n, _) = (t.number, ());
    // The proofs one below and one above: 25 bytes with a sum of 2222h, and 19 bytes with 3333h.
    for (what, words) in [
        ("the words of another proof, 25 bytes", (25, 0x2222)),
        ("the length of another proof, the sum's own", (25, SUM)),
        ("the sum of another proof of the same length", (LEN, 0x3333)),
        ("the length's high byte off", (LEN + 256, SUM)),
        ("the length's low byte off", (LEN ^ 1, SUM)),
        ("the sum's low byte off", (LEN, SUM ^ 1)),
        ("the sum's high byte off", (LEN, SUM ^ 0x100)),
        ("the length and sum swapped", (SUM, LEN)),
    ] {
        refused(&mut c, &t, what, words, false);
    }
    let all = state(&mut c);
    let near = |d: i32| {
        let name = format!("MP{:04X}", (i32::from(n) + d) as u16);
        all.table[index_of(&all.table, &name)].len
    };
    assert_eq!((near(-1), near(1)), (25, LEN), "the neighbours' lengths");
}

twin!(
    words_that_never_matched_delete_nothing_on_the_stub,
    on_the_reference_os_words_that_never_matched_delete_nothing,
    words_that_never_matched_delete_nothing
);

/// The rule's edge: a step byte is not read, and a replacement with the same length and sum word is the proof that was noted.
fn what_the_sum_word_does_not_catch_is_deleted(real: bool) {
    for (what, replacement) in [
        ("a step byte changed, the sum word kept", None),
        (
            "replaced by another proof of the same length and sum",
            Some(proof_of(THEOREM, 1, SUM, 0x77)),
        ),
    ] {
        let (mut c, t) = planted(real);
        match replacement {
            None => flip(&mut c, &t, 17),
            Some(p) => {
                assert_ne!(p.bytes[16..], t.bytes[16..], "{what}: its steps differ");
                replace(&mut c, real, &p);
            }
        }
        let before = state(&mut c);
        point_op1_at(&mut c, "MCWORK");
        let run = traced(&mut c, "ts_delete", t.number, LEN, SUM, false);
        assert_eq!((run.back.status(), run.carry()), (0, false), "{what}");
        assert_find_then_delete(&run, t.number, what);
        assert_deleted(&before, &state(&mut c), &t.name(), usize::from(LEN), what);
    }
}

twin!(
    what_the_sum_word_does_not_catch_is_deleted_on_the_stub,
    on_the_reference_os_what_the_sum_word_does_not_catch_is_deleted,
    what_the_sum_word_does_not_catch_is_deleted
);

/// An archived variable whose entry sits where the Try page reads as a proof: the OS's find answers the address of its
/// record in flash, and what a routine reads there with the Try page mapped is the page's own bytes, from `tl_magic - 2`.
fn an_archived_variable_whose_record_reads_as_a_proof_is_refused(real: bool) {
    let want = built().label("tl_magic") - 2;
    let build = |filler: usize| {
        let mut c = machine(real);
        let t = target();
        create(&mut c, real, &Item::var("F", filler, 0xEE).archived());
        create(&mut c, real, &Item::proof(&t).archived());
        set_name(&mut c, &t.name());
        let at = entry_call(&mut c, "ts_os_find", crate::app::In::default());
        assert_eq!(at.regs.af & 1, 0, "the proof is there");
        assert_ne!(at.regs.bc >> 8, 0, "and archived");
        (c, t, at.regs.de)
    };
    let (_, _, probe) = build(200);
    let filler = 200 + usize::from(want - probe);
    assert!(
        filler < 16_000,
        "the filler fits the page: {filler} bytes for a record at {want:04X}h"
    );
    let (mut c, t, at) = build(filler);
    assert_eq!(
        at, want,
        "the record starts where the Try page's `MCTP` is, 2 before"
    );
    let page = c.m().read_flash(TRY_PAGE, usize::from(want - 0x4000), 20);
    assert_eq!(&page[2..6], b"MCTP", "what the routine would read there");
    let len = u16::from_le_bytes([page[0], page[1]]);
    let sum = u16::from_le_bytes([page[16], page[17]]);
    assert!(len >= 16, "a length the routine would accept: {len}");
    refused(
        &mut c,
        &t,
        "an archived record that reads as a proof",
        (len, sum),
        true,
    );
}

twin!(
    an_archived_variable_whose_record_reads_as_a_proof_is_refused_on_the_stub,
    on_the_reference_os_an_archived_variable_whose_record_reads_as_a_proof_is_refused,
    an_archived_variable_whose_record_reads_as_a_proof_is_refused
);

/// A refusal with interrupts on, an early one and a late one, leaves the machine as it was.
fn a_refusal_with_interrupts_on_keeps_the_state(real: bool) {
    for (change, words, early) in [
        ("removed", (LEN, SUM), true),
        ("the sum word's high byte changed", (LEN, SUM), false),
        ("nothing changed, called with nothing noted", (0, 0), false),
    ] {
        let (mut c, t) = planted(real);
        let (_, apply) = CHANGES
            .iter()
            .find(|k| k.0 == change)
            .expect("a change of that name");
        apply(&mut c, real, &t);
        let what = format!("{change}, interrupts on");
        refused_with(&mut c, &t, &what, words, early, true);
    }
}

twin!(
    a_refusal_with_interrupts_on_keeps_the_state_on_the_stub,
    on_the_reference_os_a_refusal_with_interrupts_on_keeps_the_state,
    a_refusal_with_interrupts_on_keeps_the_state
);
