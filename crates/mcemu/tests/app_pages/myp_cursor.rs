//! The cursor and the first row shown when the table changes under My proofs and a screen above it closes: a power down and ON,
//! a notice, and Try. Also what the enter, a draw and every key of the list leave alone. Each body runs on the stub OS and,
//! ignored, on the reference OS.

use crate::myp_del_watch::{key, on_proofs, quiet};
use crate::myp_open::{KIND_MYPROOFS, Var, ts_flag};
use crate::myp_power::{happen_around, letter, model_over};
use crate::myp_shots_rig::*;
use crate::myp_snap::{same, snap};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;

fn proofs(n: usize) -> Vec<Var> {
    (1..=n).map(|i| sound(&format!("tp{i}"), 2)).collect()
}

/// `all` less its row `gone`.
fn without(all: &[Var], gone: usize) -> Vec<Var> {
    let mut left = all.to_vec();
    left.remove(gone);
    left
}

/// The list over `vars` with the cursor on row `at`, as the keys put it there.
fn list_at(real: bool, vars: &[Var], at: usize) -> Walker {
    let mut w = on_proofs(real, vars);
    for _ in 0..at {
        key(&mut w, DOWN, Key::Down);
    }
    w
}

/// The list is the model's over `left` with the cursor on row `want`, and it is still a list: the model is moved on to it and
/// a key down and up lands where the model does.
#[track_caller]
fn is_list(w: &mut Walker, left: &[Var], want: usize, what: &str) {
    let model = model_over(left, want, false);
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS, "{what}: the list");
    same_frame(what, &w.list.run.frame(), &model::frame(&model));
    w.list.ui = model;
    key(w, DOWN, Key::Down);
    key(w, UP, Key::Up);
}

#[derive(Clone, Copy, Debug)]
enum Via {
    Power,
    Try,
}

/// `act` made to the variables while a screen is above the list, which closes and leaves the list refreshed. Through the power
/// the table changes while the power is off; through Try Open is pressed on the cursor's proof and CLEAR closes Try after `act`.
#[track_caller]
fn refreshed(
    (real, via): (bool, Via),
    vars: &[Var],
    at: usize,
    act: &dyn Fn(&mut Walker),
    left: &[Var],
    want: usize,
    what: &str,
) {
    let what = format!("{via:?}: {what}");
    let mut w = list_at(real, vars, at);
    match via {
        Via::Power => {
            happen_around(&mut w, real, &what, |w| act(w));
            letter(&mut w);
        }
        Via::Try => {
            key(&mut w, ENTER, Key::Enter);
            assert_eq!(w.list.run.depth(), 3, "{what}: Try is up");
            act(&mut w);
            key(&mut w, CLEAR, Key::Clear);
            assert_eq!(w.list.run.depth(), 2, "{what}: Try is closed");
        }
    }
    is_list(&mut w, left, want, &what);
}

fn the_cursor_follows_its_proof_through_a_refresh(real: bool) {
    let five = proofs(5);
    for via in [Via::Power, Via::Try] {
        if !matches!(via, Via::Try) {
            refreshed(
                (real, via),
                &five,
                2,
                &|w| remove(w, five[2].0),
                &without(&five, 2),
                2,
                "the cursor's own proof removed",
            );
            refreshed(
                (real, via),
                &five,
                4,
                &|w| remove(w, five[4].0),
                &without(&five, 4),
                3,
                "the last row removed",
            );
        }
        refreshed(
            (real, via),
            &five,
            1,
            &|w| remove(w, five[3].0),
            &without(&five, 3),
            1,
            "a row below removed",
        );
        refreshed(
            (real, via),
            &five,
            3,
            &|w| remove(w, five[0].0),
            &without(&five, 0),
            2,
            "a row above removed",
        );
        let lower = five[1..].to_vec();
        let planted = sound("tp1", 2);
        let mut all = vec![planted.clone()];
        all.extend(lower.clone());
        refreshed(
            (real, via),
            &lower,
            2,
            &|w| put(w, &planted),
            &all,
            3,
            "a row planted above",
        );
    }
}

/// The question is open on the cursor's proof when the table changes under it, and Yes is refused with the notice: the proof is
/// gone, or it was replaced and a proof was planted above it. The notice closes on the list as the model refreshes it.
fn a_notice_that_closes_leaves_the_list_refreshed(real: bool) {
    let five = proofs(5);
    let mut w = list_at(real, &five, 2);
    key(&mut w, F5, Key::F5);
    remove(&mut w, five[2].0);
    key(&mut w, F1, Key::F1);
    assert_eq!(w.list.run.depth(), 3, "gone: the notice is up");
    key(&mut w, CLEAR, Key::Clear);
    is_list(&mut w, &without(&five, 2), 2, "gone, the notice closed");

    let lower = five[1..].to_vec();
    let (held, longer, planted) = (lower[2].clone(), sound("tp4", 3), sound("tp1", 2));
    let mut w = list_at(real, &lower, 2);
    key(&mut w, F5, Key::F5);
    remove(&mut w, held.0);
    put(&mut w, &longer);
    put(&mut w, &planted);
    key(&mut w, F1, Key::F1);
    assert_eq!(w.list.run.depth(), 3, "changed: the notice is up");
    key(&mut w, CLEAR, Key::Clear);
    let all = [
        planted,
        lower[0].clone(),
        lower[1].clone(),
        longer,
        lower[3].clone(),
    ];
    is_list(&mut w, &all, 3, "changed, the notice closed");
}

fn the_first_row_is_pulled_down_when_the_end_of_the_list_goes(real: bool) {
    for via in [Via::Power] {
        for rows in [7, 8] {
            let all = proofs(rows);
            let what = format!("{rows} rows scrolled to the end, the first removed");
            refreshed(
                (real, via),
                &all,
                rows - 1,
                &|w| remove(w, all[0].0),
                &all[1..],
                rows - 2,
                &what,
            );
        }
    }
}

fn no_key_of_the_list_changes_a_variable_or_the_session(real: bool) {
    let mut vars = proofs(8);
    vars.push(sound("tp20", 2).archived());
    vars.push(foreign("tp21"));
    let mut w = start_on(real);
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(DOWN);
    w.list.ui.press(Key::Down);
    quiet(&mut w);
    for var in &vars {
        put(&mut w, var);
    }
    let before = snap(&mut w);
    assert_eq!(ts_flag(&mut w), 0);
    key(&mut w, F1, Key::F1);
    let keys = [
        (DOWN, Key::Down),
        (RIGHT, Key::Right),
        (RIGHT, Key::Right),
        (DOWN, Key::Down),
        (LEFT, Key::Left),
        (UP, Key::Up),
        (F2, Key::F2),
        (F3, Key::F3),
        (F4, Key::F4),
        (LETTER, Key::Letter('A')),
        (LEFT, Key::Left),
        (LEFT, Key::Left),
    ];
    same("the enter", &snap(&mut w), &before);
    assert_eq!(ts_flag(&mut w), 0, "after the enter: no session");
    for (scan, k) in keys {
        key(&mut w, scan, k);
        same(&format!("after {scan:02X}"), &snap(&mut w), &before);
        assert_eq!(ts_flag(&mut w), 0, "after {scan:02X}: no session");
    }
}

#[test]
fn myp_cursor_follows() {
    the_cursor_follows_its_proof_through_a_refresh(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_cursor_follows() {
    the_cursor_follows_its_proof_through_a_refresh(true);
}

#[test]
fn myp_cursor_notice() {
    a_notice_that_closes_leaves_the_list_refreshed(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_cursor_notice() {
    a_notice_that_closes_leaves_the_list_refreshed(true);
}

#[test]
fn myp_cursor_pull_down() {
    the_first_row_is_pulled_down_when_the_end_of_the_list_goes(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_cursor_pull_down() {
    the_first_row_is_pulled_down_when_the_end_of_the_list_goes(true);
}

#[test]
fn myp_list_keys_change_nothing() {
    no_key_of_the_list_changes_a_variable_or_the_session(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_list_keys_change_nothing() {
    no_key_of_the_list_changes_a_variable_or_the_session(true);
}
