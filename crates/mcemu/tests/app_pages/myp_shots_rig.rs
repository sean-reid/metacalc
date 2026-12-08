//! The rig of the My proofs captures: the app on the reference OS holding saved proofs, a key at a time, each screen read
//! from the LCD, written as a PNG and compared with the model's frame for the same variables and keys.

use crate::app::*;
use crate::myp_open::Var;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::{os_run_with, plant};
use crate::try_use::{log_name, saved, use_statements};
use mcglyph::Bitmap;
use mcui::{Key, State, Status};
use std::fmt::Write;
use std::path::PathBuf;

pub const OVEQ: &str = "oveqan12d";
pub const CUT: &str = "oveqan12dlonger";
pub const WIDE: &str = "oveqan12dlongerlabel";
const ARC: [u8; 3] = [0xEF, 0xD8, 0x4F];

/// The library of the captures: the Try tests' statements, 33 theorems `tp1` to `tp33` and three long labels.
pub fn built() -> &'static Built {
    static BUILT: std::sync::OnceLock<&'static Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let mut src = use_statements();
        for label in (1..=33)
            .map(|n| format!("tp{n}"))
            .chain([OVEQ, CUT, WIDE].map(String::from))
        {
            src += &format!("${{ {label}.1 $e |- ph $. {label} $p |- ph $= {label}.1 $. $}}\n");
        }
        crate::built::around("myp-shots", &crate::fixture::custom(&src))
    })
}

pub fn number(label: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == label)
        .unwrap_or_else(|| panic!("the library has no {label}"))
}

fn header() -> Vec<u8> {
    let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    h
}

/// A proof of `label` with `steps` steps from `goal`, which the list reads and Try does not unless the steps are real.
pub fn proof(label: &str, goal: u8, steps: u16) -> Var {
    let n = number(label);
    let steps: Vec<(u8, u16)> = (0..steps).map(|_| (0x80, 0)).collect();
    Var(n, saved(&header(), n, goal, &steps), false)
}

/// A sound proof of `label` with `steps` steps.
pub fn sound(label: &str, steps: u16) -> Var {
    proof(label, 1, steps)
}

/// The proof of `two` with one step, which opens by a replay in Try.
pub fn one_step() -> Var {
    let n = number("two");
    Var(
        n,
        saved(&header(), n, 1, &[(0x80, number("ax-mp") as u16)]),
        false,
    )
}

/// The proof of `two` finished.
pub fn finished() -> Var {
    let n = number("two");
    let steps = [
        (0x80, number("ax-mp") as u16),
        (0x82, 0x4001),
        (0x81, 0x4000),
    ];
    Var(n, saved(&header(), n, 0xFE, &steps), false)
}

pub fn foreign(label: &str) -> Var {
    Var(number(label), vec![9; 5], false)
}

/// The app on the reference OS and the model, on the Libraries screen with the cursor on logic.
pub fn start() -> Walker {
    start_on(true)
}

/// `start` on the reference OS or the stub OS.
pub fn start_on(real: bool) -> Walker {
    let built = built();
    let status = vec![Status::Checked; lib_of(built).len()];
    let values = crate::table::values(built, &status);
    let table = crate::table::of(built.library.as_ref().expect("a library"), &values);
    let list = if real {
        crate::try_marked::on_rom_marked(built, 0, &table, &status)
    } else {
        crate::list_rig::Lister::at_stage(built, Some((&table, &status)), 0)
    };
    let mut w = Walker::new(list, 0, built);
    w.gap = 600_000;
    w.mirrored = false;
    calculator_model(&mut w.list.ui);
    w
}

/// Puts `var` in the app's memory (archived through the OS when it says so) and in the model.
pub fn put(w: &mut Walker, var: &Var) {
    let Var(n, bytes, archived) = var;
    let name = log_name(*n);
    plant(w, &name, bytes);
    if *archived {
        w.list.run.shell.at_rest();
        if w.list.run.real {
            archive(w, &name);
        } else {
            w.list.run.m().archive_var(&name);
        }
    }
    w.list.ui.plant_proof(*n as u16, bytes.clone(), *archived);
}

/// Archives the AppVar `name` through the OS, on a stack that lies in bank C.
pub fn archive(w: &mut Walker, name: &str) {
    let sp = w.list.run.m().regs().sp;
    assert!(sp >= 0xC100, "the live stack {sp:04X} is in bank C");
    os_run_with(w, &ARC, name, [0x1234, 0x1234, 0x1234], sp - 0x40);
}

/// Libraries, then My proofs, as keys: the cursor starts on logic.
pub fn to_proofs(s: &mut Shots, w: &mut Walker) {
    s.key(w, DOWN, Key::Down);
    s.key(w, F1, Key::F1);
    assert!(matches!(w.list.ui.state(), State::MyProofs { .. }));
}

fn lcd(w: &mut Walker) -> Bitmap {
    let lcd = w.list.run.m().lcd();
    let mut b = Bitmap::new(96, 64);
    for y in 0..64 {
        for (x, &on) in lcd.row(y).iter().enumerate() {
            b.set(x, y, on);
        }
    }
    b
}

/// What the captures of one test write: the PNGs, and a line for each name saying whether the model's frame is the LCD's.
pub struct Shots {
    group: &'static str,
    dir: Option<PathBuf>,
    notes: String,
    differing: usize,
    taken: usize,
}

impl Shots {
    pub fn new(group: &'static str) -> Shots {
        let dir = std::env::var_os("MYP_SHOTS_DIR").map(PathBuf::from);
        if let Some(dir) = &dir {
            std::fs::create_dir_all(dir).expect("the capture directory");
        }
        Shots {
            group,
            dir,
            notes: String::new(),
            differing: 0,
            taken: 0,
        }
    }

    /// `scan` on the app and `key` on the model, then the app is let run until its screen stops changing.
    pub fn key(&mut self, w: &mut Walker, scan: u8, key: Key) {
        w.list.run.run(w.gap);
        w.list.run.shell.forget_model();
        w.tap(scan);
        w.list.ui.press_settled(key);
        w.list.log.push(key);
        settle(w);
    }

    /// The LCD as it is, named, and what the model's frame says about it.
    pub fn take(&mut self, w: &mut Walker, name: &str) {
        let (got, want) = (lcd(w), w.list.ui.frame());
        if let Some(dir) = &self.dir {
            let png = mcglyph::png::encode(&got, 6);
            std::fs::write(dir.join(format!("{name}.png")), png).expect("a capture");
        }
        let differ: Vec<(usize, usize)> = (0..64)
            .flat_map(|y| (0..96).map(move |x| (x, y)))
            .filter(|&(x, y)| got.get(x, y) != want.get(x, y))
            .collect();
        self.taken += 1;
        if differ.is_empty() {
            writeln!(self.notes, "{name}: equal").unwrap();
            return;
        }
        self.differing += 1;
        let span = |f: fn(&(usize, usize)) -> usize| {
            let (lo, hi) = (
                differ.iter().map(f).min().unwrap(),
                differ.iter().map(f).max().unwrap(),
            );
            format!("{lo} to {hi}")
        };
        writeln!(
            self.notes,
            "{name}: {} pixels differ, rows {}, columns {}",
            differ.len(),
            span(|p| p.1),
            span(|p| p.0)
        )
        .unwrap();
    }

    /// Writes the notes beside the PNGs, and fails when a capture differs from the model.
    pub fn finish(self) {
        assert!(self.taken > 0, "nothing was captured");
        print!("{}", self.notes);
        if let Some(dir) = &self.dir {
            std::fs::write(dir.join(format!("compare-{}.txt", self.group)), &self.notes)
                .expect("the notes");
        }
        assert_eq!(
            self.differing, 0,
            "{} of {} captures differ from the model:\n{}",
            self.differing, self.taken, self.notes
        );
    }
}

/// Runs the app until its LCD has not changed for four stretches of 600,000 T-states; a Try screen's scan is done by then.
pub fn settle(w: &mut Walker) {
    let (mut last, mut same) = (lcd(w), 0);
    for _ in 0..400 {
        w.list.run.run(600_000);
        let now = lcd(w);
        same = if now == last { same + 1 } else { 0 };
        last = now;
        if same == 4 {
            break;
        }
    }
    assert_eq!(same, 4, "the screen never settled");
    if let Some((_, true, _)) = crate::try_pending::scan_state(&mut w.list) {
        w.list.ui.set_filling(None);
    }
}

impl Shots {
    /// `key` pressed `n` times with nothing captured between.
    pub fn keys(&mut self, w: &mut Walker, n: usize, scan: u8, key: Key) {
        for _ in 0..n {
            w.list.run.run(w.gap);
            w.list.run.shell.forget_model();
            w.tap(scan);
            w.list.ui.press(key);
            w.list.log.push(key);
            w.list.run.run(300_000);
        }
        settle(w);
    }
}

/// Removes the variable of theorem `n` from the app and the model.
pub fn remove(w: &mut Walker, n: usize) {
    w.list.run.shell.at_rest();
    let name = log_name(n);
    let f = crate::try_open::os_run(w, &["ts_os_find"], &name, [0x1234, 0x1234, 0]);
    crate::try_open::os_run(w, &["ts_os_delete"], &name, [f.bc, f.de, f.hl]);
    w.list.ui.remove_proof(n as u16);
}
