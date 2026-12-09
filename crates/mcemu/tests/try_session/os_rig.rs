//! What the tests that archive, delete in flash or measure a stack share: the calls the thin routines of the entry page cannot
//! make from the rig's stack.

use crate::app::In;
use crate::realos::BASE;
use crate::rig::*;
use crate::vars_rig::*;

const ARC: [u8; 4] = [0xEF, 0xD8, 0x4F, 0xC9];
const ARC_AT: u16 = 0x8992;
/// A stack in bank C: the OS resets the calculator when a call that writes flash runs with the stack below C000h.
const BANK_C_STACK: u16 = 0xFFC0;

/// The bytes a watched call wrote below the stack's top, the caller's return address counted.
pub fn stack_depth(back: &Back) -> u16 {
    let low = STACK_TOP - STACK_ROOM;
    back.writes
        .iter()
        .map(|w| w.addr)
        .filter(|a| (low..STACK_TOP).contains(a))
        .min()
        .map_or(0, |a| STACK_TOP - a)
}

/// Archives the AppVar `name` on either OS.
pub fn archive(c: &mut Caller, real: bool, name: &str) {
    if !real {
        c.m().archive_var(name);
        return;
    }
    set_name(c, name);
    c.m().load_ram(ARC_AT, &ARC);
    let stack = c.app.stack;
    c.app.stack = BANK_C_STACK;
    c.call_at(
        BASE,
        ARC_AT,
        "_Arc_Unarc",
        In::default(),
        0x1111,
        true,
        false,
    );
    c.app.stack = stack;
}

/// Deletes the archived AppVar `name` through the thin routines, with the stack the OS needs for a delete in flash.
pub fn delete_archived(c: &mut Caller, name: &str) {
    set_name(c, name);
    let found = entry_call(c, "ts_os_find", In::default());
    assert_eq!(found.regs.af & 1, 0, "{name} is there");
    assert_ne!(found.regs.bc >> 8, 0, "{name} is archived");
    let input = In {
        de: found.regs.de,
        hl: found.regs.hl,
        bc: found.regs.bc,
        ..In::default()
    };
    let stack = c.app.stack;
    c.app.stack = BANK_C_STACK;
    c.call(BASE, "ts_os_delete", input, 0x1111, true, false);
    c.app.stack = stack;
}

/// Makes `bytes` the variable `name` and archives it after a filler sized so that its size word lies at `size_word` in
/// flash, which is past 7FFFh for an address of 8000h or more, where its entry continues on the next page. A fresh machine
/// only: the filler is the first archived variable. Out: the entry's page and the size word's address, as the entry says.
pub fn archive_straddling(
    c: &mut Caller,
    real: bool,
    name: &str,
    bytes: &[u8],
    size_word: u16,
) -> (u8, u16) {
    let fill = usize::from(size_word) - if real { 0x401E } else { 0x401D };
    make(c, "F", fill, 0xEE);
    archive(c, real, "F");
    make(c, name, bytes.len(), 0);
    let at = entry_of(c, name).3;
    c.m().load_ram(at + 2, bytes);
    archive(c, real, name);
    set_name(c, name);
    let found = entry_call(c, "ts_os_find", In::default());
    assert_eq!(found.regs.af & 1, 0, "{name} is there");
    let (page, de, len) = (
        (found.regs.bc >> 8) as u8,
        found.regs.de,
        found.regs.bc & 0xFF,
    );
    assert_eq!(
        de + 10 + len,
        size_word,
        "the size word is where the test put it"
    );
    (page, de)
}
