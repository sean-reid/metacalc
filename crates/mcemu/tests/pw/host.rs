//! What the walk's table must hold, worked out on the host from the decoded library and the
//! stored proof's bytes, and the table as the Z80 leaves it.

use crate::support::*;
use mcpack::library::{Library, walk, walk_within};

pub use mcpack::library::{Caps, Refusal, Row, Table};

/// The id of the provable typecode of `library`, `|-`.
pub fn provable_id(library: &Library) -> u8 {
    let at = library.constants.iter().position(|c| c == "|-");
    at.expect("the library has the provable typecode") as u8
}

/// The table of theorem `n` by the host walk: `None` when the proof ends on a syntax statement,
/// a panic for any other refusal.
pub fn mirror(library: &Library, bytes: &[u8], n: usize) -> Option<Table> {
    match walk(bytes, n, provable_id(library)) {
        Ok(table) => Some(table),
        Err(Refusal::Syntax) => None,
        Err(refusal) => panic!("the walk refuses theorem {n} with {refusal:?}"),
    }
}

/// The table of theorem `n` with every limit of the walk off, so a proof past one still has a table to
/// count.
pub fn unbounded(library: &Library, bytes: &[u8], n: usize) -> Table {
    walk_within(bytes, n, provable_id(library), &Caps::NONE).expect("a walk with no caps")
}

/// A byte of the spare page by its address in bank C.
pub struct Spare(pub Vec<u8>);

impl Spare {
    pub fn of(rig: &mut Rig) -> Spare {
        Spare(rig.m.ram_page(SPARE_PAGE).to_vec())
    }

    pub fn at(&self, addr: u16) -> usize {
        usize::from(addr - 0xC000)
    }

    pub fn u8(&self, addr: u16) -> u8 {
        self.0[self.at(addr)]
    }

    pub fn u16(&self, addr: u16) -> u16 {
        u16::from_le_bytes([self.u8(addr), self.u8(addr + 1)])
    }

    pub fn u24(&self, addr: u16) -> u32 {
        u32::from(self.u16(addr)) | u32::from(self.u8(addr + 2)) << 16
    }
}

/// The table the Z80 holds on the spare page after a finished walk.
pub fn read_table(rig: &mut Rig) -> Table {
    let s = Spare::of(rig);
    let l = |name: &str| rig.label(name);
    let goals = usize::from(s.u8(l("PV_GOALS")));
    let links = s.u16(l("PV_LINKS"));
    let starts: Vec<u16> = (0..goals)
        .map(|g| s.u16(l("PW_LSTART") + 2 * g as u16))
        .collect();
    let saved = (0..usize::from(s.u16(l("PV_NSAVED"))))
        .map(|i| {
            let at = l("PW_SAVEB") + 4 * i as u16;
            (s.u16(at), s.u16(at + 2))
        })
        .collect();
    let rows = (0..goals)
        .map(|g| {
            let from = usize::from(starts[g]);
            let to = if g + 1 < goals {
                usize::from(starts[g + 1])
            } else {
                usize::from(links)
            };
            let at = l("PW_LINKS");
            Row {
                step: s.u16(l("PW_STEP") + 2 * g as u16),
                begin: s.u16(l("PW_BEGIN") + 2 * g as u16),
                fend: s.u16(l("PW_FEND") + 2 * g as u16),
                by: s.u16(l("PW_BY") + 2 * g as u16),
                subgoals: (from..to).map(|i| s.u8(at + i as u16)).collect(),
                size: s.u24(l("PW_SIZES") + 3 * g as u16),
            }
        })
        .collect();
    Table {
        rows,
        saved,
        steps: s.u16(l("PV_STEPS")),
        links,
        total: s.u24(l("PV_TOTAL")),
    }
}
