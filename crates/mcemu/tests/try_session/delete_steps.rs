//! Two steps of ts_delete that the answers alone do not show: that an absent find is by itself enough to refuse, and that the
//! delete is handed the registers the find gave, B clear. Each stops the call at an instruction and reads or sets the registers.

use crate::app::{In, TRY_PAGE};
use crate::delete_rig::*;
use crate::list_rig::{Plant, machine};
use crate::realos::BASE;
use crate::rig::{Caller, Pause};
use crate::vars_rig::*;
use mcemu::Regs;
use std::cell::Cell;
use std::rc::Rc;

const SUM: u16 = 0x8A47;
const LEN: u16 = 19;
const ABSENT: u16 = 0x0F99;

fn target() -> Plant {
    let p = proof_of(10, 1, SUM, 0x40);
    assert_eq!(p.bytes.len(), usize::from(LEN));
    assert_eq!(p.bytes[14..16], SUM.to_le_bytes());
    p
}

/// The entry and the data address of the AppVar `name`, from the symbol table.
fn where_is(c: &mut Caller, name: &str) -> (u16, u16) {
    let found = entries(c)
        .into_iter()
        .find(|e| e.1 == APPVAR && e.2 == name.as_bytes())
        .unwrap_or_else(|| panic!("{name} is there"));
    (found.0, found.3)
}

/// What the OS's find answers for the proof `name`, with the machine left as it was.
fn find_of(c: &mut Caller, name: &str) -> Regs {
    set_name(c, name);
    let back = entry_call(c, "ts_os_find", In::default());
    assert_eq!(back.regs.af & 1, 0, "{name} is found");
    back.regs
}

fn pause(page: u8, at: u16, with: impl FnOnce(&mut Regs) + 'static) -> Pause {
    Pause {
        page,
        at,
        with: Box::new(with),
    }
}

/// An absent number leaves the find's carry set and nothing else says no: a second proof, with the length and the sum word
/// that were noted, is what the registers name at the instruction after the find, with B clear. The answer is the refusal
/// and the second proof is still there.
fn an_absent_find_alone_refuses(real: bool) {
    let second = target();
    let mut c = machine(real);
    create_all(&mut c, real, &population(Pos::Middle, &second));
    let (status, carry, _, _) = note(&mut c, ABSENT, "the number is absent");
    assert_eq!((status, carry), (1, true), "no variable of that number");
    let found = find_of(&mut c, &second.name());
    let (entry, data) = where_is(&mut c, &second.name());
    assert_eq!(
        (found.hl, found.de, found.bc >> 8),
        (entry, data, 0),
        "what a find of the second proof gives"
    );
    let (state_before, raw_before) = (state(&mut c), raw(&mut c));
    point_op1_at(&mut c, "MCWORK");
    let reached = Rc::new(Cell::new(false));
    let seen = reached.clone();
    let at = c.app.label("td_found");
    c.pauses.push(pause(TRY_PAGE, at, move |r| {
        assert_eq!(r.af & 1, 1, "the find of an absent number sets carry");
        r.bc &= 0x00FF;
        r.de = data;
        r.hl = entry;
        seen.set(true);
    }));
    let what = "an absent find, the registers of the second proof";
    let run = traced_with(&mut c, "ts_delete", ABSENT, LEN, SUM, false, 0xFE);
    assert!(reached.get(), "{what}: the call stopped after the find");
    assert_eq!(
        (run.back.status(), run.carry()),
        (1, true),
        "{what}: the refusal"
    );
    assert_find_only(&run, ABSENT, what);
    assert_eq!(state(&mut c), state_before, "{what}: the variables");
    assert_eq!(raw(&mut c), raw_before, "{what}: the table and the heap");
    let table = state(&mut c).table;
    assert_eq!(
        table[index_of(&table, &second.name())].len,
        LEN,
        "{what}: the second proof is still there"
    );
}

twin!(
    an_absent_find_alone_refuses_on_the_stub,
    on_the_reference_os_an_absent_find_alone_refuses,
    an_absent_find_alone_refuses
);

/// At the delete's bcall B is clear and DE and HL are what the find gave, read at the two points.
fn the_delete_is_handed_what_the_find_gave(real: bool) {
    for (what, pos) in [
        ("a middle proof", Pos::Middle),
        ("the first made", Pos::First),
        ("the only one", Pos::Only),
    ] {
        let t = target();
        let mut c = machine(real);
        create_all(&mut c, real, &population(pos, &t));
        let (entry, data) = where_is(&mut c, &t.name());
        let before = state(&mut c);
        point_op1_at(&mut c, "MCWORK");
        let find: Rc<Cell<Option<Regs>>> = Rc::default();
        let delete: Rc<Cell<Option<Regs>>> = Rc::default();
        let (find_seen, find_read, delete_seen) = (find.clone(), find.clone(), delete.clone());
        let find_at = c.app.label("td_found");
        let delete_at = c.app.label("ts_os_delete");
        c.pauses.push(pause(TRY_PAGE, find_at, move |r| {
            assert_eq!(
                (r.hl, r.de, r.bc >> 8),
                (entry, data, 0),
                "{what}: the find's registers are the entry, the data and page 0"
            );
            find_seen.set(Some(*r));
        }));
        c.pauses.push(pause(BASE, delete_at, move |r| {
            let find = find_read.get().expect("the find was seen");
            assert_eq!(r.bc >> 8, 0, "{what}: B at the delete");
            assert_eq!(r.de, find.de, "{what}: DE at the delete");
            assert_eq!(r.hl, find.hl, "{what}: HL at the delete");
            delete_seen.set(Some(*r));
        }));
        let run = traced(&mut c, "ts_delete", t.number, LEN, SUM, false);
        assert!(
            find.get().is_some() && delete.get().is_some(),
            "{what}: both points were reached"
        );
        assert_eq!((run.back.status(), run.carry()), (0, false), "{what}");
        assert_find_then_delete(&run, t.number, what);
        assert_deleted(&before, &state(&mut c), &t.name(), usize::from(LEN), what);
    }
}

twin!(
    the_delete_is_handed_what_the_find_gave_on_the_stub,
    on_the_reference_os_the_delete_is_handed_what_the_find_gave,
    the_delete_is_handed_what_the_find_gave
);
