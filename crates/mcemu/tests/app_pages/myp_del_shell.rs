//! Del on the My proofs screen through the real shell and its key wait: the notices, the question and every key in it, a key
//! held, the OS's bounce rule on a second F5, which variable a Yes deletes, and the counts after a delete. Each body runs on
//! the stub OS and, ignored, on the reference OS; the frames are the model's and every variable, the symbol table and the
//! archive are compared before and after (myp_snap.rs). The keys that must never reach a delete are in myp_del_keys.rs.

use crate::keys::PROBES;
pub use crate::myp_del_watch::{key, on_proofs, quiet};
use crate::myp_del_watch::{key_watching, probe_watching};
use crate::myp_open::Var;
use crate::myp_shots_rig::*;
use crate::myp_snap::{Snap, only_gone, same, snap};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::variables;
use crate::try_use::log_name;
use crate::ui_support::same_frame;
use mcui::Key;

/// A snapshot with something in it: variables, a symbol table, and the archive when `archived` rows were planted.
pub fn snapped(w: &mut Walker, archived: bool) -> Snap {
    let s = snap(w);
    assert!(!s.vars.0.is_empty(), "the snapshot holds variables");
    assert!(!s.table.is_empty(), "the snapshot holds the symbol table");
    assert_eq!(
        !s.flash.is_empty(),
        archived,
        "the snapshot holds the archive"
    );
    s
}

fn count(w: &mut Walker) -> usize {
    variables(w).0.len()
}

/// The OS ignores a key pressed again within about 42 ms of its release: 252,000 T-states at 6 MHz.
const OS_GAP: u32 = 252_000;

fn del_on_an_archived_or_a_foreign_row_gives_its_notice_and_changes_nothing(real: bool) {
    for (var, name) in [
        (sound("tp1", 1).archived(), "archived"),
        (foreign("tp1"), "foreign"),
    ] {
        let archived = var.2;
        let mut w = on_proofs(real, &[var]);
        let before = snapped(&mut w, archived);
        let (blits, hits) = key_watching(&mut w, F5, Key::F5);
        assert_eq!(blits, 1, "{name}: the notice is one blit");
        assert_eq!(hits, [0, 0], "{name}: no delete is entered");
        assert_eq!(w.list.run.depth(), 3, "{name}: the notice over the list");
        same(
            &format!("{name}: the notice"),
            &snapped(&mut w, archived),
            &before,
        );
        assert_eq!(
            key(&mut w, CLEAR, Key::Clear),
            1,
            "{name}: back to the list"
        );
        assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
        same(name, &snapped(&mut w, archived), &before);
    }
}

fn the_question_is_not_answered_by_a_key_held_and_every_key_but_f1_leaves_it_or_stays(real: bool) {
    let mut w = on_proofs(real, &[sound("tp1", 3), sound("tp2", 3)]);
    let before = snapped(&mut w, false);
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
    same("F5 held", &snapped(&mut w, false), &before);

    let question = w.list.run.frame();
    let no = ["f5", "enter", "clear"];
    for probe in PROBES.iter().filter(|p| p.name != "f1") {
        let (blits, hits) = probe_watching(&mut w, probe, "in the question");
        assert_eq!(hits, [0, 0], "{}: no delete is entered", probe.name);
        same(probe.name, &snapped(&mut w, false), &before);
        if no.contains(&probe.name) {
            assert_eq!(blits, 1, "{}: No draws the list", probe.name);
            assert_eq!(w.list.run.frame(), list, "{}: the list", probe.name);
            key(&mut w, F5, Key::F5);
            assert_eq!(w.list.run.frame(), question, "{}: asked again", probe.name);
        } else {
            assert_eq!(blits, 0, "{}: nothing blitted", probe.name);
            assert_eq!(
                w.list.run.frame(),
                question,
                "{}: the question stays",
                probe.name
            );
        }
    }
}

/// F1 in the question enters ts_delete and the OS's delete once each, and the variable it names goes and no other: copies of
/// its bytes under the neighbouring numbers stay.
fn yes_deletes_the_variable_asked_about_and_no_copy_of_its_bytes_beside_it(real: bool) {
    let target = sound("tp2", 3);
    let (lower, upper) = (number("tp1"), number("tp3"));
    assert_eq!((lower + 1, upper), (target.0, target.0 + 1), "neighbours");
    let rows = [
        Var(lower, target.1.clone(), false),
        target.clone(),
        Var(upper, target.1.clone(), false),
        sound("tp9", 2),
    ];
    let mut w = on_proofs(real, &rows);
    assert_eq!(
        key(&mut w, F5, Key::F5),
        1,
        "the question about the first sound row, ahead of the copies, which are not sound under another number"
    );
    let before = snapped(&mut w, false);
    let held = count(&mut w);
    let (_, hits) = key_watching(&mut w, F1, Key::F1);
    assert_eq!(hits, [1, 1], "F1 enters ts_delete and the OS's delete once");
    let name = log_name(target.0);
    let after = snapped(&mut w, false);
    only_gone("Yes", &after, &before, &name);
    assert_eq!(count(&mut w), held - 1, "the variable is gone");
    let find = |s: &Snap, n: usize| {
        let name = log_name(n);
        s.vars
            .0
            .iter()
            .find(|v| v.1.iter().rev().eq(name.as_bytes()))
            .cloned()
    };
    assert!(find(&after, target.0).is_none(), "{name} is gone");
    for n in [lower, upper] {
        let copy = find(&after, n).unwrap_or_else(|| panic!("{} is gone", log_name(n)));
        assert_eq!(
            copy.2[..target.1.len()],
            target.1[..],
            "{} holds its bytes",
            log_name(n)
        );
    }
}

/// A byte of the proof changes between the question and F1: the notice is the model's, ts_delete is entered once and the OS's
/// delete never, and nothing else changes.
fn yes_after_a_change_gives_the_not_deleted_notice_and_deletes_nothing(real: bool) {
    for at in [3usize, 14, 15] {
        let target = sound("tp1", 3);
        let name = log_name(target.0);
        let mut w = on_proofs(real, &[target.clone(), sound("tp2", 1)]);
        key(&mut w, F5, Key::F5);
        let (data, bytes) = crate::try_use::appvar(&mut w, &name).expect("the proof is there");
        assert_eq!(bytes, target.1, "the variable holds what was planted");
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        w.list.run.m().load_ram(data + 2, &changed);
        w.list.ui.plant_proof(target.0 as u16, changed, false);
        let before = snapped(&mut w, false);
        let (blits, hits) = key_watching(&mut w, F1, Key::F1);
        assert_eq!(blits, 1, "byte {at}: the notice is one blit");
        assert_eq!(
            hits,
            [1, 0],
            "byte {at}: ts_delete refuses before the OS's delete"
        );
        assert_eq!(w.list.run.depth(), 3, "byte {at}: the notice over the list");
        same(&format!("byte {at}"), &snapped(&mut w, false), &before);
    }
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

/// F5 twice on the reference OS: `wait` T-states after the first press's release the second one comes. Inside the OS's gap
/// the scan does not see it and the question stays; after it the scan sees it, it is No, and the list is back. Nothing is
/// deleted either way. Returns the gap used.
fn f5_twice(wait: u32) -> u32 {
    let mut w = on_proofs(true, &[sound("tp1", 3)]);
    let before = snapped(&mut w, false);
    let list = w.list.run.frame();
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(F5);
    w.list.ui.press(Key::F5);
    let released = w.list.run.m().clock();
    let keys = w.list.run.scr_keys();
    let inside = wait < OS_GAP;
    w.list.run.run(wait);
    let gap = w.list.run.m().clock().wrapping_sub(released);
    if inside {
        w.list.run.allow_raw_press();
        w.list.run.m().press_key(F5);
        w.list.run.run(100_000);
        w.list.run.m().release_key(F5);
    } else {
        w.tap(F5);
        w.list.ui.press(Key::F5);
    }
    quiet(&mut w);
    let seen = w.list.run.scr_keys() - keys;
    if inside {
        assert_eq!(seen, 0, "the OS took the second F5 for the first's bounce");
        assert_ne!(w.list.run.frame(), list, "the question stays");
    } else {
        assert_eq!(seen, 1, "the scan saw the second F5");
        assert_eq!(w.list.run.frame(), list, "No: the list is back");
    }
    same_frame("F5 twice", &w.list.run.frame(), &w.list.shown());
    assert_eq!(w.list.run.depth(), w.list.ui.depth(), "the depth");
    same("F5 twice", &snapped(&mut w, false), &before);
    gap
}

#[test]
fn myp_del_shell_notices() {
    del_on_an_archived_or_a_foreign_row_gives_its_notice_and_changes_nothing(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_notices() {
    del_on_an_archived_or_a_foreign_row_gives_its_notice_and_changes_nothing(true);
}

#[test]
fn myp_del_shell_question_keys() {
    the_question_is_not_answered_by_a_key_held_and_every_key_but_f1_leaves_it_or_stays(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_question_keys() {
    the_question_is_not_answered_by_a_key_held_and_every_key_but_f1_leaves_it_or_stays(true);
}

#[test]
fn myp_del_shell_yes_names_the_variable() {
    yes_deletes_the_variable_asked_about_and_no_copy_of_its_bytes_beside_it(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_yes_names_the_variable() {
    yes_deletes_the_variable_asked_about_and_no_copy_of_its_bytes_beside_it(true);
}

#[test]
fn myp_del_shell_a_change_after_the_question() {
    yes_after_a_change_gives_the_not_deleted_notice_and_deletes_nothing(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_a_change_after_the_question() {
    yes_after_a_change_gives_the_not_deleted_notice_and_deletes_nothing(true);
}

#[test]
fn myp_del_shell_counts() {
    the_count_on_libraries_after_a_delete_is_the_models(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_shell_counts() {
    the_count_on_libraries_after_a_delete_is_the_models(true);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_f5_twice_inside_the_keys_gap_asks_once() {
    let gap = f5_twice(100);
    assert!(
        gap < OS_GAP / 10,
        "the second press came {gap} T-states after the release"
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_f5_twice_after_the_keys_gap_is_no() {
    let gap = f5_twice(OS_GAP + 48_000);
    assert!(
        gap >= OS_GAP,
        "the second press came {gap} T-states after the release"
    );
}
