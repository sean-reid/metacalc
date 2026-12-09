//! What the My proofs tests share: a library of 40 theorems and two with long labels, the saved proofs planted in the
//! machine and in the model over it, and the screen's enter, draw and key called through the entry page's stubs as the
//! shell calls them, their frames read from the canvas and compared with the model's.

use crate::app::{Built, around};
use crate::list_rig::{Plant, head, plant_all};
use crate::rig::*;
use crate::screen::{depth, frame_at, stub};
use crate::support::{pack_all, parse};
use crate::ui_support::{pack, same_frame};
use mcui::{Installed, Key, State, Status, Statuses, Ui};
use std::sync::OnceLock;

pub const KIND_MYPROOFS: u8 = 12;
pub const SHORT: usize = 40;
pub const LONG_LABEL: &str = "a-theorem-with-a-label-that-is-long-enough-to-be-cut";
pub const LONGER_LABEL: &str =
    "a-theorem-with-a-label-that-is-longer-than-the-forty-eight-characters-a-list-keeps";

fn source() -> String {
    let mut s = String::from(
        "$c ( ) -> wff |- $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\nwi $a wff ( ph -> ps ) $.\n\
         ax-1 $a |- ( ph -> ( ps -> ph ) ) $.\n",
    );
    for n in 1..=SHORT {
        s += &format!("th{n} $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.\n");
    }
    for label in [LONG_LABEL, LONGER_LABEL] {
        s += &format!("{label} $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.\n");
    }
    s
}

pub fn bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| pack_all(&parse(&source())))
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("myp-library", bytes()))
}

pub fn crc() -> [u8; 4] {
    bytes()[4..8].try_into().unwrap()
}

pub fn number(label: &str) -> u16 {
    let rows = mcpack::library::read(bytes()).expect("the library reads");
    rows.iter()
        .position(|a| a.label == label)
        .unwrap_or_else(|| panic!("no {label}")) as u16
}

pub fn th(n: usize) -> u16 {
    number(&format!("th{n}"))
}

/// A sound proof of theorem `th{n}` of `steps` steps; with `done` its finished mark.
pub fn sound(n: usize, steps: u16, done: bool) -> Plant {
    of(th(n), steps, done)
}

pub fn of(theorem: u16, steps: u16, done: bool) -> Plant {
    let mut bytes = head(crc(), theorem, steps, 16 + 3 * usize::from(steps));
    bytes[11] = if done { 0xFE } else { 0xFF };
    Plant::new(theorem, bytes)
}

/// Written against another library.
pub fn changed(n: usize) -> Plant {
    let t = th(n);
    Plant::new(t, head([1, 2, 3, 4], t, 2, 22))
}

/// A version this app does not write.
pub fn damaged(n: usize) -> Plant {
    let t = th(n);
    let mut bytes = head(crc(), t, 2, 22);
    bytes[4] = 2;
    Plant::new(t, bytes)
}

/// Not a saved proof at all, named for `number`.
pub fn foreign(number: u16) -> Plant {
    Plant::new(number, vec![9; 5])
}

/// The model holding `plants`, on its Libraries screen.
pub fn libraries(plants: &[Plant]) -> Ui {
    let mut ui = Ui::new(
        vec![Installed {
            name: "logic".into(),
            bytes: bytes().to_vec(),
        }],
        Statuses {
            libraries: vec![vec![
                Status::Checked;
                mcpack::library::read(bytes()).unwrap().len()
            ]],
        },
    )
    .expect("the model loads the library");
    for p in plants {
        ui.plant_proof(p.number, p.bytes.clone(), p.archived);
    }
    ui
}

/// The model holding `plants`, on its My proofs screen.
pub fn model(plants: &[Plant]) -> Ui {
    let mut ui = libraries(plants);
    for _ in 0..4 {
        ui.press(Key::Down);
    }
    ui.press(Key::F1);
    assert!(
        matches!(ui.state(), State::MyProofs { .. }),
        "{:?}",
        ui.state()
    );
    ui
}

pub fn keys() -> [(u8, Key); 4] {
    [
        (1, Key::Up),
        (2, Key::Down),
        (3, Key::Left),
        (4, Key::Right),
    ]
}

/// The app with `plants` made in its symbol table and a My proofs frame in the stack's second place, not entered.
pub struct Screen {
    pub c: Caller,
    pub at: u16,
    pub ui: Ui,
}

pub fn open(real: bool, plants: &[Plant]) -> Screen {
    let mut c = if real {
        Caller::on_real_os(built())
    } else {
        Caller::boot(built())
    };
    plant_all(&mut c, real, plants);
    let at = frame_at(&mut c);
    let mut frame = vec![KIND_MYPROOFS];
    frame.resize(16, 0);
    c.m().load_ram(at, &frame);
    Screen {
        c,
        at,
        ui: model(plants),
    }
}

impl Screen {
    pub fn call(&mut self, label: &str, a: u8) -> Back {
        stub(&mut self.c, label, a, self.at, false)
    }

    /// The enter, the stack it used, and the frame's bytes after it.
    pub fn enter(&mut self) -> (Back, u16) {
        let back = self.call("myp_enter_far", 0xA5);
        assert_eq!(back.status(), 0, "the enter");
        let used = depth(&back);
        (back, used)
    }

    pub fn draw(&mut self) -> Back {
        self.call("myp_draw_far", 0xA5)
    }

    pub fn key(&mut self, scan: u8) -> (u8, Back) {
        let back = self.call("myp_key_far", scan);
        (back.status(), back)
    }

    pub fn bytes(&mut self) -> Vec<u8> {
        self.c.m().read_ram(self.at, 16)
    }

    pub fn shown(&mut self) -> Vec<u8> {
        self.c.app.frame()
    }

    /// The model's cursor and first row and the frame's.
    #[track_caller]
    pub fn same_position(&mut self, what: &str) {
        let State::MyProofs {
            cursor, top, count, ..
        } = self.ui.state()
        else {
            panic!("{what}: the model left My proofs")
        };
        let frame = self.bytes();
        assert_eq!(
            (usize::from(frame[1]), usize::from(frame[2])),
            (cursor, top),
            "{what}: cursor and first row"
        );
        assert!(count <= 255, "{what}");
    }

    /// Draws and compares the canvas with the model's frame.
    #[track_caller]
    pub fn same_frame(&mut self, what: &str) {
        self.draw();
        let got = self.shown();
        same_frame(what, &got, &pack(&self.ui.frame()));
        self.same_position(what);
    }
}
