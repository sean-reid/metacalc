//! What the session tests of `vars` and the OS tests of `vars_os` share: the OS's own symbol table
//! and free memory read through its pointers, snapshots of every variable, and a caller on the
//! reference OS or on the stub, which holds the same layout.

use crate::app::{Built, In, TRY_PAGE, around};
use crate::realos::BASE;
use crate::rig::*;
use crate::support::{pack_all, parse};
use std::sync::OnceLock;

pub const OP1: u16 = 0x8478;
pub const FPS: u16 = 0x9824;
pub const OPS: u16 = 0x9828;
pub const P_TEMP: u16 = 0x982E;
pub const PROG_PTR: u16 = 0x9830;
pub const SYM_TABLE: u16 = 0xFE66;
pub const APPVAR: u8 = 0x15;
pub const OVERHEAD: usize = 15;
/// MCWORK: the engine's 7,670 bytes and the Try screen's block of 864.
pub const WORK: usize = 7670 + 864;
pub const NEW_NEEDS: usize = WORK + 304 + 2 * OVERHEAD + 1;
pub const SAVED_NEEDS: usize = WORK + OVERHEAD + 1;
const _: () = assert!(NEW_NEEDS == 8_869 && SAVED_NEEDS == 8_550);

pub fn built() -> &'static Built {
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

pub fn word(c: &mut Caller, at: u16) -> u16 {
    let b = c.m().read_ram(at, 2);
    u16::from_le_bytes([b[0], b[1]])
}

pub fn free(c: &mut Caller) -> usize {
    usize::from(word(c, OPS) + 1 - word(c, FPS))
}

/// The entry's top address, the type, the name and the data pointer of each entry.
pub fn entries(c: &mut Caller) -> Vec<(u16, u8, Vec<u8>, u16)> {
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

pub fn set_name(c: &mut Caller, name: &str) {
    let mut b = vec![APPVAR];
    b.extend(name.as_bytes());
    b.push(0);
    c.m().load_ram(OP1, &b);
}

pub fn entry_call(c: &mut Caller, label: &str, input: In) -> crate::rig::Back {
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
    assert!(now > want + OVERHEAD, "{now} bytes free, {want} wanted");
    make(c, "FILLER", now - want - OVERHEAD, 0xEE);
    assert_eq!(
        free(c),
        want,
        "the filler left exactly the free RAM asked for"
    );
}

pub fn session_call(c: &mut Caller, label: &str, a: u8, hl: u16) -> crate::rig::Back {
    let input = In {
        a,
        hl,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
    };
    c.call(TRY_PAGE, label, input, 0x1111, false, false)
}

pub fn carry(b: &crate::rig::Back) -> bool {
    b.regs.af & 1 == 1
}

/// A log of `len` bytes: a header whose count word says `steps`, then marker bytes.
pub fn log_bytes(len: usize, steps: u16) -> Vec<u8> {
    let mut b: Vec<u8> = (0..len).map(|i| 0x30 + (i % 7) as u8).collect();
    b[12..14].copy_from_slice(&steps.to_le_bytes());
    b
}

/// The app on the reference OS started from the APPS menu, or on the stub OS.
pub fn caller(real: bool) -> Caller {
    if real {
        Caller::on_real_os(built())
    } else {
        Caller::boot(built())
    }
}

pub fn os_name(real: bool) -> &'static str {
    if real { "reference" } else { "stub" }
}

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}
pub(crate) use twin;

/// A measured cost is within 2 percent of the figure the routine's header gives. Banded: a regression under 2% passes, and
/// none of these routines has an exact account.
#[track_caller]
pub fn pinned(what: &str, measured: u32, header: u32) {
    println!("{what}: {measured} T-states ({header} in the header)");
    assert!(
        measured.abs_diff(header) * 50 <= header,
        "{what}: {measured} T-states, the header says {header}"
    );
}

/// ts_count with no proof, in T-states: on the stub OS, whose table holds no entry of the OS's, and on the reference OS at 6 MHz,
/// and what the same walk took before it was split into calls and given a name test of four hex digits (measured on c3d1c68).
pub const STUB_COUNT_EMPTY: u32 = 250;
pub const STUB_COUNT_MAIN: u32 = 190;
pub const REAL_COUNT_EMPTY: u32 = 6_827;
pub const REAL_COUNT_MAIN: u32 = 5_951;

/// What one far call across the Try page's boundary to the engine's page costs, in T-states.
pub const CROSSING: u32 = 248;

/// What the stub OS's create spends filling the 864 bytes the Try screen's block adds to MCWORK: `ldir` at 24 T-states a byte.
pub const MCWORK_FILL: i32 = 20_736;

/// What eg_start spends on the try flag.
pub const TRY_FLAG_START: i32 = 22;

/// What the enter spends to write ts_lib on either OS: one far call to lib_assertion_count and the copy of the count and
/// the log's CRC.
pub const TRY_LIB: i32 = 611;

/// What the Tree view's changes to the Try screen's key dispatch and draw make in a call, against main (28721098), counted from the
/// listing as app_pages/try_views.rs's `order` counts them (the emulator charges one more T-state for every opcode byte fetched
/// and every byte written): Enter skips 91 of main's chain, CLEAR meets 24 more, Undo 24 more and its landing tests the view, 64
/// more, and a full draw tests the view with `bit 1, (ix + 6)` and `jp nz`, 33 more.
pub const TREE_ENTER: i32 = -91;
pub const TREE_CLEAR: i32 = 24;
pub const TREE_UNDO: i32 = 24;
pub const TREE_LAND: i32 = 64;
pub const TREE_DRAW: i32 = 33;

/// What the full draw of the Candidates and Hyps views spends less than main's on both OSes: the draw copies 5 fewer bytes of
/// constant strings at 24 T-states a byte, and the third key has no label to draw.
pub const SHORTER_COPY: i32 = -120;
pub const BLANK_THIRD_KEY: i32 = -4_746;

/// What the landing's copy of the engine's 128 arities to APP_BUF + 72 adds to a window with one landing in it.
pub const ARITY_COPY: i32 = 3_204;

/// One window whose cost the screen's pages measure: what main measured, the head's figure, the calls the window holds,
/// the terms accounted for and what is left. The head less main is the calls times the crossing, the terms and `left`.
#[derive(Clone, Copy)]
pub struct Account {
    pub main: u32,
    pub head: u32,
    pub calls: u32,
    pub moved: i32,
    pub left: i32,
}

impl Account {
    pub const fn new(main: u32, head: u32, calls: u32) -> Self {
        Account {
            main,
            head,
            calls,
            moved: 0,
            left: 0,
        }
    }

    /// Adds a term the head spends beyond main's figure and the crossings that is accounted for.
    pub const fn moved(self, by: i32) -> Self {
        Account {
            moved: self.moved + by,
            ..self
        }
    }

    /// States the part of the difference that is not accounted for: in the landing's windows the resolve of the goal's key
    /// and lib_pack, the candidate block's reset and the rest of a landing, and where a draw builds its tokens on the data
    /// page the far calls into the reader it no longer makes.
    pub const fn left(self, by: i32) -> Self {
        Account { left: by, ..self }
    }

    /// The head less main is the calls times the crossing, the terms and what is left, the calls counted in the window are
    /// those the account states, and the window costs the head's figure.
    #[track_caller]
    pub fn holds(&self, what: &str, measured: u32, counted: u32) {
        println!(
            "{what}: {measured} T-states, main {}, {} calls, left {}",
            self.main, counted, self.left
        );
        assert_eq!(
            counted, self.calls,
            "{what}: the engine calls in the window"
        );
        assert_eq!(
            i64::from(self.head) - i64::from(self.main),
            i64::from(self.calls * CROSSING) + i64::from(self.moved) + i64::from(self.left),
            "{what}: the head less main is the calls times {CROSSING}, the terms and what is left"
        );
        assert_eq!(measured, self.head, "{what}: T-states measured");
    }
}

pub fn entry_of(c: &mut Caller, name: &str) -> (u16, u8, Vec<u8>, u16) {
    entries(c)
        .into_iter()
        .find(|e| e.2 == name.as_bytes())
        .unwrap_or_else(|| panic!("{name} is there"))
}

/// A session open on theorem `n` over a free RAM of `free`, the log filled by `log_bytes`.
pub fn opened(real: bool, free_bytes: usize, n: u16, steps: u16) -> Caller {
    let mut c = caller(real);
    leave_free(&mut c, free_bytes);
    assert_eq!(session_call(&mut c, "ts_open", 0xA5, n).status(), 0);
    let at = entry_of(&mut c, &format!("MP{n:04X}")).3;
    c.m().load_ram(at + 2, &log_bytes(304, steps));
    c
}
