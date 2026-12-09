//! What a key, a power event or a screen on My proofs must leave alone, read from the machine the app runs on: every variable's
//! bytes, the flash pages of each archived one, the OS's pointers and the symbol table's bytes, the session bytes and the free
//! RAM. The screen's own buffers are not in it: they change with every frame.

use crate::theorem_rig::*;
use crate::try_screen::{Vars, same_vars, variables, word};

const FPS: u16 = 0x9828;
const P_TEMP: u16 = 0x982E;
const PROG_PTR: u16 = 0x9830;
const SYM_TABLE: u16 = 0xFE66;
const OPS: u16 = 0x9824;
/// ts_flag and the session's other bytes, from `ts_lib`.
const SESSION: usize = 9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snap {
    pub vars: Vars,
    pub flash: Vec<(Vec<u8>, Vec<u8>)>,
    pub pointers: Vec<u16>,
    pub table: Vec<u8>,
    /// Each named entry's type, name and flash page: what the table says without the addresses the OS moves.
    pub entries: Vec<(u8, Vec<u8>, u8)>,
    pub session: Vec<u8>,
}

pub fn snap(w: &mut Walker) -> Snap {
    let vars = variables(w);
    let session = {
        let at = w.list.run.shell.app.label("ts_lib");
        w.list.run.shell.app.peek(at, SESSION)
    };
    let m = w.list.run.m();
    let (named, low) = (word(m, PROG_PTR), word(m, P_TEMP));
    let (mut at, mut flash, mut entries) = (SYM_TABLE, Vec::new(), Vec::new());
    while at > low {
        let b = m.read_ram(at - 6, 7);
        if at > named {
            at -= 9;
            continue;
        }
        let len = u16::from(b[0]);
        entries.push((b[6], m.read_ram(at - 6 - len, usize::from(len)), b[1]));
        if b[1] != 0 {
            let name = m.read_ram(at - 6 - len, usize::from(len));
            let pages: Vec<u8> = [b[1], b[1] + 1]
                .iter()
                .flat_map(|&p| m.read_flash(p, 0, 0x4000))
                .collect();
            flash.push((name, pages));
        }
        at -= 7 + len;
    }
    Snap {
        vars,
        flash,
        pointers: [FPS, OPS, P_TEMP, PROG_PTR].map(|a| word(m, a)).to_vec(),
        table: m.read_ram(low, usize::from(SYM_TABLE + 1 - low)),
        entries,
        session,
    }
}

/// `now` is `before`, with the variable and the table named in the first failing part.
#[track_caller]
pub fn same(what: &str, now: &Snap, before: &Snap) {
    same_vars(what, &now.vars, &before.vars);
    assert_eq!(now.flash, before.flash, "{what}: the archived variables");
    assert_eq!(now.pointers, before.pointers, "{what}: the OS's pointers");
    assert_eq!(now.table, before.table, "{what}: the symbol table");
    assert_eq!(now.session, before.session, "{what}: the session bytes");
}

/// `now` is `before` with the AppVar `name` gone and nothing else changed: the other variables' bytes, the archive and the
/// session are equal, and the count is one less.
#[track_caller]
pub fn only_gone(what: &str, now: &Snap, before: &Snap, name: &str) {
    let gone = |v: &(u8, Vec<u8>, Vec<u8>)| !v.1.iter().rev().eq(name.as_bytes());
    let held: Vec<_> = before.vars.0.iter().filter(|v| gone(v)).cloned().collect();
    assert_eq!(
        held.len() + 1,
        before.vars.0.len(),
        "{what}: the variable was held"
    );
    let named = |v: &[(u8, Vec<u8>, Vec<u8>)]| -> Vec<(u8, Vec<u8>)> {
        v.iter().map(|v| (v.0, v.1.clone())).collect()
    };
    assert_eq!(
        named(&now.vars.0),
        named(&held),
        "{what}: the variables by type and name"
    );
    same_vars(
        &format!("{what}: every other variable is as it was"),
        &(now.vars.0.clone(), 0),
        &(held, 0),
    );
    assert_eq!(now.flash, before.flash, "{what}: the archive");
    assert_eq!(now.session, before.session, "{what}: the session bytes");
    assert!(now.vars.1 > before.vars.1, "{what}: the free RAM grew");
}
