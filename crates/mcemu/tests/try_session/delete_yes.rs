//! The delete that happens: ts_del_note's answers and ts_delete of a proof the screen asked about, on the stub OS and on the
//! reference OS. Exactly one entry goes, free RAM grows by its data and its overhead, every other variable keeps its bytes, and
//! the only OS calls are the find and the delete, in that order, with OP1 naming the proof.

use crate::delete_rig::*;
use crate::list_rig::{Plant, machine};
use crate::rig::Caller;
use crate::vars_rig::twin;

/// A case with its numbers stated: the proof's length, its sum word and what free RAM gains (the data, 2, 7 and 6).
struct Case {
    what: &'static str,
    pos: Pos,
    steps: usize,
    sum: u16,
    len: u16,
    grew: usize,
    damaged: bool,
}

const CASES: [Case; 11] = [
    case("first-made, 1 step", Pos::First, 1, 0x1D2C, 19, 34),
    case("first-made, 96 steps", Pos::First, 96, 0x6B01, 304, 319),
    case("a middle one, 1 step", Pos::Middle, 1, 0x8A47, 19, 34),
    case("a middle one, 96 steps", Pos::Middle, 96, 0x00FF, 304, 319),
    case("last-made, 1 step", Pos::Last, 1, 0xFF00, 19, 34),
    case("last-made, 96 steps", Pos::Last, 96, 0x1234, 304, 319),
    case("the only one, 1 step", Pos::Only, 1, 0x0101, 19, 34),
    case("the only one, 96 steps", Pos::Only, 96, 0xBEEF, 304, 319),
    case(
        "a middle one, no step, 16 bytes",
        Pos::Middle,
        0,
        0x7C31,
        16,
        31,
    ),
    case(
        "a middle one, 80 steps, 256 bytes",
        Pos::Middle,
        80,
        0xC0DE,
        256,
        271,
    ),
    Case {
        damaged: true,
        ..case(
            "a damaged one in the middle",
            Pos::Middle,
            4,
            0x5A5A,
            28,
            43,
        )
    },
];

const fn case(what: &'static str, pos: Pos, steps: usize, sum: u16, len: u16, grew: usize) -> Case {
    Case {
        what,
        pos,
        steps,
        sum,
        len,
        grew,
        damaged: false,
    }
}

impl Case {
    fn plant(&self) -> Plant {
        let mut p = proof_of(10, self.steps, self.sum, 0x40);
        if self.damaged {
            p.bytes[4] = 9;
            p.bytes[9] ^= 0x55;
        }
        assert_eq!(p.bytes.len(), usize::from(self.len), "{}", self.what);
        assert_eq!(&p.bytes[..4], b"MCTP");
        assert_eq!(p.bytes[14..16], self.sum.to_le_bytes());
        assert_eq!(self.grew, usize::from(self.len) + 2 + 7 + 6);
        p
    }
}

/// The neighbours of a middle one are the numbers one below and above it, right before and after it in the table and in memory;
/// `what` names the case.
fn assert_next_door(c: &mut Caller, t: &Plant, what: &str) {
    let table = state(c).table;
    let i = index_of(&table, &t.name());
    let near = |d: i32| format!("MP{:04X}", (i32::from(t.number) + d) as u16);
    assert_eq!(
        table[i - 1].name,
        near(-1).as_bytes(),
        "{what}: before in the table"
    );
    assert_eq!(
        table[i + 1].name,
        near(1).as_bytes(),
        "{what}: after in the table"
    );
    let (me, my_len) = data_of(c, &t.name());
    let (before, before_len) = data_of(c, &near(-1));
    let (after, _) = data_of(c, &near(1));
    assert_eq!(before + 2 + before_len, me, "{what}: before in memory");
    assert_eq!(me + 2 + my_len, after, "{what}: after in memory");
}

fn the_delete_removes_exactly_the_one_proof(real: bool) {
    for k in &CASES {
        let t = k.plant();
        let mut c = machine(real);
        create_all(&mut c, real, &population(k.pos, &t));
        if matches!(k.pos, Pos::Middle) {
            assert_next_door(&mut c, &t, k.what);
        }
        let before = state(&mut c);
        let (status, carry, bc, de) = note(&mut c, t.number, k.what);
        assert_eq!(
            (status, carry, bc, de),
            (0, false, k.len, k.sum),
            "{}",
            k.what
        );
        assert_eq!(
            state(&mut c),
            before,
            "{}: the note changed something",
            k.what
        );
        point_op1_at(&mut c, "MCWORK");
        let run = traced(&mut c, "ts_delete", t.number, k.len, k.sum, false);
        assert_eq!(
            (run.back.status(), run.carry()),
            (0, false),
            "{}: deleted",
            k.what
        );
        assert_find_then_delete(&run, t.number, k.what);
        let after = state(&mut c);
        assert_deleted(&before, &after, &t.name(), usize::from(k.len), k.what);
        assert_eq!(after.free - before.free, k.grew, "{}", k.what);
    }
}

twin!(
    a_delete_removes_exactly_the_one_proof_on_the_stub,
    on_the_reference_os_a_delete_removes_exactly_the_one_proof,
    the_delete_removes_exactly_the_one_proof
);

/// The note's answers for the variables around a proof, each from a seeded state, with the machine equal after each.
fn the_note_answers_each_case_and_changes_nothing(real: bool) {
    let t = CASES[2].plant();
    let mut c = machine(real);
    let named = |n: &str, mut i: Item| {
        i.name = n.into();
        i
    };
    let mut items = population(Pos::Middle, &t);
    items.extend([
        named("MP0F00", Item::var("", 0, 0x10)),
        named("MP0F0F", Item::var("", 15, 0x10)),
        named("MP0F10", Item::var("", 16, 0x10)),
        named("MP0FFF", Item::var("", 256, 0x10)),
        named("MP1000", Item::var("", 304, 0x10)),
        named("MP0F20", Item::var("", 20, 0x20).archived()),
        named("MP0F30", Item::program("", 30)),
    ]);
    create_all(&mut c, real, &items);
    let before = state(&mut c);
    let raw_before = raw(&mut c);
    // Each of the variables made with Item::var holds 0x10, 0x11, ... 0x14 repeating: the sum word at 14 is 0x1014.
    let want = [
        ("the proof", t.number, (0, false, 19, 0x8A47)),
        ("none of that name", 0x0F99, (1, true, 0, 0)),
        ("a program of that name only", 0x0F30, (1, true, 0, 0)),
        ("archived", 0x0F20, (2, true, 0, 0)),
        ("0 bytes", 0x0F00, (3, true, 0, 0)),
        ("15 bytes", 0x0F0F, (3, true, 0, 0)),
        ("16 bytes", 0x0F10, (0, false, 16, 0x1014)),
        ("256 bytes", 0x0FFF, (0, false, 256, 0x1014)),
        ("304 bytes", 0x1000, (0, false, 304, 0x1014)),
    ];
    for (what, number, (status, carry, bc, de)) in want {
        let seeded = if carry { 0xFE } else { 0xFF };
        let t = traced_with(&mut c, "ts_del_note", number, 0x1234, 0x5678, false, seeded);
        assert_find_only(&t, number, what);
        let got = (t.back.status(), t.carry());
        assert_eq!(got, (status, carry), "{what}: status and carry");
        if !carry {
            assert_eq!((t.back.regs.bc, t.back.regs.de), (bc, de), "{what}: BC, DE");
        }
        assert_eq!(state(&mut c), before, "{what}: the note changed a variable");
        assert_eq!(raw(&mut c), raw_before, "{what}: the note moved a byte");
    }
}

twin!(
    the_note_answers_each_case_and_changes_nothing_on_the_stub,
    on_the_reference_os_the_note_answers_each_case_and_changes_nothing,
    the_note_answers_each_case_and_changes_nothing
);

fn interrupts_are_as_they_were_at_entry(real: bool) {
    let t = CASES[2].plant();
    for ei in [false, true] {
        let mut c = machine(real);
        create_all(&mut c, real, &population(Pos::Middle, &t));
        let before = state(&mut c);
        let n = traced(&mut c, "ts_del_note", t.number, 0, 0, ei);
        assert_eq!(n.back.regs.bc, 19, "the note with interrupts {ei}");
        let d = traced(&mut c, "ts_delete", t.number, 19, 0x8A47, ei);
        assert_eq!(
            (d.back.status(), d.carry()),
            (0, false),
            "the delete with interrupts {ei}"
        );
        assert_deleted(
            &before,
            &state(&mut c),
            &t.name(),
            19,
            &format!("interrupts {ei}"),
        );
    }
}

twin!(
    interrupts_are_as_they_were_at_entry_to_the_note_and_the_delete_on_the_stub,
    on_the_reference_os_interrupts_are_as_they_were_at_entry_to_the_note_and_the_delete,
    interrupts_are_as_they_were_at_entry
);
