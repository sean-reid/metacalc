//! Del on the My proofs screen through the real shell and its key wait: the notices, the question and every key in it, a
//! key held, ts_delete's entry watched across the keys, and the counts after a delete. Each body runs on the stub OS and,
//! ignored, on the reference OS; the frames are the model's and the variables are compared before and after.

use crate::app::TRY_PAGE;
use crate::myp_open::{Var, flash};
use crate::myp_shots_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::{Vars, same_vars, variables};
use crate::ui_support::same_frame;
use mcui::{Key, State};

/// The app on the My proofs screen over `vars`, the cursor on the first row.
pub fn on_proofs(real: bool, vars: &[Var]) -> Walker {
    let mut w = start_on(real);
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(DOWN);
    w.list.ui.press(Key::Down);
    quiet(&mut w);
    for var in vars {
        put(&mut w, var);
    }
    key(&mut w, F1, Key::F1);
    assert!(matches!(w.list.ui.state(), State::MyProofs { .. }));
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
    w
}

/// Runs until the frame has not changed for four stretches, then tells the model the scan is done.
pub fn quiet(w: &mut Walker) {
    let (mut last, mut same) = (w.list.run.frame(), 0);
    for _ in 0..400 {
        w.list.run.run(600_000);
        let now = w.list.run.frame();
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

/// `scan` on the app and `k` on the model, the frame then the model's. Returns how many blits the key drew and how many
/// times the app entered `watch`, a label of a page, while it ran on.
fn key_watching(w: &mut Walker, scan: u8, k: Key, watch: Option<(u8, &str)>) -> (u16, usize) {
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    let (blits, mut hits) = (w.list.run.blits(), 0);
    let at = watch.map(|(page, label)| (page, w.list.run.shell.app.label(label)));
    w.tap(scan);
    w.list.ui.press(k);
    w.list.log.push(k);
    for _ in 0..4 {
        let m = w.list.run.m();
        let start = m.clock();
        while let Some((page, at)) = at.filter(|_| m.clock().wrapping_sub(start) < 300_000) {
            hits += usize::from(m.run_to(page, at, 300_000) == mcemu::Reached::Target);
        }
        if at.is_none() {
            w.list.run.run(300_000);
        }
    }
    quiet(w);
    same_frame(
        &format!("after {scan:02X}"),
        &w.list.run.frame(),
        &w.list.shown(),
    );
    assert_eq!(
        w.list.run.depth(),
        w.list.ui.depth(),
        "after {scan:02X}: depth"
    );
    (w.list.run.blits() - blits, hits)
}

pub fn key(w: &mut Walker, scan: u8, k: Key) -> u16 {
    key_watching(w, scan, k, None).0
}

/// What a call must leave alone: the variables in RAM unless one is archived, and the stub's archive.
struct Snap(Option<Vars>, Vec<u8>);

fn snap(w: &mut Walker, archived: bool) -> Snap {
    let real = w.list.run.real;
    Snap(
        (!archived).then(|| variables(w)),
        if real { Vec::new() } else { flash(w) },
    )
}

#[track_caller]
fn same(what: &str, w: &mut Walker, before: &Snap, archived: bool) {
    let now = snap(w, archived);
    assert_eq!(now.1, before.1, "{what}: the archive");
    if let (Some(a), Some(b)) = (&now.0, &before.0) {
        same_vars(what, a, b);
    }
}

fn count(w: &mut Walker) -> usize {
    variables(w).0.len()
}

fn both(body: fn(bool)) {
    body(false);
}

fn del_on_an_archived_or_a_foreign_row_gives_its_notice_and_changes_nothing(real: bool) {
    for (var, name) in [
        (sound("tp1", 1).archived(), "archived"),
        (foreign("tp1"), "foreign"),
    ] {
        let archived = var.2;
        let mut w = on_proofs(real, &[var]);
        let before = snap(&mut w, archived);
        assert_eq!(
            key(&mut w, F5, Key::F5),
            1,
            "{name}: the notice is one blit"
        );
        assert_eq!(w.list.run.depth(), 3, "{name}: the notice over the list");
        assert_eq!(
            key(&mut w, CLEAR, Key::Clear),
            1,
            "{name}: back to the list"
        );
        assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
        same(name, &mut w, &before, archived);
    }
}

fn the_question_is_not_answered_by_a_key_held_and_every_key_but_f1_leaves_it_or_stays(real: bool) {
    let mut w = on_proofs(real, &[sound("tp1", 3), sound("tp2", 3)]);
    let before = snap(&mut w, false);
    let list = w.list.run.frame();
    w.list.run.press(F5);
    w.list.ui.press(Key::F5);
    w.list.run.run(8_000_000);
    w.list.run.release(F5);
    quiet(&mut w);
    same_frame("F5 held", &w.list.run.frame(), &w.list.shown());
    assert_ne!(w.list.run.frame(), list, "the question is drawn");
    assert_eq!(
        w.list.run.depth(),
        w.list.ui.depth(),
        "F5 held: the question"
    );
    same("F5 held", &mut w, &before, false);

    let stay = [
        (UP, Key::Up),
        (DOWN, Key::Down),
        (LEFT, Key::Left),
        (RIGHT, Key::Right),
        (F2, Key::F2),
        (F3, Key::F3),
        (F4, Key::F4),
        (LETTER, Key::Letter('A')),
    ];
    let question = w.list.run.frame();
    for (scan, k) in stay {
        assert_eq!(key(&mut w, scan, k), 0, "{scan:02X}: nothing blitted");
        assert_eq!(
            w.list.run.frame(),
            question,
            "{scan:02X}: the question stays"
        );
        same("stay", &mut w, &before, false);
    }
    for (scan, k) in [(F5, Key::F5), (ENTER, Key::Enter), (CLEAR, Key::Clear)] {
        assert_eq!(key(&mut w, scan, k), 1, "{scan:02X}: No draws the list");
        assert_eq!(w.list.run.frame(), list, "{scan:02X}: the list");
        same("no", &mut w, &before, false);
        key(&mut w, F5, Key::F5);
        assert_eq!(w.list.run.frame(), question, "asked again");
    }
}

fn ts_delete_is_entered_only_from_the_questions_f1(real: bool) {
    let watch = Some((TRY_PAGE, "ts_delete"));
    let rows = [
        one_step(),
        sound("tp1", 2),
        sound("tp2", 2).archived(),
        foreign("tp3"),
    ];
    let mut w = on_proofs(real, &rows);
    let list_keys = [
        (DOWN, Key::Down),
        (UP, Key::Up),
        (LEFT, Key::Left),
        (RIGHT, Key::Right),
        (F2, Key::F2),
        (F3, Key::F3),
        (F4, Key::F4),
        (LETTER, Key::Letter('A')),
    ];
    for (scan, k) in list_keys {
        assert_eq!(
            key_watching(&mut w, scan, k, watch).1,
            0,
            "{scan:02X} in the list"
        );
    }
    for (scan, k) in [(ENTER, Key::Enter), (F1, Key::F1)] {
        assert_eq!(
            key_watching(&mut w, scan, k, watch).1,
            0,
            "Open by {scan:02X}"
        );
        assert!(key(&mut w, CLEAR, Key::Clear) > 0, "back from Try");
    }
    for name in ["the second row", "the third row", "the fourth row"] {
        key(&mut w, DOWN, Key::Down);
        let (_, hits) = key_watching(&mut w, F5, Key::F5, watch);
        assert_eq!(hits, 0, "Del on {name} asks or gives a notice");
        for (scan, k) in [(F2, Key::F2), (UP, Key::Up), (LETTER, Key::Letter('A'))] {
            assert_eq!(
                key_watching(&mut w, scan, k, watch).1,
                0,
                "{name}: {scan:02X}"
            );
        }
        let (_, hits) = key_watching(&mut w, CLEAR, Key::Clear, watch);
        assert_eq!(hits, 0, "{name}: CLEAR");
    }
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
    let mut w2 = on_proofs(real, &[sound("tp1", 2)]);
    key(&mut w2, F5, Key::F5);
    let held = count(&mut w2);
    let (_, hits) = key_watching(&mut w2, F1, Key::F1, watch);
    assert_eq!(hits, 1, "F1 in the question enters ts_delete once");
    assert_eq!(count(&mut w2), held - 1, "the variable is gone");
}

fn the_count_on_libraries_after_a_delete_is_the_models(real: bool) {
    let mut w = on_proofs(real, &[sound("tp1", 1), sound("tp2", 1), sound("tp3", 1)]);
    key(&mut w, CLEAR, Key::Clear);
    let three = w.list.run.frame();
    key(&mut w, F1, Key::F1);
    key(&mut w, DOWN, Key::Down);
    key(&mut w, F5, Key::F5);
    let held = count(&mut w);
    key(&mut w, F1, Key::F1);
    assert_eq!(count(&mut w), held - 1, "one variable is gone");
    key(&mut w, CLEAR, Key::Clear);
    let libraries = w.list.run.frame();
    assert_ne!(libraries, three, "the count on Libraries changed");
}

#[test]
fn myp_del_shell_notices() {
    both(del_on_an_archived_or_a_foreign_row_gives_its_notice_and_changes_nothing);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_notices() {
    del_on_an_archived_or_a_foreign_row_gives_its_notice_and_changes_nothing(true);
}

#[test]
fn myp_del_shell_question_keys() {
    both(the_question_is_not_answered_by_a_key_held_and_every_key_but_f1_leaves_it_or_stays);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_question_keys() {
    the_question_is_not_answered_by_a_key_held_and_every_key_but_f1_leaves_it_or_stays(true);
}

#[test]
fn myp_del_shell_ts_delete_watch() {
    both(ts_delete_is_entered_only_from_the_questions_f1);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_ts_delete_watch() {
    ts_delete_is_entered_only_from_the_questions_f1(true);
}

#[test]
fn myp_del_shell_counts() {
    both(the_count_on_libraries_after_a_delete_is_the_models);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_counts() {
    the_count_on_libraries_after_a_delete_is_the_models(true);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_f5_twice_inside_the_keys_gap_asks_once() {
    let mut w = on_proofs(true, &[sound("tp1", 3)]);
    let before = snap(&mut w, false);
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(F5);
    w.list.ui.press(Key::F5);
    let keys = w.list.run.scr_keys();
    w.list.run.allow_raw_press();
    w.list.run.m().press_key(F5);
    w.list.run.run(100_000);
    w.list.run.m().release_key(F5);
    quiet(&mut w);
    assert_eq!(
        w.list.run.scr_keys(),
        keys,
        "the OS took the second F5 for the first's bounce"
    );
    same_frame("F5 twice", &w.list.run.frame(), &w.list.shown());
    assert_eq!(w.list.run.depth(), w.list.ui.depth(), "the question");
    same("F5 twice", &mut w, &before, false);
}
