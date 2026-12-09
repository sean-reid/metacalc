//! 2nd+QUIT and 2nd+OFF in the question Del asks on the My proofs screen, on the reference OS through the real shell, and the app
//! started again from the APPS menu: nothing is deleted, the variables, the archive and the symbol table are as they were, the
//! app starts on Libraries with the count right, My proofs shows the list and not the question, and F1 opens the proof.

use crate::checking_real::launched_bare;
use crate::frame_rig::set_forced_draw;
use crate::myp_del_watch::{key, on_proofs};
use crate::myp_shots_rig::sound;
use crate::myp_snap::snap;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_quit::{Leave, leave_keys};
use crate::tree_relaunch::{
    Case, assert_unhooked, first_start, over, same_screen, start_from_apps, tap,
};
use crate::try_screen::same_vars;
use crate::try_use::{appvar, log_name};
use mcui::{Key, SavedProof};

/// The proof Try kept, listed as the model lists it, then the question on it, from the app's first start.
fn to_the_question(w: &mut Walker, what: &str) -> (usize, Vec<u8>) {
    let (n, kept) = first_start(w, Case::Try, what);
    for _ in 0..3 {
        tap(w, CLEAR, Key::Clear, what);
    }
    tap(w, DOWN, Key::Down, what);
    tap(w, F1, Key::F1, what);
    assert_eq!(
        w.list.run.top_kind(),
        crate::myp_open::KIND_MYPROOFS,
        "{what}: the list"
    );
    let before = w.list.run.frame();
    tap(w, F5, Key::F5, what);
    assert_ne!(w.list.run.frame(), before, "{what}: the question is up");
    (n, kept.expect("Try kept a proof"))
}

fn leaving_the_question_deletes_nothing_and_the_app_starts_again(how: Leave) {
    let _plain = set_forced_draw(false);
    let what = format!("{how:?} in the question");
    let built = crate::try_use::built();
    let mut w = over(launched_bare(built), built);
    same_screen(&mut w, &format!("{what}, the first start"));
    let (n, kept) = to_the_question(&mut w, &what);
    let before = snap(&mut w);
    assert!(
        before
            .vars
            .0
            .iter()
            .any(|v| v.1.iter().rev().eq(log_name(n).as_bytes())),
        "{what}: the proof is held before the key"
    );
    leave_keys(&mut w, true, how, false, &what);
    let after = snap(&mut w);
    same_vars(
        &format!("{what}: the variables"),
        &(after.vars.0.clone(), 0),
        &(before.vars.0.clone(), 0),
    );
    assert_eq!(after.flash, before.flash, "{what}: the archive");
    assert!(!before.entries.is_empty(), "{what}: the table has entries");
    assert_eq!(
        after.entries, before.entries,
        "{what}: the symbol table's entries"
    );
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the proof stays");
    assert_eq!(log, kept, "{what}: the proof is as Try kept it");
    assert!(appvar(&mut w, "MCWORK").is_none(), "{what}: no workspace");

    let mut run = w.list.run;
    assert_unhooked(&mut run, built, &format!("{what}, before the second start"));
    start_from_apps(&mut run, &what);
    let mut w = over(run, built);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: kept.clone(),
        })
        .expect("the model takes the saved proof");
    same_screen(&mut w, &format!("{what}, Libraries with the count"));
    tap(&mut w, DOWN, Key::Down, &what);
    tap(&mut w, F1, Key::F1, &what);
    assert_eq!(
        w.list.run.top_kind(),
        crate::myp_open::KIND_MYPROOFS,
        "{what}: My proofs lists, it does not ask"
    );
    let listed = snap(&mut w);
    same_vars(
        &format!("{what}: listing"),
        &(listed.vars.0.clone(), 0),
        &(before.vars.0.clone(), 0),
    );
    tap(&mut w, F1, Key::F1, &format!("{what}, Open"));
    assert_eq!(
        w.list.run.top_kind(),
        crate::try_screen::KIND_TRY,
        "{what}: F1 opens the proof"
    );
    tap(&mut w, CLEAR, Key::Clear, &format!("{what}, Try closed"));
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the proof stays");
    assert_eq!(
        log, kept,
        "{what}: opened and closed, the proof is as it was"
    );
    assert!(appvar(&mut w, "MCWORK").is_none(), "{what}: no workspace");
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_quit_in_the_question() {
    leaving_the_question_deletes_nothing_and_the_app_starts_again(Leave::Quit);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_off_in_the_question() {
    leaving_the_question_deletes_nothing_and_the_app_starts_again(Leave::Off);
}

/// On the stub OS 2nd+QUIT in the question leaves with every variable, the archive and the symbol table as they were.
#[test]
fn myp_quit_in_the_question_on_the_stub() {
    let _plain = set_forced_draw(false);
    let rows = [sound("tp1", 2), sound("tp2", 2).archived(), sound("tp3", 2)];
    let mut w = on_proofs(false, &rows);
    key(&mut w, DOWN, Key::Down);
    key(&mut w, F5, Key::F5);
    let before = snap(&mut w);
    assert!(
        before.vars.0.len() >= 3 && !before.flash.is_empty(),
        "the proofs and the archive are held"
    );
    leave_keys(
        &mut w,
        false,
        Leave::Quit,
        false,
        "stub, QUIT in the question",
    );
    let after = snap(&mut w);
    same_vars(
        "stub QUIT: the variables",
        &(after.vars.0.clone(), 0),
        &(before.vars.0.clone(), 0),
    );
    assert_eq!(after.flash, before.flash, "stub QUIT: the archive");
    assert_eq!(after.table, before.table, "stub QUIT: the symbol table");
    assert_eq!(after.entries, before.entries, "stub QUIT: the entries");
}
