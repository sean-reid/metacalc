//! Saved-proof bytes and libraries the tests of the My proofs screen share.

use super::kit::{aply, kept, pack, try_open};
use super::{LOGIC, index_of, key_label_is, press, proving_bytes, text_at, title_is, ui_over};
use mcglyph::Bitmap;
use mcui::canvas::text_width;
use mcui::{Key, State, Ui};

const MAGIC: &[u8; 4] = b"MCTP";

/// A library of 17 theorems, each proved by one application of `a1i`.
pub fn seventeen() -> Vec<u8> {
    theorems(17)
}

/// The logic, then `n` theorems `tp1` to `tpN`, each proved by one application of `a1i`.
pub fn theorems(n: usize) -> Vec<u8> {
    let theorems: String = (1..=n)
        .map(|n| {
            format!(
                "${{ tp{n}.1 $e |- ph $. tp{n} $p |- ( ps -> ph ) $= wph wps tp{n}.1 a1i $. $}}\n"
            )
        })
        .collect();
    pack(&format!("{LOGIC}{theorems}"))
}

/// The library's checksum as the saved bytes carry it.
pub fn crc(bytes: &[u8]) -> [u8; 4] {
    bytes[4..8].try_into().unwrap()
}

/// `len` bytes of a header for `theorem` with `steps` steps, written against `crc`, and zeros
/// after it.
pub fn head(crc: [u8; 4], theorem: u16, steps: u16, len: usize) -> Vec<u8> {
    let mut out = vec![0; len];
    out[..4].copy_from_slice(MAGIC);
    out[4] = 1;
    out[5..9].copy_from_slice(&crc);
    out[9..11].copy_from_slice(&theorem.to_le_bytes());
    out[11] = 0xff;
    out[12..14].copy_from_slice(&steps.to_le_bytes());
    out
}

pub fn flipped(mut bytes: Vec<u8>, at: usize) -> Vec<u8> {
    bytes[at] ^= 0x01;
    bytes
}

pub const OVEQ: &str = "oveqan12d";
/// Wider than the room beside "* 96 steps" and narrower than a line.
pub const CUT: &str = "oveqan12dlonger";
/// Wider than a line.
pub const WIDE: &str = "oveqan12dlongerlabel";

/// The logic, 40 theorems `tp1` to `tp40`, then `OVEQ`, `CUT` and `WIDE`, each proved by one
/// application of `a1i`.
pub fn many() -> Vec<u8> {
    let mut src = String::from(LOGIC);
    for label in (1..=40)
        .map(|n| format!("tp{n}"))
        .chain([OVEQ, CUT, WIDE].map(String::from))
    {
        src += &format!(
            "${{ {label}.1 $e |- ph $. {label} $p |- ( ps -> ph ) $= wph wps {label}.1 a1i $. $}}\n"
        );
    }
    pack(&src)
}

/// The bytes Try saves for `label` after one application of `a1i`.
pub fn real(label: &str) -> Vec<u8> {
    let mut donor = ui_over(many(), &[], &[]);
    try_open(&mut donor, label);
    aply(&mut donor, "a1i");
    kept(&donor).remove(0).bytes
}

/// The state a planted variable is in, and what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mk {
    /// A saved proof of this many steps.
    Sound(u16),
    /// A finished one of this many steps.
    Done(u16),
    Changed,
    Damaged,
    Foreign,
}

pub struct Rig {
    pub ui: Ui,
    pub lib: Vec<u8>,
}

impl Rig {
    pub fn new() -> Rig {
        let lib = many();
        Rig {
            ui: ui_over(lib.clone(), &[], &[]),
            lib,
        }
    }

    /// Plants the proof of `label` that Try saves after one application of `a1i`.
    pub fn plant_real(&mut self, label: &str, archived: bool) {
        let bytes = real(label);
        self.ui.plant_proof(self.n(label), bytes, archived);
    }

    /// The theorem's number, which names its variable.
    pub fn n(&self, label: &str) -> u16 {
        index_of(&self.lib, label) as u16
    }

    pub fn bytes(&self, label: &str, mk: Mk) -> Vec<u8> {
        let (n, c) = (self.n(label), crc(&self.lib));
        let sound = |steps: u16| head(c, n, steps, 16 + 3 * usize::from(steps));
        match mk {
            Mk::Sound(steps) => sound(steps),
            Mk::Done(steps) => {
                let mut bytes = sound(steps);
                bytes[11] = 0xfe;
                bytes
            }
            Mk::Changed => head(crc(&proving_bytes()), n, 1, 19),
            Mk::Damaged => flipped(head(c, n, 1, 19), 4),
            Mk::Foreign => b"not a proof".to_vec(),
        }
    }

    pub fn plant(&mut self, label: &str, mk: Mk, archived: bool) {
        let bytes = self.bytes(label, mk);
        self.ui.plant_proof(self.n(label), bytes, archived);
    }

    /// Plants `tp1` to `tpN` as proofs of one step.
    pub fn plant_tps(&mut self, count: usize) {
        for n in 1..=count {
            self.plant(&format!("tp{n}"), Mk::Sound(1), false);
        }
    }

    /// Opens My proofs from the libraries screen.
    pub fn mine(&mut self) {
        press(&mut self.ui, &[Key::Down, Key::Enter]);
        self.at();
    }

    /// The screen's position: cursor, first row, rows listed, count, name, confirmation.
    pub fn at(&self) -> (usize, usize, usize, usize, Option<String>, bool) {
        match self.ui.state() {
            State::MyProofs {
                cursor,
                top,
                rows,
                count,
                name,
                confirming,
            } => (cursor, top, rows, count, name, confirming),
            other => panic!("not My proofs: {other:?}"),
        }
    }

    /// The variables held, sorted by number, as plain values.
    pub fn held(&self) -> Vec<(u16, Vec<u8>, bool)> {
        let mut held: Vec<_> = self
            .ui
            .variables()
            .into_iter()
            .map(|(n, b, a)| (n, b.to_vec(), a))
            .collect();
        held.sort();
        held
    }
}

/// The name of the variable of theorem `number`.
pub fn mp(number: u16) -> String {
    format!("MP{number:04X}")
}

/// The ink in the pixels of the part of `frame` in `x` and `y`, none when they are all blank.
fn blank(frame: &Bitmap, xs: std::ops::Range<usize>, ys: std::ops::Range<usize>) -> bool {
    ys.into_iter().all(|y| xs.clone().all(|x| !frame.get(x, y)))
}

/// Whether text row `row` of `frame` is `left` and `right` as a list row, white on black when
/// `selected`.
pub fn row_is(frame: &Bitmap, row: usize, left: &str, right: &str, selected: bool) -> bool {
    let at = 95 - text_width(right);
    text_at(frame, 1, row, left, selected)
        && (right.is_empty() || text_at(frame, at, row, right, selected))
}

/// Whether text row `row` has nothing drawn in it.
pub fn row_blank(frame: &Bitmap, row: usize) -> bool {
    blank(frame, 0..96, 8 * row..8 * row + 8)
}

/// Whether soft key `key` shows nothing.
pub fn key_blank(frame: &Bitmap, key: usize) -> bool {
    blank(frame, (96 * key + 2) / 5..(96 * (key + 1) + 2) / 5, 56..64)
}

/// Whether the soft keys read `labels`, an empty one being a key with nothing on it.
pub fn keys_are(frame: &Bitmap, labels: [&str; 5]) -> bool {
    labels.iter().enumerate().all(|(i, l)| {
        if l.is_empty() {
            key_blank(frame, i)
        } else {
            key_label_is(frame, i, l)
        }
    })
}

/// Whether `frame` is a My proofs list: the title, the rows from text row 1 with the selected one
/// inverted, nothing under them, and the keys.
pub fn list_is<S: AsRef<str>>(
    frame: &Bitmap,
    count: &str,
    rows: &[(S, S)],
    selected: Option<usize>,
    keys: [&str; 5],
) -> bool {
    assert!(rows.len() <= 6);
    title_is(frame, "My proofs", count)
        && rows
            .iter()
            .enumerate()
            .all(|(i, (l, r))| row_is(frame, 1 + i, l.as_ref(), r.as_ref(), selected == Some(i)))
        && (1 + rows.len()..7).all(|row| row_blank(frame, row))
        && keys_are(frame, keys)
}
