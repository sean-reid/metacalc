//! MCWORK and the proof's log on the reference OS: the routines of try_session.inc against the
//! OS's own symbol table and free memory, by snapshots of every variable before and after.

use crate::app::{Built, In, KERNEL_PAGE, around};
use crate::realos::BASE;
use crate::rig::*;
use crate::support::{pack_all, parse};
use std::sync::OnceLock;

const OP1: u16 = 0x8478;
const FPS: u16 = 0x9824;
const OPS: u16 = 0x9828;
const P_TEMP: u16 = 0x982E;
const PROG_PTR: u16 = 0x9830;
const SYM_TABLE: u16 = 0xFE66;
const APPVAR: u8 = 0x15;
const OVERHEAD: usize = 15;
const NEW_NEEDS: usize = 7670 + 304 + 2 * OVERHEAD + 1;
const SAVED_NEEDS: usize = 7670 + OVERHEAD + 1;

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        around(
            "try-vars",
            &pack_all(&parse(
                "$c wff |- $. $v ph $. wph $f wff ph $. ax $a |- ph $.",
            )),
        )
    })
}

/// A variable as the OS holds it: its type, name, and the bytes after its size word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Var {
    pub ty: u8,
    pub name: Vec<u8>,
    pub data: Vec<u8>,
}

/// Every variable in the symbol table, in its order, and the free bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub vars: Vec<Var>,
    pub free: usize,
}

fn word(c: &mut Caller, at: u16) -> u16 {
    let b = c.m().read_ram(at, 2);
    u16::from_le_bytes([b[0], b[1]])
}

pub fn free(c: &mut Caller) -> usize {
    usize::from(word(c, OPS) + 1 - word(c, FPS))
}

/// The entry's top address, the type, the name and the data pointer of each entry.
fn entries(c: &mut Caller) -> Vec<(u16, u8, Vec<u8>, u16)> {
    let (named, low) = (word(c, PROG_PTR), word(c, P_TEMP));
    let mut at = SYM_TABLE;
    let mut out = Vec::new();
    while at > low {
        let b = c.m().read_ram(at - 6, 7);
        if at > named {
            at -= 9;
            continue;
        }
        let len = u16::from(b[0]);
        let mut name = c.m().read_ram(at - 6 - len, usize::from(len));
        name.reverse();
        out.push((at, b[6], name, u16::from_le_bytes([b[3], b[2]])));
        at -= 7 + len;
    }
    assert_eq!(at, low, "the entries end at pTemp");
    out
}

pub fn snapshot(c: &mut Caller) -> Snapshot {
    let vars = entries(c)
        .into_iter()
        .map(|(_, ty, name, addr)| {
            let size = usize::from(word(c, addr));
            Var {
                ty,
                name,
                data: c.m().read_ram(addr + 2, size),
            }
        })
        .collect();
    Snapshot {
        vars,
        free: free(c),
    }
}

fn set_name(c: &mut Caller, name: &str) {
    let mut b = vec![APPVAR];
    b.extend(name.as_bytes());
    b.push(0);
    c.m().load_ram(OP1, &b);
}

fn entry_call(c: &mut Caller, label: &str, input: In) -> crate::rig::Back {
    c.call(BASE, label, input, 0x1111, false, false)
}

/// Makes the AppVar `name` of `size` bytes through the entry page's thin routine.
pub fn make(c: &mut Caller, name: &str, size: usize, fill: u8) {
    set_name(c, name);
    let back = entry_call(
        c,
        "ts_os_create",
        In {
            hl: size as u16,
            ..In::default()
        },
    );
    let de = back.regs.de;
    c.m().load_ram(de + 2, &vec![fill; size]);
}

/// Deletes the AppVar `name` through the thin routines.
pub fn delete(c: &mut Caller, name: &str) {
    set_name(c, name);
    let found = entry_call(c, "ts_os_find", In::default());
    assert_eq!(found.regs.af & 1, 0, "{name} is there");
    entry_call(
        c,
        "ts_os_delete",
        In {
            de: found.regs.de,
            hl: found.regs.hl,
            bc: found.regs.bc,
            ..In::default()
        },
    );
}

/// Makes a filler so that exactly `want` bytes are free.
pub fn leave_free(c: &mut Caller, want: usize) {
    let now = free(c);
    assert!(
        now >= want + OVERHEAD + 1,
        "{now} bytes free, {want} wanted"
    );
    make(c, "FILLER", now - want - OVERHEAD, 0xEE);
    assert_eq!(
        free(c),
        want,
        "the filler left exactly the free RAM asked for"
    );
}

fn kernel_call(c: &mut Caller, label: &str, a: u8, hl: u16) -> crate::rig::Back {
    let input = In {
        a,
        hl,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
    };
    c.call(KERNEL_PAGE, label, input, 0x1111, false, false)
}

fn carry(b: &crate::rig::Back) -> bool {
    b.regs.af & 1 == 1
}

/// A log of `len` bytes: a header whose count word says `steps`, then marker bytes.
fn log_bytes(len: usize, steps: u16) -> Vec<u8> {
    let mut b: Vec<u8> = (0..len).map(|i| 0x30 + (i % 7) as u8).collect();
    b[12..14].copy_from_slice(&steps.to_le_bytes());
    b
}

fn real() -> Caller {
    Caller::on_real_os(built())
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_new_proof_is_made_at_exactly_8005_bytes_free_and_refused_at_8004_with_nothing_made() {
    for (want, ok) in [(NEW_NEEDS, true), (NEW_NEEDS - 1, false)] {
        let mut c = real();
        leave_free(&mut c, want);
        let before = snapshot(&mut c);
        let back = kernel_call(&mut c, "ts_open", 0xA5, 0x0001);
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
                    (b"MCWORK", 7670),
                    (b"MP0001", 304)
                ],
                "the workspace is made first and the log after it"
            );
            println!("ts_open new: {} T-states", back.tstates);
        } else {
            assert_eq!(back.status(), 3, "no memory");
            assert!(carry(&back));
            assert_eq!(after, before, "a refusal makes and changes nothing");
        }
    }
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_saved_proof_needs_7686_bytes_free_and_a_short_log_is_grown_to_304_before_the_workspace() {
    for (log_len, want, ok) in [
        (304, SAVED_NEEDS, true),
        (304, SAVED_NEEDS - 1, false),
        (100, SAVED_NEEDS + 204, true),
        (100, SAVED_NEEDS + 203, false),
    ] {
        let mut c = real();
        make(&mut c, "MP0002", log_len, 0);
        let bytes = log_bytes(log_len, 3);
        let log_at = entries(&mut c).iter().find(|e| e.2 == b"MP0002").unwrap().3;
        c.m().load_ram(log_at + 2, &bytes);
        leave_free(&mut c, want);
        let before = snapshot(&mut c);
        let back = kernel_call(&mut c, "ts_open", 0xA5, 0x0002);
        let after = snapshot(&mut c);
        if ok {
            assert_eq!(back.status(), 1, "saved");
            assert_eq!(back.regs.bc, log_len as u16, "BC is the length found");
            let log = after.vars.iter().find(|v| v.name == b"MP0002").unwrap();
            assert_eq!(log.data.len(), 304);
            assert_eq!(
                log.data[..log_len],
                bytes[..],
                "the saved bytes are unharmed"
            );
            let work = after.vars.iter().find(|v| v.name == b"MCWORK").unwrap();
            assert_eq!(work.data.len(), 7670);
            assert_eq!(after.free, 1);
            println!("ts_open saved ({log_len}): {} T-states", back.tstates);
        } else {
            assert_eq!(back.status(), 3);
            assert_eq!(
                after, before,
                "a refusal leaves the log and everything as it was"
            );
        }
    }
}

fn entry_of(c: &mut Caller, name: &str) -> (u16, u8, Vec<u8>, u16) {
    entries(c)
        .into_iter()
        .find(|e| e.2 == name.as_bytes())
        .unwrap_or_else(|| panic!("{name} is there"))
}

/// A session open on theorem `n` over a free RAM of `free`, the log filled by `log_bytes`.
fn opened(free_bytes: usize, n: u16, steps: u16) -> Caller {
    let mut c = real();
    leave_free(&mut c, free_bytes);
    assert_eq!(kernel_call(&mut c, "ts_open", 0xA5, n).status(), 0);
    let at = entry_of(&mut c, &format!("MP{n:04X}")).3;
    c.m().load_ram(at + 2, &log_bytes(304, steps));
    c
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_close_deletes_the_workspace_and_cuts_the_log_to_16_plus_3_a_step_and_twice_is_the_same() {
    for steps in [1u16, 2, 96] {
        let mut c = opened(NEW_NEEDS + 5000, 0x0A3F, steps);
        let open = snapshot(&mut c);
        let back = kernel_call(&mut c, "ts_close", 0xA5, 0xBEEF);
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
        assert_eq!(done.free, open.free + 7670 + OVERHEAD + (304 - len));
        println!("ts_close ({steps} steps): {} T-states", back.tstates);
        let again = kernel_call(&mut c, "ts_close", 0xA5, 0xBEEF);
        assert_eq!(snapshot(&mut c), done, "a second close changes nothing");
        println!("ts_close with no session: {} T-states", again.tstates);
    }
    let mut c = opened(NEW_NEEDS + 5000, 7, 0);
    kernel_call(&mut c, "ts_close", 0xA5, 0xBEEF);
    let done = snapshot(&mut c);
    assert!(
        done.vars
            .iter()
            .all(|v| v.name != b"MCWORK" && v.name != b"MP0007"),
        "a log with no step is deleted too"
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_close_with_no_session_deletes_only_a_leftover_workspace_and_the_putaway_path_closes_a_session()
{
    let mut c = real();
    make(&mut c, "MP0009", 40, 0x11);
    make(&mut c, "MCWORK", 7670, 0x22);
    let before = snapshot(&mut c);
    kernel_call(&mut c, "ts_close", 0xA5, 0xBEEF);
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
    let mut c = opened(NEW_NEEDS + 5000, 0x0A3F, 2);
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
    println!("app_putaway with a session: {} T-states", back.tstates);
    let again = entry_call(&mut c, "app_putaway", In::default());
    assert_eq!(snapshot(&mut c), done, "putaway twice");
    println!("app_putaway with none: {} T-states", again.tstates);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_find_gives_the_moved_addresses_with_both_variables_unharmed() {
    let mut c = real();
    make(&mut c, "BELOW1", 50, 0x01);
    let mut c2 = opened(NEW_NEEDS + 3000, 0x0102, 2);
    let _ = &mut c;
    let (w_old, log_old) = (
        entry_of(&mut c2, "MCWORK").3 + 2,
        entry_of(&mut c2, "MP0102").3 + 2,
    );
    c2.m().load_ram(w_old, &vec![0x6C; 7670]);
    let found = kernel_call(&mut c2, "ts_find", 0, 0);
    assert_eq!((found.status(), carry(&found)), (0, false));
    assert_eq!(
        (found.regs.hl, found.regs.de, found.regs.bc),
        (w_old, log_old, 304)
    );
    make(&mut c2, "ABOVE1", 30, 0x02);
    delete(&mut c2, "FILLER");
    let moved = kernel_call(&mut c2, "ts_find", 0, 0);
    assert_ne!(
        moved.regs.hl, w_old,
        "deleting a variable below moved the workspace"
    );
    assert_eq!(moved.regs.hl, entry_of(&mut c2, "MCWORK").3 + 2);
    assert_eq!(moved.regs.de, entry_of(&mut c2, "MP0102").3 + 2);
    assert_eq!(
        c2.m().read_ram(moved.regs.hl, 7670),
        vec![0x6C; 7670],
        "the workspace is unharmed"
    );
    assert_eq!(
        c2.m().read_ram(moved.regs.de, 304),
        log_bytes(304, 2),
        "and so is the log"
    );
    println!("ts_find: {} T-states", moved.tstates);
    kernel_call(&mut c2, "ts_close", 0, 0);
    let none = kernel_call(&mut c2, "ts_find", 0, 0);
    assert_eq!(
        (none.status(), carry(&none)),
        (4, true),
        "no session, no addresses"
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_count_sees_appvars_named_mp_and_four_characters_and_no_look_alike() {
    let mut c = real();
    let mut want = 0;
    let count = |c: &mut Caller| kernel_call(c, "ts_count", 0xA5, 0).status();
    assert_eq!(count(&mut c), 0, "none");
    for (name, counted) in [
        ("MP0001", true),
        ("MP000", false),
        ("MQ0001", false),
        ("MP00012", false),
    ] {
        make(&mut c, name, 20, 0);
        want += usize::from(counted);
        assert_eq!(usize::from(count(&mut c)), want, "after {name}");
    }
    make(&mut c, "MP0AAA", 20, 0);
    let (top, _, _, _) = entry_of(&mut c, "MP0AAA");
    c.m().load_ram(top, &[0x05]);
    assert_eq!(
        usize::from(count(&mut c)),
        want,
        "a program named MP0AAA is not counted"
    );
    c.m().load_ram(top, &[APPVAR]);
    want += 1;
    for i in 0..15 {
        make(
            &mut c,
            &format!("MP{i:04X}X").chars().take(6).collect::<String>(),
            4,
            0,
        );
    }
    let back = kernel_call(&mut c, "ts_count", 0xA5, 0);
    println!("ts_count: {} T-states", back.tstates);
    let all = entries(&mut c)
        .iter()
        .filter(|e| e.1 == APPVAR && e.2.len() == 6 && e.2.starts_with(b"MP"))
        .count();
    assert_eq!(usize::from(back.status()), all);
    assert!(all >= 16, "the sweep reached 16 or more: {all}");
    let _ = want;
}
