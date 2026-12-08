//! What the tests of ts_del_note and ts_delete share: a population of variables planted on either OS, a snapshot of everything
//! a call must leave alone, and a call that records the OS calls it makes and the name in OP1 at each.

use crate::app::{In, TRY_PAGE};
use crate::list_rig::{Plant, built, crc, th};
use crate::os_rig::{archive, stack_depth};
use crate::realos::BASE;
use crate::regions::declared;
use crate::rig::*;
use crate::vars_rig::*;

pub const PROGRAM: u8 = 0x05;
const CREATE_PROG: [u8; 4] = [0xEF, 0x39, 0x43, 0xC9];
const DRIVER_AT: u16 = 0x8992;
pub const CHK_FIND_SYM: u16 = 0x42F1;
pub const DEL_VAR_ARC: u16 = 0x4FC6;
pub const TS_FLAG_BYTES: usize = 9;

/// One variable of a population: its type, name, bytes and whether it is archived.
#[derive(Clone, Debug)]
pub struct Item {
    pub ty: u8,
    pub name: String,
    pub bytes: Vec<u8>,
    pub archived: bool,
}

impl Item {
    pub fn var(name: &str, len: usize, fill: u8) -> Item {
        Item {
            ty: APPVAR,
            name: name.into(),
            bytes: (0..len).map(|i| fill.wrapping_add((i % 5) as u8)).collect(),
            archived: false,
        }
    }

    pub fn program(name: &str, len: usize) -> Item {
        Item {
            ty: PROGRAM,
            ..Item::var(name, len, 0x61)
        }
    }

    pub fn proof(p: &Plant) -> Item {
        Item {
            ty: APPVAR,
            name: p.name(),
            bytes: p.bytes.clone(),
            archived: p.archived,
        }
    }

    pub fn archived(self) -> Item {
        Item {
            archived: true,
            ..self
        }
    }
}

/// A saved proof of `steps` steps for theorem `th{n}`: the header of the library's CRC, a sum word of `sum` and step bytes
/// that depend on `seed`, so that no two proofs of different seeds share a byte of their steps.
pub fn proof_of(n: usize, steps: usize, sum: u16, seed: u8) -> Plant {
    let t = th(n);
    let mut bytes = crate::list_rig::head(crc(), t, steps as u16, 16 + 3 * steps);
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
    for (i, b) in bytes[16..].iter_mut().enumerate() {
        *b = seed.wrapping_add((i * 7) as u8);
    }
    Plant::new(t, bytes)
}

/// Makes `item` through the OS's own create and returns the address of its size word.
pub fn create(c: &mut Caller, real: bool, item: &Item) -> u16 {
    let size = item.bytes.len();
    let at = match (item.ty, real) {
        (APPVAR, _) => {
            set_name(c, &item.name);
            let back = entry_call(
                c,
                "ts_os_create",
                In {
                    hl: size as u16,
                    ..In::default()
                },
            );
            back.regs.de
        }
        (_, false) => {
            c.m()
                .create_typed(item.ty, &item.name, &item.bytes)
                .expect("room");
            entries(c)
                .iter()
                .rev()
                .find(|e| e.1 == item.ty && e.2 == item.name.as_bytes())
                .expect("made")
                .3
        }
        (_, true) => {
            let mut name = vec![item.ty];
            name.extend(item.name.as_bytes());
            name.push(0);
            c.m().load_ram(OP1, &name);
            c.m().load_ram(DRIVER_AT, &CREATE_PROG);
            let input = In {
                hl: size as u16,
                ..In::default()
            };
            c.call_at(BASE, DRIVER_AT, "_CreateProg", input, 0x1111, false, false)
                .regs
                .de
        }
    };
    c.m().load_ram(at + 2, &item.bytes);
    if item.archived {
        archive(c, real, &item.name);
    }
    at
}

pub fn create_all(c: &mut Caller, real: bool, items: &[Item]) {
    for i in items {
        create(c, real, i);
    }
}

/// A variable's type and name.
pub type Key = (u8, Vec<u8>);

/// An entry of the symbol table as the snapshot keeps it: no address, since a delete moves them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub ty: u8,
    pub name: Vec<u8>,
    pub page: u8,
    pub len: u16,
}

/// Everything a call of ts_del_note or a refused ts_delete must leave alone, and what a delete may change only by one entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub table: Vec<Row>,
    /// The bytes of each RAM variable, by type and name.
    pub contents: Vec<(Key, Vec<u8>)>,
    /// The two flash pages each archived variable's record lies on.
    pub flash: Vec<(Vec<u8>, Vec<u8>)>,
    pub session: Vec<u8>,
    pub regions: Vec<(u16, Vec<u8>)>,
    /// The bytes from `TABLE_FLOOR` to pTemp: the free RAM below the symbol table, which no call may write. A delete moves pTemp
    /// up, so after one these are the longer run and the ones from before are its start.
    pub below: Vec<u8>,
    pub free: usize,
}

/// What a refused call must leave byte for byte, which a delete moves: the OS's pointers, the table and the heap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raw {
    pub pointers: Vec<u16>,
    pub table: Vec<u8>,
    pub heap: Vec<u8>,
}

/// The symbol table lies in 0F000h to its top for any population these tests make; the kernel's regions overlay it in the bank the
/// OS has mapped, so those bytes are left out of the regions and compared as the table, in rows and in bytes.
const TABLE_FLOOR: u16 = 0xF000;

/// Every region the build declares but FAR_VARS, which every far call writes, with the symbol table's bytes zeroed.
fn regions(c: &mut Caller) -> Vec<(u16, Vec<u8>)> {
    assert!(
        word(c, P_TEMP) >= TABLE_FLOOR,
        "the table is above the floor"
    );
    let b = built();
    let far = (
        b.label("FAR_VARS"),
        b.label("FAR_VARS") + b.label("FAR_VARS_SIZE"),
    );
    declared(&b.labels)
        .into_iter()
        .filter(|r| *r != far)
        .map(|(a, e)| {
            let mut bytes = c.m().read_ram(a, usize::from(e - a));
            for (i, v) in bytes.iter_mut().enumerate() {
                if (TABLE_FLOOR..=SYM_TABLE).contains(&(a + i as u16)) {
                    *v = 0;
                }
            }
            (a, bytes)
        })
        .collect()
}

fn below(c: &mut Caller) -> Vec<u8> {
    let low = word(c, P_TEMP);
    c.m().read_ram(TABLE_FLOOR, usize::from(low - TABLE_FLOOR))
}

pub fn state(c: &mut Caller) -> State {
    let mut table = Vec::new();
    let mut contents = Vec::new();
    let mut flash = Vec::new();
    for (top, ty, name, ptr) in entries(c) {
        let page = c.m().read_ram(top - 5, 1)[0];
        if page == 0 {
            let len = word(c, ptr);
            let data = c.m().read_ram(ptr + 2, usize::from(len));
            contents.push(((ty, name.clone()), data));
            table.push(Row {
                ty,
                name,
                page,
                len,
            });
        } else {
            let pages: Vec<u8> = [page, page + 1]
                .iter()
                .flat_map(|&p| c.m().read_flash(p, 0, 0x4000))
                .collect();
            let at = usize::from(ptr - 0x4000) + 10 + name.len();
            let len = u16::from_le_bytes([pages[at], pages[at + 1]]);
            flash.push((name.clone(), pages));
            table.push(Row {
                ty,
                name,
                page,
                len,
            });
        }
    }
    State {
        table,
        contents,
        flash,
        session: c.m().read_ram(built().label("ts_lib"), TS_FLAG_BYTES),
        regions: regions(c),
        below: below(c),
        free: free(c),
    }
}

pub fn raw(c: &mut Caller) -> Raw {
    let (low, fps) = (word(c, P_TEMP), word(c, FPS));
    let first = entries(c)
        .iter()
        .filter(|e| c.m().read_ram(e.0 - 5, 1)[0] == 0)
        .map(|e| e.3)
        .min()
        .unwrap_or(fps);
    Raw {
        pointers: [FPS, OPS, P_TEMP, PROG_PTR].map(|a| word(c, a)).to_vec(),
        table: c.m().read_ram(low, usize::from(SYM_TABLE + 1 - low)),
        heap: c.m().read_ram(first, usize::from(fps - first)),
    }
}

/// What a traced call came back with: the OS calls its code made, each with its id and the 8 bytes of OP1 when it was made.
pub struct Traced {
    pub back: Back,
    pub os_calls: Vec<(u16, Vec<u8>)>,
    pub stack: u16,
}

/// Calls `label` with A and the flags seeded non-zero, HL, BC and DE as given, and lists the `rst 28h` its code ran.
#[track_caller]
pub fn traced(c: &mut Caller, label: &str, hl: u16, bc: u16, de: u16, ei: bool) -> Traced {
    traced_with(c, label, hl, bc, de, ei, 0xFF)
}

/// `traced` with the flags seeded as `f`: 0xFE has carry clear, which a refusal must set.
#[track_caller]
pub fn traced_with(
    c: &mut Caller,
    label: &str,
    hl: u16,
    bc: u16,
    de: u16,
    ei: bool,
    f: u8,
) -> Traced {
    let mut op1 = c.m().read_ram(OP1, 8);
    c.watch = (OP1, STACK_TOP - OP1);
    let input = In {
        a: 0xA5,
        f,
        bc,
        de,
        hl,
    };
    let back = c.call(TRY_PAGE, label, input, 0x1111, ei, true);
    assert!(!back.writes.is_empty(), "the watch armed");
    assert_eq!(back.regs.iff1 != 0, ei, "interrupts as they were at entry");
    assert_eq!(back.regs.sp, c.app.stack, "the call returned to the driver");
    let mut os_calls = Vec::new();
    let mut last = None;
    for w in &back.writes {
        if (OP1..OP1 + 8).contains(&w.addr) {
            op1[usize::from(w.addr - OP1)] = w.value;
        }
        let page = (w.pc_physical >> 14) as u8;
        if !(TRY_PAGE..=BASE).contains(&page) {
            continue;
        }
        let at = (w.pc_physical & 0x3FFF) as usize;
        let ins = c.m().read_flash(page, at, 3);
        let same = last.is_some_and(|(pc, at)| pc == w.pc && w.clock.wrapping_sub(at) < 16);
        if ins[0] == 0xEF && !same {
            last = Some((w.pc, w.clock));
            os_calls.push((u16::from_le_bytes([ins[1], ins[2]]), op1.clone()));
        }
    }
    let stack = stack_depth(&back);
    Traced {
        back,
        os_calls,
        stack,
    }
}

impl Traced {
    /// How many stack writes the Try page's code made from `td_read`, where ts_delete starts reading the variable it found.
    pub fn pushes_after_the_find(&self, c: &Caller) -> usize {
        let (from, to) = (c.app.label("td_read"), c.app.label("td_drop5"));
        self.back
            .writes
            .iter()
            .filter(|w| (w.pc_physical >> 14) as u8 == TRY_PAGE && (from..to).contains(&w.pc))
            .count()
    }

    pub fn carry(&self) -> bool {
        self.back.regs.af & 1 == 1
    }
}

/// OP1 as ts_name_log writes it for the proof `number`.
pub fn name_of(number: u16) -> Vec<u8> {
    let mut b = vec![APPVAR];
    b.extend(format!("MP{number:04X}").bytes());
    b.push(0);
    b
}

/// The OS calls of a call that finds and deletes `number`; `what` names the case.
#[track_caller]
pub fn assert_find_then_delete(t: &Traced, number: u16, what: &str) {
    let want = vec![
        (CHK_FIND_SYM, name_of(number)),
        (DEL_VAR_ARC, name_of(number)),
    ];
    assert_eq!(
        t.os_calls, want,
        "{what}: the OS calls, in order, and OP1 at each"
    );
}

/// The OS calls of a call that finds `number` and stops; `what` names the case.
#[track_caller]
pub fn assert_find_only(t: &Traced, number: u16, what: &str) {
    assert_eq!(
        t.os_calls,
        vec![(CHK_FIND_SYM, name_of(number))],
        "{what}: the one OS call, a find of the name"
    );
}

/// Where the symbol table's entry for the AppVar `name` is.
pub fn index_of(table: &[Row], name: &str) -> usize {
    table
        .iter()
        .position(|r| r.ty == APPVAR && r.name == name.as_bytes())
        .unwrap_or_else(|| panic!("{name} is in the table"))
}

/// The data address and length of the AppVar `name`.
pub fn data_of(c: &mut Caller, name: &str) -> (u16, u16) {
    let at = entries(c)
        .iter()
        .find(|e| e.1 == APPVAR && e.2 == name.as_bytes())
        .unwrap_or_else(|| panic!("{name} is there"))
        .3;
    (at, word(c, at))
}

/// Leaves OP1 naming `name`, a variable that is not the one a call deletes.
pub fn point_op1_at(c: &mut Caller, name: &str) {
    set_name(c, name);
}

/// Opens a gap at the end of the AppVar `name`'s data or cuts its tail, so that it is `new` bytes long, and fixes its size word.
pub fn resize_to(c: &mut Caller, name: &str, new: u16) {
    let (at, len) = data_of(c, name);
    if new > len {
        let n = new - len;
        let end = at + 2 + len;
        let input = In {
            hl: n,
            de: end,
            ..In::default()
        };
        entry_call(c, "ts_os_insert", input);
        c.m().load_ram(end, &vec![0x00; usize::from(n)]);
    } else {
        let n = len - new;
        let input = In {
            hl: at + 2 + new,
            de: n,
            ..In::default()
        };
        entry_call(c, "ts_os_cut", input);
    }
    c.m().load_ram(at, &new.to_le_bytes());
}

/// Where in the order of creation the proof a test deletes is made.
#[derive(Clone, Copy, Debug)]
pub enum Pos {
    First,
    Middle,
    Last,
    Only,
}

/// The variables around `target`, in the order they are made: the proofs of the numbers one below and one above it, MCWORK, a
/// program of its name, two byte for byte copies of it under other numbers and an archived proof.
pub fn population(pos: Pos, target: &Plant) -> Vec<Item> {
    let n = |d: i32| (i32::from(target.number) + d) as u16;
    let mk = |number: u16, steps: usize, sum: u16, seed: u8| {
        let mut p = proof_of(1, steps, sum, seed);
        p.number = number;
        Item::proof(&p)
    };
    let copy = |d: i32| Item::proof(&Plant::new(n(d), target.bytes.clone()));
    let me = Item::proof(target);
    let before = mk(n(-1), 3, 0x2222, 0x11);
    let after = mk(n(1), 1, 0x3333, 0x22);
    let rest = |first: Vec<Item>| {
        let mut v = first;
        v.extend([
            Item::var("MCWORK", 600, 0x70),
            Item::program(&target.name(), 40),
            copy(2),
            copy(-2),
            mk(n(4), 2, 0x4444, 0x33).archived(),
        ]);
        v
    };
    match pos {
        Pos::First => {
            let mut v = vec![me];
            v.extend(rest(vec![before, after]));
            v
        }
        Pos::Middle => rest(vec![before, me, after]),
        Pos::Last => {
            let mut v = rest(vec![before, after]);
            v.push(me);
            v
        }
        Pos::Only => vec![me],
    }
}

/// What `ts_del_note` answers for `number` on a machine in `state`: the status, BC and DE, with the OS calls checked; `what`
/// names the case.
#[track_caller]
pub fn note(c: &mut Caller, number: u16, what: &str) -> (u8, bool, u16, u16) {
    let t = traced(c, "ts_del_note", number, 0x1234, 0x5678, false);
    assert_find_only(&t, number, what);
    (t.back.status(), t.carry(), t.back.regs.bc, t.back.regs.de)
}

/// Exactly the AppVar `name` of `len` bytes is gone from `after`, and everything else is as it was in `before` but the free RAM,
/// which grew by the data, its size word, its entry of 7 bytes and the 6 of its name; `what` names the case.
#[track_caller]
pub fn assert_deleted(before: &State, after: &State, name: &str, len: usize, what: &str) {
    let i = index_of(&before.table, name);
    let mut table = before.table.clone();
    let gone = table.remove(i);
    assert_eq!(
        (gone.page, usize::from(gone.len)),
        (0, len),
        "{what}: the entry"
    );
    assert_eq!(after.table, table, "{what}: the table, one entry fewer");
    let mut contents = before.contents.clone();
    let at = contents
        .iter()
        .position(|v| v.0 == (APPVAR, name.as_bytes().to_vec()))
        .expect("its bytes");
    contents.remove(at);
    assert_eq!(
        after.contents, contents,
        "{what}: every other variable's bytes"
    );
    assert_eq!(
        after.flash, before.flash,
        "{what}: the archived variables' flash"
    );
    assert_eq!(
        after.session, before.session,
        "{what}: ts_flag, ts_num, ts_lib"
    );
    assert!(!before.regions.is_empty(), "{what}: there are regions");
    assert_eq!(
        before.regions.len(),
        after.regions.len(),
        "{what}: the same regions"
    );
    for (b, a) in before.regions.iter().zip(&after.regions) {
        let diff: Vec<u16> = (0..b.1.len())
            .filter(|&i| b.1[i] != a.1[i])
            .map(|i| b.0 + i as u16)
            .collect();
        assert!(
            diff.is_empty(),
            "{what}: region {:04X}h..{:04X}h changed at {diff:04X?}",
            b.0,
            b.0 + b.1.len() as u16
        );
    }
    assert_eq!(
        after.below[..before.below.len()],
        before.below,
        "{what}: the free bytes below the table"
    );
    assert_eq!(
        after.free - before.free,
        len + 2 + 7 + 6,
        "{what}: free RAM grew by the data, the size word, the entry and the name"
    );
}
