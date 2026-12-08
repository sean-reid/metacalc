//! Open on the My proofs screen, through the shell: ENTER and F1 on a row push Try for a sound proof in RAM and a notice
//! for any other, each frame compared with the model's from the key to the settled screen, and CLEAR comes back to the list
//! with the cursor on the same proof. The saved proofs are AppVars written into the app's memory, and for the model the
//! same bytes planted. Each body runs on the stub OS.

use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::{header, plant};
use crate::try_pending::{next_try_blit, settled_phases_of};
use crate::try_screen::{same_vars, variables};
use crate::try_use::{log_name, number, saved};
use crate::ui_support::same_frame;
use mcui::{Key, State, Status};

pub const KIND_MYPROOFS: u8 = 12;
pub const KIND_TRY: u8 = 11;

/// A saved variable: the theorem's number, its bytes and whether it is archived.
#[derive(Clone)]
pub struct Var(pub usize, pub Vec<u8>, pub bool);

/// A proof of `theorem` with `steps` from `goal`, as the app saves it.
pub fn proof(theorem: &str, goal: u8, steps: &[(u8, u16)]) -> Var {
    let n = number(theorem);
    Var(n, saved(&header(), n, goal, steps), false)
}

/// The proof of `two` with one step, which opens by a replay.
pub fn one_step() -> Var {
    proof("two", 1, &[(0x80, number("ax-mp") as u16)])
}

impl Var {
    pub fn archived(self) -> Var {
        Var(self.0, self.1, true)
    }

    /// The header as another library wrote it.
    pub fn changed(mut self) -> Var {
        self.1[5..9].copy_from_slice(&[1, 2, 3, 4]);
        self
    }

    /// A version this app does not write.
    pub fn damaged(mut self) -> Var {
        self.1[4] = 2;
        self
    }

    /// The sum of the steps wrong, which only Try reads.
    pub fn badsum(mut self) -> Var {
        self.1[14] ^= 1;
        self
    }
}

/// The app and the model on the My proofs screen holding `vars`, the cursor on the first row.
pub fn on_proofs(real: bool, vars: &[Var]) -> Walker {
    on_proofs_in(crate::try_use::built(), real, vars)
}

/// `on_proofs` over the library of `built`, on the reference OS or the stub OS.
pub fn on_proofs_in(built: &'static crate::app::Built, real: bool, vars: &[Var]) -> Walker {
    on_proofs_with(built, real, vars, &[])
}

/// `on_proofs_in` with the AppVars `extra` (a name and its bytes) made in the app's memory before the list is entered.
pub fn on_proofs_with(
    built: &'static crate::app::Built,
    real: bool,
    vars: &[Var],
    extra: &[(&str, Vec<u8>)],
) -> Walker {
    let status = vec![Status::Checked; lib_of(built).len()];
    let values = crate::table::values(built, &status);
    let table = crate::table::of(built.library.as_ref().expect("a library"), &values);
    if real {
        return on_proofs_real(built, &table, &status, vars, extra);
    }
    let list = Lister::at_stage(built, Some((&table, &status)), 0);
    let mut w = Walker::new(list, 0, built);
    w.mirrored = false;
    calculator_model(&mut w.list.ui);
    for var in vars {
        plant_var(&mut w, var, false);
    }
    for (name, bytes) in extra {
        plant(&mut w, name, bytes);
    }
    assert!(w.key(DOWN, Key::Down), "to My proofs");
    for Var(n, bytes, archived) in vars {
        w.list.ui.plant_proof(*n as u16, bytes.clone(), *archived);
    }
    assert!(w.key(F1, Key::F1), "My proofs opens");
    assert!(matches!(w.list.ui.state(), State::MyProofs { .. }));
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
    w
}

fn on_proofs_real(
    built: &'static crate::app::Built,
    table: &[u8],
    status: &[Status],
    vars: &[Var],
    extra: &[(&str, Vec<u8>)],
) -> Walker {
    let list = crate::try_marked::on_rom_marked(built, 0, table, status);
    let mut w = Walker::new(list, 0, built);
    w.gap = 600_000;
    w.mirrored = false;
    calculator_model(&mut w.list.ui);
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(DOWN);
    w.list.ui.press(Key::Down);
    crate::myp_del_shell::quiet(&mut w);
    for var in vars {
        plant_var(&mut w, var, true);
        w.list.ui.plant_proof(var.0 as u16, var.1.clone(), var.2);
    }
    for (name, bytes) in extra {
        plant(&mut w, name, bytes);
    }
    crate::myp_del_shell::key(&mut w, F1, Key::F1);
    assert!(matches!(w.list.ui.state(), State::MyProofs { .. }));
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
    w
}

/// Writes `var` into the app's memory, archived through the OS when it says so.
fn plant_var(w: &mut Walker, var: &Var, real: bool) {
    let Var(n, bytes, archived) = var;
    let name = log_name(*n);
    plant(w, &name, bytes);
    if *archived {
        w.list.run.shell.at_rest();
        archive_var(w, &name, real);
    }
}

/// Archives the AppVar `name` on the OS the walker runs.
pub fn archive_var(w: &mut Walker, name: &str, real: bool) {
    if real {
        crate::myp_shots_rig::archive(w, name);
    } else {
        w.list.run.m().archive_var(name);
    }
}

/// The key `scan` on the row under the cursor, for a proof that opens in Try: the blits to the settled frame, compared.
#[track_caller]
pub fn open_settled(w: &mut Walker, scan: u8, key: Key, what: &str) {
    open_settled_in(crate::try_use::built(), w, scan, key, what);
}

/// `open_settled` for a walker over the library of `built`.
#[track_caller]
pub fn open_settled_in(
    built: &'static crate::app::Built,
    w: &mut Walker,
    scan: u8,
    key: Key,
    what: &str,
) {
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.tap(scan);
    let lib = lib_of(built);
    settled_phases_of(w, &want, what, &|n| lib.label(n).to_string());
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: Try is open");
}

/// The key `scan` on a row Try refuses: the frames until the model's notice.
#[track_caller]
pub fn open_refused(w: &mut Walker, scan: u8, key: Key, what: &str) {
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.tap(scan);
    let mut last = Vec::new();
    for _ in 0..200 {
        last = next_try_blit(&mut w.list);
        if last == want {
            break;
        }
    }
    same_frame(what, &last, &want);
    w.list.run.run(300_000);
}

/// CLEAR for the app and the model, the list's frame compared and the cursor where it was.
#[track_caller]
pub fn back(w: &mut Walker, what: &str) {
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR draws the list");
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS, "{what}: the list");
}

/// What the stub OS's archive holds: the pages archived variables are written to.
pub fn flash(w: &mut Walker) -> Vec<u8> {
    if w.list.run.real {
        return Vec::new();
    }
    let page = 0x50;
    (page..page + 2)
        .flat_map(|p| w.list.run.m().read_flash(p, 0, 0x4000))
        .collect()
}

#[track_caller]
pub fn ts_flag(w: &mut Walker) -> u8 {
    let at = w.list.run.shell.app.label("ts_flag");
    w.list.run.shell.app.peek(at, 1)[0]
}

/// The variables of the OS, unless one is archived, which the walk cannot read.
fn variables_of(w: &mut Walker, archived: bool) -> Option<crate::try_screen::Vars> {
    (!archived).then(|| variables(w))
}

/// How many times the app enters Try while `scan` is tapped and the frame it draws settles: the entry of the Try screen's
/// kind, `try_enter_far`, by PC, with the model's frame then compared.
#[track_caller]
pub fn enters_try(w: &mut Walker, scan: u8, key: Key) -> usize {
    let (at, mut entered) = (w.list.run.shell.app.label("try_enter_far"), 0);
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    let blits = w.list.run.blits();
    w.tap(scan);
    w.list.ui.press(key);
    w.list.log.push(key);
    for _ in 0..6 {
        let m = w.list.run.m();
        let start = m.clock();
        while m.clock().wrapping_sub(start) < 300_000 {
            if m.run_to(crate::realos::BASE, at, 300_000) == mcemu::Reached::Target {
                entered += 1;
            }
        }
    }
    assert!(w.list.run.blits() > blits, "the key drew a frame");
    same_frame(
        "the frame after the key",
        &w.list.run.frame(),
        &w.list.shown(),
    );
    entered
}

const KEYS: [(u8, Key); 2] = [(ENTER, Key::Enter), (F1, Key::F1)];

fn a_sound_proof_opens_in_try_on_the_models_frame_and_closes_back_to_the_list(real: bool) {
    let cases = [
        ("one step", one_step()),
        (
            "finished",
            proof(
                "two",
                0xFE,
                &[
                    (0x80, number("ax-mp") as u16),
                    (0x82, 0x4001),
                    (0x81, 0x4000),
                ],
            ),
        ),
    ];
    for (name, var) in cases {
        for (scan, key) in KEYS {
            let what = format!("{name} by {scan:02X}");
            let mut w = on_proofs(real, std::slice::from_ref(&var));
            assert_eq!(ts_flag(&mut w), 0, "{what}: no session in the list");
            let before = variables(&mut w);
            open_settled(&mut w, scan, key, &what);
            assert_eq!(ts_flag(&mut w), 0xA5, "{what}: the session is open");
            back(&mut w, &what);
            assert_eq!(ts_flag(&mut w), 0, "{what}: the session is closed");
            same_vars(&what, &variables(&mut w), &before);
        }
    }
}

fn a_proof_whose_sum_is_wrong_gets_trys_damaged_notice(real: bool) {
    for (scan, key) in KEYS {
        let what = format!("wrong sum by {scan:02X}");
        let mut w = on_proofs(real, &[one_step().badsum()]);
        let before = variables(&mut w);
        open_refused(&mut w, scan, key, &what);
        back(&mut w, &what);
        same_vars(&what, &variables(&mut w), &before);
    }
}

fn a_row_that_is_not_sound_in_ram_or_is_archived_shows_its_notice_and_pushes_no_try(real: bool) {
    let cases = [
        ("changed", one_step().changed()),
        ("damaged", one_step().damaged()),
        ("foreign", Var(number("two"), vec![9; 5], false)),
        ("archived", one_step().archived()),
        ("archived changed", one_step().changed().archived()),
        ("archived damaged", one_step().damaged().archived()),
        ("archived foreign", Var(number("two"), vec![9; 5], true)),
        ("foreign at 16", Var(number("two"), vec![9; 16], false)),
        ("foreign at 400", Var(number("two"), vec![9; 400], false)),
    ];
    for (scan, key) in KEYS {
        let mut w = on_proofs(real, &[one_step()]);
        let tries = enters_try(&mut w, scan, key);
        assert!(
            tries >= 1,
            "a sound row by {scan:02X}: Try is entered, {tries}"
        );
    }
    for (name, var) in cases {
        for (scan, key) in KEYS {
            let what = format!("{name} by {scan:02X}");
            let mut w = on_proofs(real, std::slice::from_ref(&var));
            let (before, archive) = (variables_of(&mut w, var.2), flash(&mut w));
            let tries = enters_try(&mut w, scan, key);
            assert_eq!(tries, 0, "{what}: Try is never entered");
            assert!(
                crate::try_use::appvar(&mut w, "MCWORK").is_none(),
                "{what}: no workspace"
            );
            assert_eq!(w.list.run.depth(), 3, "{what}: the notice over the list");
            assert_eq!(ts_flag(&mut w), 0, "{what}: no session");
            back(&mut w, &what);
            assert_eq!(flash(&mut w), archive, "{what}: the archive");
            if let Some(before) = before {
                same_vars(&what, &variables(&mut w), &before);
            }
        }
    }
}

#[test]
fn myp_open_sound() {
    a_sound_proof_opens_in_try_on_the_models_frame_and_closes_back_to_the_list(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_sound() {
    a_sound_proof_opens_in_try_on_the_models_frame_and_closes_back_to_the_list(true);
}

#[test]
fn myp_open_wrong_sum() {
    a_proof_whose_sum_is_wrong_gets_trys_damaged_notice(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_wrong_sum() {
    a_proof_whose_sum_is_wrong_gets_trys_damaged_notice(true);
}

#[test]
fn myp_open_notices() {
    a_row_that_is_not_sound_in_ram_or_is_archived_shows_its_notice_and_pushes_no_try(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_notices() {
    a_row_that_is_not_sound_in_ram_or_is_archived_shows_its_notice_and_pushes_no_try(true);
}
