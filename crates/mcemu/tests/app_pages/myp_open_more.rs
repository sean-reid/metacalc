//! Open on the My proofs screen and Try from the theorem screen: the statement past the caps, TV_LARGE's place, a proof
//! left at its open size, and an archived proof. Stub OS.

use crate::myp_del_shell::snapped;
use crate::myp_open::*;
use crate::myp_snap::same;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::{header, plant};
use crate::try_pending::next_try_blit;
use crate::try_screen::{opened, same_vars, variables};
use crate::try_use::{log_name, number, saved};
use crate::ui_support::same_frame;
use mcui::Key;

fn tv_large(w: &mut Walker) -> u16 {
    w.list.run.shell.app.label("TV_LARGE")
}

fn tv_larges_place_holds_one_or_zero_before_the_key_and_a_theorem_within_the_caps_still_opens(
    real: bool,
) {
    for before in [1u8, 0] {
        let mut w = on_proofs(real, &[one_step()]);
        let at = tv_large(&mut w);
        w.list.run.shell.app.poke(at, &[before]);
        open_settled(&mut w, ENTER, Key::Enter, &format!("TV_LARGE {before}"));
        back(&mut w, "back");
    }
}

fn a_statement_past_the_caps_gets_trys_too_large_notice(real: bool) {
    let built = crate::dist_large::built();
    let lib = lib_of(built);
    let n = (0..lib.len())
        .find(|&i| lib.label(i) == crate::dist_large::LARGE_THREE)
        .unwrap();
    let mut h = lib.crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    for before in [0u8, 1] {
        let mut w = on_proofs_in(built, real, &[Var(n, saved(&h, n, 0xFF, &[]), false)]);
        let at = tv_large(&mut w);
        w.list.run.shell.app.poke(at, &[before]);
        let vars = variables(&mut w);
        open_refused(&mut w, ENTER, Key::Enter, &format!("too large, {before}"));
        back(&mut w, "too large");
        same_vars("too large", &variables(&mut w), &vars);
    }
}

fn padded(var: Var, len: usize) -> Var {
    let mut bytes = var.1;
    bytes.resize(len, 0xA7);
    Var(var.0, bytes, false)
}

fn a_proof_left_at_its_open_size_opens_by_its_counted_steps_and_others_stay_damaged(real: bool) {
    let one = || one_step();
    let cases: Vec<(&str, Var, bool)> = vec![
        ("one step at 304", padded(one(), 304), true),
        ("one step at 100", padded(one(), 100), true),
        ("old bytes after an Undo", padded(one(), 22), true),
        ("no step at 304", padded(proof("two", 0xFF, &[]), 304), true),
        ("one step at 305", padded(one(), 305), false),
        (
            "one step short",
            Var(number("two"), one().1[..18].to_vec(), false),
            false,
        ),
    ];
    for (name, var, opens) in cases {
        let mut w = on_proofs(real, std::slice::from_ref(&var));
        let before = variables(&mut w);
        if opens {
            open_settled(&mut w, ENTER, Key::Enter, name);
        } else {
            assert!(w.key(ENTER, Key::Enter), "{name}: the notice");
        }
        back(&mut w, name);
        let after = variables(&mut w);
        let gone = usize::from(name.starts_with("no step"));
        assert_eq!(
            after.0.len() + gone,
            before.0.len(),
            "{name}: the variables"
        );
        if gone == 1 {
            assert!(
                after.0.iter().all(|v| v.2.len() != 304),
                "{name}: the log is deleted"
            );
        } else if opens {
            assert!(
                after.0.iter().any(|v| v.2.len() == 19),
                "{name}: the log is cut to its counted steps"
            );
        } else {
            same_vars(name, &after, &before);
        }
    }
}

fn a_proof_at_its_open_size_opens_from_the_theorem_screen_too(real: bool) {
    let n = number("two");
    let var = padded(one_step(), 304);
    let mut w = opened(crate::try_use::built(), real, n);
    plant(&mut w, &log_name(n), &var.1);
    w.list.ui.plant_proof(n as u16, var.1.clone(), false);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    crate::try_pending::settled(&mut w, &want, "Try from the theorem screen");
}

fn try_on_an_archived_proof_says_unarchive_it_first_and_leaves_the_archive_alone(real: bool) {
    let n = number("two");
    let var = one_step();
    let mut w = opened(crate::try_use::built(), real, n);
    plant(&mut w, &log_name(n), &var.1);
    w.list.run.shell.at_rest();
    archive_var(&mut w, &log_name(n), real);
    w.list.ui.plant_proof(n as u16, var.1.clone(), true);
    let before = snapped(&mut w, true);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let mut last = Vec::new();
    for _ in 0..200 {
        last = next_try_blit(&mut w.list);
        if last == want {
            break;
        }
    }
    same_frame("Unarchive it first", &last, &want);
    w.list.run.run(300_000);
    let mut now = snapped(&mut w, true);
    assert_ne!(now.session, before.session, "Try writes a session byte");
    now.session = before.session.clone();
    same("Unarchive it first", &now, &before);
    assert_eq!(w.list.run.top_kind(), 2, "the notice");
}

fn try_on_an_axiom_whose_number_has_an_archived_variable_says_it_is_an_axiom(real: bool) {
    let n = number("ax-mp");
    let mut w = opened(crate::try_use::built(), real, n);
    let bytes = saved(&header(), n, 0xFF, &[]);
    plant(&mut w, &log_name(n), &bytes);
    w.list.run.shell.at_rest();
    archive_var(&mut w, &log_name(n), real);
    w.list.ui.plant_proof(n as u16, bytes, true);
    let before = snapped(&mut w, true);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let mut last = Vec::new();
    for _ in 0..200 {
        last = next_try_blit(&mut w.list);
        if last == want {
            break;
        }
    }
    same_frame("an axiom", &last, &want);
    same("an axiom", &snapped(&mut w, true), &before);
}

fn try_on_a_foreign_variable_under_the_theorems_number_says_the_proof_is_damaged(real: bool) {
    let n = number("two");
    for len in [5usize, 16, 20, 304, 400] {
        let what = format!("foreign of {len} bytes");
        let bytes = vec![9u8; len];
        let mut w = opened(crate::try_use::built(), real, n);
        plant(&mut w, &log_name(n), &bytes);
        w.list.ui.plant_proof(n as u16, bytes, false);
        let before = variables(&mut w);
        w.list.ui.press(Key::F4);
        w.list.log.push(Key::F4);
        let want = w.list.shown();
        w.tap(F4);
        let mut last = Vec::new();
        for _ in 0..200 {
            last = next_try_blit(&mut w.list);
            if last == want {
                break;
            }
        }
        same_frame(&what, &last, &want);
        w.list.run.run(300_000);
        assert_eq!(w.list.run.top_kind(), 2, "{what}: the notice");
        same_vars(&what, &variables(&mut w), &before);
    }
}

#[test]
fn myp_open_tv_large() {
    tv_larges_place_holds_one_or_zero_before_the_key_and_a_theorem_within_the_caps_still_opens(
        false,
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_tv_large() {
    tv_larges_place_holds_one_or_zero_before_the_key_and_a_theorem_within_the_caps_still_opens(
        true,
    );
}

#[test]
fn myp_open_too_large() {
    a_statement_past_the_caps_gets_trys_too_large_notice(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_too_large() {
    a_statement_past_the_caps_gets_trys_too_large_notice(true);
}

#[test]
fn myp_open_left_at_open_size() {
    a_proof_left_at_its_open_size_opens_by_its_counted_steps_and_others_stay_damaged(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_left_at_open_size() {
    a_proof_left_at_its_open_size_opens_by_its_counted_steps_and_others_stay_damaged(true);
}

#[test]
fn myp_open_theorem_at_open_size() {
    a_proof_at_its_open_size_opens_from_the_theorem_screen_too(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_theorem_at_open_size() {
    a_proof_at_its_open_size_opens_from_the_theorem_screen_too(true);
}

#[test]
fn myp_open_theorem_archived() {
    try_on_an_archived_proof_says_unarchive_it_first_and_leaves_the_archive_alone(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_theorem_archived() {
    try_on_an_archived_proof_says_unarchive_it_first_and_leaves_the_archive_alone(true);
}

#[test]
fn myp_open_theorem_axiom_archived() {
    try_on_an_axiom_whose_number_has_an_archived_variable_says_it_is_an_axiom(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_theorem_axiom_archived() {
    try_on_an_axiom_whose_number_has_an_archived_variable_says_it_is_an_axiom(true);
}

#[test]
fn myp_open_theorem_foreign() {
    try_on_a_foreign_variable_under_the_theorems_number_says_the_proof_is_damaged(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_theorem_foreign() {
    try_on_a_foreign_variable_under_the_theorems_number_says_the_proof_is_damaged(true);
}
