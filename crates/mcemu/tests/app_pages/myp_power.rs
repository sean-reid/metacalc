//! The power going while My proofs is up, in the question Del asks and in the list: ON, and an automatic power down with the
//! key after it. The shell enters the screen again after a power down, and the question is drawn again from the frame; nothing
//! is deleted by any of it, and a variable that changed while the calculator was off is read from the table, not from the
//! frame. Each body runs on the stub OS and, ignored, on the reference OS. The variables are compared before and after through
//! myp_snap.rs, and the frames with the model's, or with a model built over the variables as they are after the change.

use crate::myp_del_watch::{key, on_proofs, quiet};
use crate::myp_open::Var;
use crate::myp_shots_rig::*;
use crate::myp_snap::{only_gone, same, snap};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_wake::{asleep, timer_power_down, wake_by_on};
use crate::try_use::log_name;
use crate::ui_support::same_frame;
use mcemu::Machine;
use mcui::{Key, Status, Ui};

#[derive(Clone, Copy, Debug)]
enum Event {
    Auto,
    On,
}

const EVENTS: [Event; 2] = [Event::Auto, Event::On];

fn rows() -> [Var; 3] {
    [sound("tp1", 3), sound("tp2", 3), sound("tp3", 3)]
}

fn name(var: &Var) -> String {
    log_name(var.0)
}

/// The model of the screen over `vars` with the cursor on row `cursor`, in the question when `ask`.
pub fn model_over(vars: &[Var], cursor: usize, ask: bool) -> Ui {
    let status = vec![Status::Checked; lib_of(built()).len()];
    let mut ui = model::ui(built(), &status);
    calculator_model(&mut ui);
    ui.press(Key::Down);
    for var in vars {
        ui.plant_proof(var.0 as u16, var.1.clone(), var.2);
    }
    ui.press(Key::F1);
    for _ in 0..cursor {
        ui.press(Key::Down);
    }
    if ask {
        ui.press(Key::F5);
    }
    ui
}

/// The row of `var` among `vars` as the screen sorts sound rows: by number.
fn row_of(vars: &[Var], var: &Var) -> usize {
    let mut numbers: Vec<usize> = vars.iter().map(|v| v.0).collect();
    numbers.sort();
    numbers.iter().position(|&n| n == var.0).expect("listed")
}

/// ON pressed and released, or the OS's own power down and the ON that wakes it; on the stub the power down is the LCD's pixels
/// over saveSScreen. Neither reaches the screen.
#[track_caller]
fn happen(w: &mut Walker, real: bool, event: Event, what: &str) {
    let keys = w.list.run.scr_keys();
    match (event, real) {
        (Event::Auto, false) => w.list.run.shell.power_down(),
        (Event::Auto, true) => {
            timer_power_down(w, what);
            wake_by_on(w, what);
        }
        (Event::On, _) => {
            w.list.run.m().press_key(Machine::KEY_ON);
            w.list.run.run(600_000);
            w.list.run.m().release_key(Machine::KEY_ON);
            w.list.run.run(900_000);
            assert!(!asleep(w), "{what}: ON did not power the OS down");
        }
    }
    assert_eq!(
        w.list.run.scr_keys(),
        keys,
        "{what}: the event reached no screen"
    );
}

/// LETTER, a key every state of the screen leaves alone, tapped on the app only; the screen is let settle.
pub fn letter(w: &mut Walker) {
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(LETTER);
    quiet(w);
}

fn the_question_waits_and_asks_again_after_the_power_goes(real: bool) {
    for event in EVENTS {
        let what = format!("{event:?}");
        let mut w = on_proofs(real, &rows());
        key(&mut w, DOWN, Key::Down);
        let list = w.list.run.frame();
        key(&mut w, F5, Key::F5);
        let asked = w.list.run.frame();
        assert_ne!(asked, list, "{what}: the question is drawn");
        let before = snap(&mut w);
        happen(&mut w, real, event, &what);
        same(&format!("{what}: the event"), &snap(&mut w), &before);
        key(&mut w, LETTER, Key::Letter('A'));
        assert_eq!(
            w.list.run.frame(),
            asked,
            "{what}: the question is drawn again"
        );
        same_frame(
            &what,
            &w.list.run.frame(),
            &model::frame(&model_over(&rows(), 1, true)),
        );
        assert_eq!(w.list.run.depth(), w.list.ui.depth(), "{what}: depth");
        same(&format!("{what}: the key"), &snap(&mut w), &before);

        key(&mut w, F5, Key::F5);
        assert_eq!(w.list.run.frame(), list, "{what}: No draws the list");
        same(&format!("{what}: No"), &snap(&mut w), &before);

        let mut w = on_proofs(real, &rows());
        key(&mut w, DOWN, Key::Down);
        key(&mut w, F5, Key::F5);
        happen(&mut w, real, event, &what);
        key(&mut w, LETTER, Key::Letter('A'));
        assert_eq!(w.list.run.frame(), asked, "{what}: asked again");
        let before = snap(&mut w);
        key(&mut w, F1, Key::F1);
        let target = name(&rows()[1]);
        only_gone(&format!("{what}: Yes"), &snap(&mut w), &before, &target);
        same_frame(
            &what,
            &w.list.run.frame(),
            &model::frame(&model_over(
                &[rows()[0].clone(), rows()[2].clone()],
                1,
                false,
            )),
        );
    }
}

fn a_proof_removed_while_the_power_was_off_gives_the_list_back(real: bool) {
    for (at, kept_cursor) in [(1, 1), (2, 1)] {
        let what = format!("row {at} removed");
        let all = rows();
        let mut w = on_proofs(real, &all);
        for _ in 0..at {
            key(&mut w, DOWN, Key::Down);
        }
        key(&mut w, F5, Key::F5);
        happen_around(&mut w, real, &what, |w| remove(w, all[at].0));
        let left: Vec<Var> = all
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != at)
            .map(|(_, v)| v.clone())
            .collect();
        let want = model_over(&left, kept_cursor, false);
        letter(&mut w);
        same_frame(&what, &w.list.run.frame(), &model::frame(&want));
        assert_eq!(w.list.run.top_kind(), crate::myp_open::KIND_MYPROOFS);
        w.list.ui = want;
        key(&mut w, F5, Key::F5);
        key(&mut w, F5, Key::F5);
    }
}

/// A change `act` made to the variables while the power is off: on the stub after the power down, on the reference OS before
/// the OS's timer, which leaves the memory as it is.
pub fn happen_around(w: &mut Walker, real: bool, what: &str, act: impl FnOnce(&mut Walker)) {
    if real {
        act(w);
        happen(w, true, Event::Auto, what);
    } else {
        happen(w, false, Event::Auto, what);
        act(w);
    }
}

fn a_proof_replaced_while_the_power_was_off_asks_again_and_f1_says_not_deleted(real: bool) {
    let all = rows();
    let longer = sound("tp2", 5);
    let mut w = on_proofs(real, &all);
    key(&mut w, DOWN, Key::Down);
    key(&mut w, F5, Key::F5);
    happen_around(&mut w, real, "replaced", |w| {
        remove(w, all[1].0);
        put(w, &longer);
    });
    letter(&mut w);
    let now = [all[0].clone(), longer.clone(), all[2].clone()];
    same_frame(
        "the question for the new proof",
        &w.list.run.frame(),
        &model::frame(&model_over(&now, 1, true)),
    );
    let before = snap(&mut w);
    key(&mut w, F1, Key::F1);
    assert_eq!(w.list.run.depth(), 3, "the notice over the list");
    same("F1 on the stale question", &snap(&mut w), &before);
    key(&mut w, CLEAR, Key::Clear);
    same("the notice closed", &snap(&mut w), &before);
}

fn the_list_comes_back_the_same_and_shows_a_proof_planted_while_the_power_was_off(real: bool) {
    for event in EVENTS {
        let what = format!("{event:?}");
        let mut w = on_proofs(real, &[sound("tp2", 2), sound("tp3", 2), sound("tp4", 2)]);
        key(&mut w, DOWN, Key::Down);
        let list = w.list.run.frame();
        let before = snap(&mut w);
        happen(&mut w, real, event, &what);
        key(&mut w, LETTER, Key::Letter('A'));
        assert_eq!(w.list.run.frame(), list, "{what}: the same frame");
        same(&what, &snap(&mut w), &before);
    }
    for planted in [sound("tp1", 4), sound("tp9", 4)] {
        let what = format!("{} planted", name(&planted));
        let start = [sound("tp2", 2), sound("tp3", 2), sound("tp4", 2)];
        let mut w = on_proofs(real, &start);
        key(&mut w, DOWN, Key::Down);
        let held = start[1].clone();
        happen_around(&mut w, real, &what, |w| put(w, &planted));
        letter(&mut w);
        let all = [
            start[0].clone(),
            start[1].clone(),
            start[2].clone(),
            planted.clone(),
        ];
        let at = row_of(&all, &held);
        let want = model_over(&all, at, false);
        same_frame(&what, &w.list.run.frame(), &model::frame(&want));
        let moved = row_of(&all, &held) != 1;
        assert_eq!(
            moved,
            planted.0 < held.0,
            "{what}: the cursor moves only for a row above"
        );
        w.list.ui = want;
        key(&mut w, DOWN, Key::Down);
    }
}

#[test]
fn myp_power_question() {
    the_question_waits_and_asks_again_after_the_power_goes(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_power_question() {
    the_question_waits_and_asks_again_after_the_power_goes(true);
}

#[test]
fn myp_power_removed() {
    a_proof_removed_while_the_power_was_off_gives_the_list_back(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_power_removed() {
    a_proof_removed_while_the_power_was_off_gives_the_list_back(true);
}

#[test]
fn myp_power_replaced() {
    a_proof_replaced_while_the_power_was_off_asks_again_and_f1_says_not_deleted(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_power_replaced() {
    a_proof_replaced_while_the_power_was_off_asks_again_and_f1_says_not_deleted(true);
}

#[test]
fn myp_power_list() {
    the_list_comes_back_the_same_and_shows_a_proof_planted_while_the_power_was_off(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_power_list() {
    the_list_comes_back_the_same_and_shows_a_proof_planted_while_the_power_was_off(true);
}
