//! What the tests of ts_list share: a library of 45 theorems, the last with hypotheses, and an axiom, the saved proofs planted in the machine and in the
//! model over that library, and the call with its buffer seeded.

use crate::app::{Built, In, TRY_PAGE, around};
use crate::os_rig::archive;
use crate::rig::*;
use crate::support::{pack_all, parse};
use crate::vars_rig::*;
use mcui::{Installed, Listed, Status, Statuses, Ui, VarState};
use std::sync::OnceLock;

pub const THEOREMS: usize = 45;
/// The hypotheses of the last theorem, th45: together more than the reader's 32 byte window.
pub const HYPOTHESES: usize = 6;
/// The 128 byte buffer, in the canvas's frame, which nothing of a call of ts_list or of the OS writes.
pub const BUF: u16 = 0x9340;
pub const MARK: u8 = 0xC3;
const GUARD: u16 = 8;

fn source() -> String {
    let mut s = String::from(
        "$c ( ) -> wff |- $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\nwi $a wff ( ph -> ps ) $.\n\
         ax-1 $a |- ( ph -> ( ps -> ph ) ) $.\n",
    );
    for n in 1..THEOREMS {
        s += &format!("th{n} $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.\n");
    }
    s += "${\n";
    for h in 1..=HYPOTHESES {
        s += &format!(
            "h{h} $e |- ( ph -> ( ps -> ( ph -> ( ps -> ( ph -> ( ps -> ph ) ) ) ) ) ) $.\n"
        );
    }
    s += &format!("th{THEOREMS} $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.\n$}}\n");
    s
}

pub fn bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| pack_all(&parse(&source())))
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-list", bytes()))
}

pub fn crc() -> [u8; 4] {
    bytes()[4..8].try_into().unwrap()
}

/// The number of the assertion labelled `label`.
pub fn number(label: &str) -> u16 {
    let rows = mcpack::library::read(bytes()).expect("the library reads");
    rows.iter()
        .position(|a| a.label == label)
        .unwrap_or_else(|| panic!("no {label}")) as u16
}

/// How many assertions the library holds.
pub fn total() -> u16 {
    mcpack::library::read(bytes())
        .expect("the library reads")
        .len() as u16
}

/// The number of theorem `th{n}`, n from 1.
pub fn th(n: usize) -> u16 {
    number(&format!("th{n}"))
}

/// A header for `theorem` of `steps` steps, written against `crc`, `len` bytes long, the step bytes counting up from 1.
pub fn head(crc: [u8; 4], theorem: u16, steps: u16, len: usize) -> Vec<u8> {
    let mut out: Vec<u8> = (0..len).map(|i| 1 + (i % 200) as u8).collect();
    out[..4].copy_from_slice(b"MCTP");
    out[4] = 1;
    out[5..9].copy_from_slice(&crc);
    out[9..11].copy_from_slice(&theorem.to_le_bytes());
    out[11] = 0xFF;
    out[12..14].copy_from_slice(&steps.to_le_bytes());
    out
}

/// A sound proof of theorem `th{n}` with `steps` steps.
pub fn sound(n: usize, steps: u16) -> Plant {
    let t = th(n);
    Plant::new(t, head(crc(), t, steps, 16 + 3 * usize::from(steps)))
}

/// A variable named for `number`, its bytes, and whether it is archived.
#[derive(Clone, Debug)]
pub struct Plant {
    pub number: u16,
    pub bytes: Vec<u8>,
    pub archived: bool,
}

impl Plant {
    pub fn new(number: u16, bytes: Vec<u8>) -> Plant {
        Plant {
            number,
            bytes,
            archived: false,
        }
    }

    pub fn archived(self) -> Plant {
        Plant {
            archived: true,
            ..self
        }
    }

    pub fn name(&self) -> String {
        format!("MP{:04X}", self.number)
    }
}

pub fn machine(real: bool) -> Caller {
    if real {
        Caller::on_real_os(built())
    } else {
        Caller::boot(built())
    }
}

/// Makes the variable `name` holding `bytes`.
pub fn plant_var(c: &mut Caller, real: bool, p: &Plant) {
    make(c, &p.name(), p.bytes.len(), 0);
    let at = entry_of(c, &p.name()).3;
    c.m().load_ram(at + 2, &p.bytes);
    if p.archived {
        archive(c, real, &p.name());
    }
}

pub fn plant_all(c: &mut Caller, real: bool, plants: &[Plant]) {
    for p in plants {
        plant_var(c, real, p);
    }
}

/// The model over the same library, holding `plants`: what My proofs would list, and how many variables it holds.
pub fn model(plants: &[Plant]) -> (Vec<Listed>, usize) {
    let table = vec![Status::Checked; usize::from(total())];
    let mut ui = Ui::new(
        vec![Installed {
            name: "logic".into(),
            bytes: bytes().to_vec(),
        }],
        Statuses {
            libraries: vec![table],
        },
    )
    .expect("the model loads the library");
    for p in plants {
        ui.plant_proof(p.number, p.bytes.clone(), p.archived);
    }
    (ui.listing(), ui.variables().len())
}

/// The rows the model lists, cut to the buffer's 32, as the Z80 writes them.
pub fn rows_of(listed: &[Listed]) -> Vec<[u8; 4]> {
    listed
        .iter()
        .take(32)
        .map(|l| {
            let (state, steps) = match l.state {
                VarState::Sound(_) => (0, l.steps.unwrap_or(0) as u8),
                VarState::Changed => (1, 0),
                VarState::Damaged => (2, 0),
                VarState::Foreign => (3, 0),
            };
            let done = u8::from(l.done && state == 0) << 3;
            let [lo, hi] = l.number.to_le_bytes();
            [lo, hi, state | u8::from(l.archived) << 2 | done, steps]
        })
        .collect()
}

/// What a call of ts_list came back with.
pub struct Listing {
    pub back: Back,
    pub rows: Vec<[u8; 4]>,
    pub found: u8,
}

/// Fills the buffer and the guard bytes around it with the marker.
pub fn seed(c: &mut Caller) {
    c.m()
        .load_ram(BUF - GUARD, &[MARK; 128 + 2 * GUARD as usize]);
}

/// Calls ts_list with A, the flags, B, C, D and E seeded, the buffer and its guards marked, and checks every byte the call
/// must leave alone.
#[track_caller]
pub fn call(c: &mut Caller, ei: bool, watch: bool) -> Listing {
    seed(c);
    let input = In {
        a: 0xA5,
        f: 0xFF,
        bc: 0x1234,
        de: 0x5678,
        hl: BUF,
    };
    let back = c.call(TRY_PAGE, "ts_list", input, 0x1111, ei, watch);
    let rows_written = usize::from(back.status());
    assert!(rows_written <= 32, "{rows_written} rows");
    let all = c.m().read_ram(BUF - GUARD, 128 + 2 * GUARD as usize);
    let (g, buf) = (
        usize::from(GUARD),
        &all[usize::from(GUARD)..usize::from(GUARD) + 128],
    );
    assert!(
        all[..g].iter().all(|&b| b == MARK),
        "bytes before the buffer"
    );
    assert!(
        all[g + 128..].iter().all(|&b| b == MARK),
        "bytes after the buffer"
    );
    assert!(
        buf[rows_written * 4..].iter().all(|&b| b == MARK),
        "bytes past the {rows_written} rows"
    );
    let rows = buf[..rows_written * 4]
        .chunks(4)
        .map(|r| [r[0], r[1], r[2], r[3]])
        .collect();
    Listing {
        found: (back.regs.bc >> 8) as u8,
        back,
        rows,
    }
}

/// Plants `plants` on the OS, lists, and compares the rows and the count with the model's.
#[track_caller]
pub fn agrees(c: &mut Caller, real: bool, plants: &[Plant]) -> Listing {
    plant_all(c, real, plants);
    let got = call(c, false, false);
    let (listed, held) = model(plants);
    let want = rows_of(&listed);
    assert_eq!(got.rows, want, "the rows, the model's listing cut to 32");
    assert_eq!(usize::from(got.found), held.min(255), "the count");
    got
}
