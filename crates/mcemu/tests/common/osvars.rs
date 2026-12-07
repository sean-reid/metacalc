//! The reference OS's variables seen from the host, by its own pointers and symbol table, and the
//! menu keys that move an AppVar to the archive and back. Included by the tests that run an app on
//! the reference OS and look at what it leaves in the OS's memory.

#![allow(dead_code)]

use crate::realos::*;

/// The OS's pointers, from ti83plus.inc. Creating an AppVar with a six-letter name moves pTemp,
/// OPBase and OPS down by its 13-byte entry and leaves progPtr; tempMem is the end of the
/// variables' data while an app runs.
pub const TEMP_MEM: u16 = 0x9820;
pub const FPS: u16 = 0x9824;
pub const OPS: u16 = 0x9828;
pub const P_TEMP: u16 = 0x982E;
pub const PROG_PTR: u16 = 0x9830;
pub const USER_MEM: u16 = 0x9D95;
pub const EDIT_CURSOR: u16 = 0x96F6;
pub const EDIT_TAIL: u16 = 0x96F8;
pub const SYM_TABLE: u16 = 0xFE66;
pub const APPVAR: u8 = 0x15;
/// The symbol table entry of a variable with a six-letter name.
pub const ENTRY: u16 = 13;
pub const KEY_2ND: u8 = 0x36;
pub const KEY_ADD: u8 = 0x0A;
pub const KEY_ALPHA: u8 = 0x30;
pub const KEY_ENTER: u8 = 0x09;
pub const KEY_MODE: u8 = 0x37;

/// The RAM page and offset of an address in the OS's map, whatever is paged in when the emulator
/// stops.
fn place(addr: usize) -> (u8, usize) {
    assert!((0x8000..0x1_0000).contains(&addr), "a RAM address");
    if addr < 0xC000 {
        (1, addr - 0x8000)
    } else {
        (0, addr - 0xC000)
    }
}

pub fn ram(os: &mut RealOs, addr: u16, len: usize) -> Vec<u8> {
    (usize::from(addr)..usize::from(addr) + len)
        .map(|a| {
            let (page, at) = place(a);
            os.m.ram_page(page)[at]
        })
        .collect()
}

pub fn poke(os: &mut RealOs, addr: u16, bytes: &[u8]) {
    for (a, &b) in (usize::from(addr)..).zip(bytes) {
        let (page, at) = place(a);
        os.m.ram_page(page)[at] = b;
    }
}

pub fn word(os: &mut RealOs, addr: u16) -> u16 {
    let b = ram(os, addr, 2);
    u16::from_le_bytes([b[0], b[1]])
}

/// Bytes of RAM free for variables: what _EnoughMem accepts.
pub fn free_ram(os: &mut RealOs) -> u16 {
    word(os, OPS) + 1 - word(os, FPS)
}

/// A symbol table entry. The table runs down from symTable: 9-byte entries with three name
/// bytes as far as progPtr, then entries with a name length as far as pTemp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub ty: u8,
    pub t2: u8,
    pub version: u8,
    /// 0 in RAM, else the flash page of the archived variable.
    pub page: u8,
    pub addr: u16,
    pub name: Vec<u8>,
}

pub fn entries(os: &mut RealOs) -> Vec<Entry> {
    let (named, low) = (word(os, PROG_PTR), word(os, P_TEMP));
    let mut at = SYM_TABLE;
    let mut out = vec![];
    while at > low {
        let b = ram(os, at - 6, 7);
        let len = if at > named { 3 } else { u16::from(b[0]) };
        let skip = if at > named { 5 } else { 6 };
        let mut name = ram(os, at - skip - len, usize::from(len));
        name.reverse();
        out.push(Entry {
            ty: b[6],
            t2: b[5],
            version: b[4],
            page: b[1],
            addr: u16::from_le_bytes([b[3], b[2]]),
            name,
        });
        at -= skip + 1 + len;
        assert!(
            at >= named || out.len() > 1,
            "the fixed entries end at progPtr"
        );
    }
    assert_eq!(at, low, "the entries end at pTemp");
    out
}

pub fn find(os: &mut RealOs, ty: u8, name: &str) -> Option<Entry> {
    entries(os)
        .into_iter()
        .find(|e| e.ty == ty && e.name == name.as_bytes())
}

/// The bytes of the AppVar `name` after its size word, from RAM or from the archive, and whether
/// it is archived.
pub fn appvar_data(os: &mut RealOs, name: &str) -> Option<(Vec<u8>, bool)> {
    let e = find(os, APPVAR, name)?;
    if e.page == 0 {
        let size = usize::from(word(os, e.addr));
        return Some((ram(os, e.addr + 2, size), false));
    }
    // An archived variable's size word follows 9 bytes, the name length and the name.
    let at = archived_size_at(&e, name);
    let size = os.m.read_flash(e.page, at, 2);
    let size = usize::from(u16::from_le_bytes([size[0], size[1]]));
    Some((os.m.read_flash(e.page, at + 2, size), true))
}

/// Writes `bytes` into the RAM AppVar `name` from `offset` bytes after its size word, where the
/// symbol table says it is.
pub fn poke_appvar(os: &mut RealOs, name: &str, offset: usize, bytes: &[u8]) {
    let e = find(os, APPVAR, name).expect("the variable exists");
    assert_eq!(e.page, 0, "the variable is in RAM");
    poke(os, e.addr + 2 + offset as u16, bytes);
}

/// Where in its flash page the size word of the archived AppVar `name` stands.
pub fn archived_size_at(e: &Entry, name: &str) -> usize {
    usize::from(e.addr) - 0x4000 + 10 + name.len()
}

/// 2nd MEM, Mem Mgmt/Del, AppVars, ENTER on the first one, 2nd QUIT: what a user does to move
/// an AppVar to the archive or back.
pub fn toggle_archive_in_the_memory_menu(os: &mut RealOs) {
    for key in [KEY_2ND, KEY_ADD, KEY_2, KEY_ALPHA, KEY_APPS] {
        os.tap(key, 150, 600);
    }
    os.tap(KEY_ENTER, 150, 2500);
    os.tap(KEY_2ND, 150, 600);
    os.tap(KEY_MODE, 150, 1500);
}
