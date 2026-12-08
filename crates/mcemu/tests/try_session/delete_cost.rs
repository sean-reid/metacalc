//! The stack ts_del_note and ts_delete take on both OSes, exactly, and what they cost on the reference OS at 6 MHz.

use crate::delete_rig::*;
use crate::list_rig::{Plant, machine};
use crate::rig::Caller;
use crate::vars_rig::*;

const SUM: u16 = 0x8A47;
const LEN: u16 = 19;

fn target() -> Plant {
    proof_of(10, 1, SUM, 0x40)
}

/// The target in the middle of its population, an archived variable, a short one and a foreign one of 19 bytes.
fn world(real: bool) -> (Caller, Plant) {
    let t = target();
    let mut c = machine(real);
    let mut items = population(Pos::Middle, &t);
    let mut named = |n: &str, i: Item| {
        let mut i = i;
        i.name = n.into();
        items.push(i);
    };
    named("MP0F0F", Item::var("", 15, 0x10));
    named("MP0F20", Item::var("", 20, 0x20).archived());
    named("MP0F40", Item::var("", 19, 0x30));
    create_all(&mut c, real, &items);
    (c, t)
}

fn depth(c: &mut Caller, label: &str, number: u16, words: (u16, u16)) -> u16 {
    point_op1_at(c, "MCWORK");
    let run = traced_with(c, label, number, words.0, words.1, false, 0xFE);
    assert!(!run.os_calls.is_empty(), "{label}: it reached the OS");
    run.stack
}

/// The stack of each path, the caller's return address counted, in the order the paths are tried; the delete is last.
fn the_stack_of_each_path_is_the_headers(real: bool) {
    let (mut c, t) = world(real);
    let n = t.number;
    let paths: [(&str, &str, u16, (u16, u16)); 11] = [
        ("note, a proof", "ts_del_note", n, (0, 0)),
        ("note, absent", "ts_del_note", 0x0F99, (0, 0)),
        ("note, archived", "ts_del_note", 0x0F20, (0, 0)),
        ("note, 15 bytes", "ts_del_note", 0x0F0F, (0, 0)),
        ("delete, absent", "ts_delete", 0x0F99, (LEN, SUM)),
        ("delete, archived", "ts_delete", 0x0F20, (20, SUM)),
        ("delete, the length", "ts_delete", n, (LEN + 1, SUM)),
        ("delete, not MCTP", "ts_delete", 0x0F40, (LEN, 0x2010)),
        ("delete, the sum", "ts_delete", n, (LEN, SUM ^ 0x100)),
        ("delete, the sum's low byte", "ts_delete", n, (LEN, SUM ^ 1)),
        ("delete, deleted", "ts_delete", n, (LEN, SUM)),
    ];
    let want = if real { REAL } else { STUB };
    let got: Vec<u16> = paths.iter().map(|p| depth(&mut c, p.1, p.2, p.3)).collect();
    println!("{} OS stack: {got:?}", os_name(real));
    assert_eq!(got.len(), want.len(), "a figure for every path");
    for ((path, got), want) in paths.iter().zip(&got).zip(want) {
        assert_eq!(*got, want, "{}", path.0);
    }
}

/// The bytes of stack of each path above, on the stub OS and on the reference OS.
const STUB: [u16; 11] = [18, 18, 18, 18, 22, 22, 22, 22, 22, 22, 22];
const REAL: [u16; 11] = [32, 32, 32, 32, 36, 36, 36, 36, 36, 36, 36];

twin!(
    the_stack_of_each_path_is_the_headers_on_the_stub,
    on_the_reference_os_the_stack_of_each_path_is_the_headers,
    the_stack_of_each_path_is_the_headers
);

/// A first-made proof of `len` bytes under 15 more proofs and an MCWORK of the real size: a delete moves all of it.
fn heavy(len: usize) -> (Caller, Plant) {
    let steps = (len - 16) / 3;
    let t = proof_of(10, steps, SUM, 0x40);
    let mut c = machine(true);
    let mut items = vec![Item::proof(&t)];
    for k in 11..26 {
        let mut p = proof_of(1, 3, 0x2222, 0x11);
        p.number = k;
        items.push(Item::proof(&p));
    }
    items.push(Item::var("MCWORK", WORK, 0x70));
    create_all(&mut c, true, &items);
    (c, t)
}

fn t_states(c: &mut Caller, label: &str, number: u16, words: (u16, u16), f: u8) -> u32 {
    point_op1_at(c, "MCWORK");
    traced_with(c, label, number, words.0, words.1, false, f)
        .back
        .tstates
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_cost_on_the_reference_os() {
    let (mut c, t) = heavy(19);
    let note = t_states(&mut c, "ts_del_note", t.number, (0, 0), 0xFF);
    let absent = t_states(&mut c, "ts_delete", 0x0F99, (LEN, SUM), 0xFE);
    let early = t_states(&mut c, "ts_delete", t.number, (LEN + 1, SUM), 0xFE);
    let refusal = t_states(&mut c, "ts_delete", t.number, (LEN, SUM ^ 0x100), 0xFE);
    let small = t_states(&mut c, "ts_delete", t.number, (LEN, SUM), 0xFF);
    let (mut c, t) = heavy(304);
    let large = t_states(&mut c, "ts_delete", t.number, (304, SUM), 0xFF);
    println!(
        "note {note} absent {absent} early {early} refusal {refusal} small {small} large {large}"
    );
    assert!(
        refusal > early + 100,
        "the refusal at the sum is the slow one: {refusal} against {early}"
    );
    assert!(
        small > 250_000 && large > 250_000,
        "the delete moves what lies above it: {small}, {large}"
    );
    for (what, measured, header) in [
        ("ts_del_note", note, COST[0]),
        ("ts_delete, 19 bytes", small, COST[1]),
        ("ts_delete, 304 bytes", large, COST[2]),
        ("ts_delete, the refusal at the sum", refusal, COST[3]),
        ("ts_delete, an absent proof", absent, COST[4]),
        ("ts_delete, the refusal at the length", early, COST[5]),
    ] {
        pinned(what, measured, header);
    }
}

/// The figures of the header of try_delete.inc, in T-states at 6 MHz.
const COST: [u32; 6] = [6_486, 268_338, 268_322, 7_007, 15_869, 6_582];
