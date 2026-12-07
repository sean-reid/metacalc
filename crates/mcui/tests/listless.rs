//! The proving screen with the candidate search, Apply and Auto switched off, which is how the
//! calculator's screen behaves until those exist.

mod support;

use mcglyph::Bitmap;
use mcui::Key::{self, *};
use mcui::{SavedProof, Ui, View};
use support::kit::{aply, at, kept, marks, refused, try_open};
use support::{
    bare_bytes, check_frame, ends_in_ellipsis, key_label_is, press, proving_bytes, ui_over,
};

fn listless(bytes: Vec<u8>) -> Ui {
    let mut ui = ui_over(bytes, &[], &[]);
    ui.set_listless(true);
    ui
}

/// The saved form of `label` after Aply of each assertion in `applied`, made with the switch off.
fn saved_after(bytes: &[u8], label: &str, applied: &[&str]) -> SavedProof {
    let mut ui = ui_over(bytes.to_vec(), &[], &[]);
    try_open(&mut ui, label);
    for assertion in applied {
        aply(&mut ui, assertion);
    }
    let mut proofs = kept(&ui);
    assert_eq!(proofs.len(), 1);
    proofs.remove(0)
}

/// A switched-on screen on `label`, opened from `saved`.
fn restored(bytes: &[u8], label: &str, saved: SavedProof) -> Ui {
    let mut ui = listless(bytes.to_vec());
    assert_eq!(ui.restore_proof(saved), Ok(()));
    try_open(&mut ui, label);
    ui
}

fn opened(bytes: Vec<u8>, label: &str) -> Ui {
    let mut ui = listless(bytes);
    try_open(&mut ui, label);
    ui
}

/// Presses `key` and expects the screen, its state and the kept proofs unchanged.
fn nothing(ui: &mut Ui, key: Key) {
    let (frame, view, depth, proofs) = (ui.frame(), at(ui).view, ui.depth(), kept(ui));
    let before = at(ui);
    ui.press_settled(key);
    assert_eq!(ui.depth(), depth, "{key:?}");
    assert!(ui.frame() == frame, "{key:?} changed the frame");
    let now = at(ui);
    assert_eq!(
        (now.view, now.goal, now.open, now.steps),
        (view, before.goal, before.open, before.steps)
    );
    assert_eq!(kept(ui), proofs);
}

fn rows_blank(frame: &Bitmap, from: usize, to: usize) -> bool {
    (from..to).all(|y| (0..96).all(|x| !frame.get(x, y)))
}

#[test]
fn the_candidates_view_shows_the_goal_the_count_and_a_blank_list() {
    let mut on = opened(proving_bytes(), "a1i");
    let mut off = ui_over(proving_bytes(), &[], &[]);
    try_open(&mut off, "a1i");
    check_frame(&off.frame(), "proving-root");
    check_frame(&on.frame(), "proving-listless-root");
    let (a, b) = (on.frame(), off.frame());
    assert!(!rows_blank(&b, 24, 56), "the switched-off list has rows");
    assert!(rows_blank(&a, 24, 56));
    for y in (0..24).chain(56..64) {
        assert!((0..96).all(|x| a.get(x, y) == b.get(x, y)), "row {y}");
    }
    let now = at(&on);
    assert_eq!((now.open, now.steps, now.view), (1, 0, View::Candidates));
    assert_eq!(now.candidate, None);
    for key in [Up, Down, Left, Right] {
        nothing(&mut on, key);
    }
    for key in [Letter('a'), On] {
        nothing(&mut on, key);
    }
}

#[test]
fn a_switched_off_screen_moves_with_the_arrows() {
    let mut off = ui_over(marks(), &[], &[]);
    try_open(&mut off, "tg2");
    let frame = off.frame();
    off.press_settled(Down);
    assert!(off.frame() != frame);
}

#[test]
fn apply_and_auto_say_they_are_not_available() {
    let mut ui = opened(proving_bytes(), "a1i");
    let look = |key: Key, title: &str, name: &str| (key, title.to_string(), name.to_string());
    let cases = [
        look(Enter, "Apply", "proving-listless-apply"),
        look(F1, "Apply", "proving-listless-apply"),
        look(F3, "Auto", "proving-listless-auto"),
    ];
    for (key, title, name) in &cases {
        refused(&mut ui, &[*key], title, "Not available yet", Some(name));
        assert_eq!(at(&ui).view, View::Candidates);
    }
    let start = ui.frame();
    refused(&mut ui, &[F4], "Undo", "Nothing to undo", None);
    assert!(ui.frame() == start);
    ui.press_settled(F2);
    assert_eq!(at(&ui).view, View::Hyps);
    ui.press_settled(F2);
    assert_eq!(at(&ui).view, View::Candidates);
    assert!(ui.frame() == start);
    let depth = ui.depth();
    ui.press_settled(Clear);
    assert_eq!(ui.depth(), depth - 1);
}

#[test]
fn the_hyps_view_moves_uses_and_gives_the_same_notices() {
    let mut ui = opened(marks(), "tt3");
    let candidates = ui.frame();
    ui.press_settled(F2);
    let first = ui.frame();
    assert_eq!(at(&ui).view, View::Hyps);
    assert!(first != candidates);
    assert!(key_label_is(&first, 0, "Use"));
    check_frame(&first, "proving-listless-hyps");
    ui.press_settled(Down);
    assert!(ui.frame() != first, "the cursor moved");
    ui.press_settled(Up);
    assert!(ui.frame() == first);
    ui.press_settled(Down);
    ui.press_settled(Left);
    assert!(ui.frame() == first, "a page back from row two is row one");
    ui.press_settled(Right);
    assert!(ui.frame() != first, "a page on is the last row");
    ui.press_settled(Up);
    refused(&mut ui, &[Enter], "Use", "No match", None);
    refused(&mut ui, &[F1], "Use", "No match", None);
    assert_eq!(at(&ui).view, View::Hyps);
    refused(&mut ui, &[F3], "Auto", "Not available yet", None);
    assert_eq!(at(&ui).view, View::Hyps);
    ui.press_settled(F5);
    assert_eq!(at(&ui).view, View::Tree);
    ui.press_settled(F5);
    assert_eq!(at(&ui).view, View::Candidates);
    ui.press_settled(F2);
    assert_eq!(at(&ui).view, View::Hyps);
    ui.press_settled(Clear);
    assert_eq!(at(&ui).view, View::Candidates);
    assert!(ui.frame() == candidates);
}

#[test]
fn use_closes_the_goal_and_undo_gives_the_screen_back() {
    let mut ui = opened(bare_bytes(), "th");
    let start = ui.frame();
    press(&mut ui, &[F2]);
    ui.press_settled(Enter);
    let now = at(&ui);
    assert_eq!(
        (now.open, now.steps, now.goal, now.finished),
        (0, 1, None, true)
    );
    check_frame(&ui.frame(), "proving-listless-finished");
    let saved = kept(&ui);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].steps(), Some(1));
    let from_bytes = restored(&bare_bytes(), "th", saved[0].clone());
    assert!(from_bytes.frame() == ui.frame());
    assert!(at(&from_bytes).finished);
    press(&mut ui, &[F4]);
    let now = at(&ui);
    assert_eq!(
        (now.open, now.steps, now.goal, now.finished),
        (1, 0, Some(0), false)
    );
    assert!(ui.frame() == start);
    assert_eq!(kept(&ui), []);
}

/// Every key but Undo, Tree and Clear leaves a screen with no goal as it is; Tree opens the outline.
fn idle(ui: &mut Ui) {
    for key in [Up, Down, Left, Right, Enter, F1, F2, F3, Letter('a')] {
        nothing(ui, key);
    }
    let frame = ui.frame();
    ui.press_settled(F5);
    assert_eq!(at(ui).view, View::Tree);
    ui.press_settled(Clear);
    assert!(ui.frame() == frame);
    let depth = ui.depth();
    let steps = at(ui).steps;
    press(ui, &[F4]);
    assert_eq!(at(ui).steps, steps - 1, "Undo takes a step back");
    let back = ui.frame();
    assert!(back != frame);
    assert_eq!(ui.depth(), depth);
}

fn clear_pops(ui: &mut Ui) {
    let depth = ui.depth();
    ui.press_settled(Clear);
    assert_eq!(ui.depth(), depth - 1);
}

#[test]
fn a_proof_that_ends_with_no_unknown_left_is_finished_fresh_and_from_bytes() {
    let mut ui = opened(bare_bytes(), "th");
    press(&mut ui, &[F2, Enter]);
    assert!(at(&ui).finished);
    let frame = ui.frame();
    let mut other = restored(&bare_bytes(), "th", kept(&ui).remove(0));
    assert!(other.frame() == frame);
    idle(&mut ui);
    idle(&mut other);

    let bytes = marks();
    let saved = saved_after(&bytes, "tt3", &["axfour", "axtwo"]);
    let mut ui = restored(&bytes, "tt3", saved);
    let now = at(&ui);
    assert_eq!(
        (now.open, now.steps, now.goal, now.finished),
        (0, 2, None, true)
    );
    check_frame(&ui.frame(), "proving-listless-finished-steps");
    idle(&mut ui);
    let mut off = ui_over(marks(), &[], &[]);
    off.restore_proof(saved_after(&bytes, "tt3", &["axfour", "axtwo"]))
        .unwrap();
    try_open(&mut off, "tt3");
    assert!(at(&off).finished);
}

#[test]
fn a_proof_that_ends_with_an_unknown_unbound_is_not_valid_yet() {
    let bytes = proving_bytes();
    let steps = ["mpd", "ax-1", "ax-1"];
    let saved = saved_after(&bytes, "id", &steps);
    let mut ui = restored(&bytes, "id", saved.clone());
    let now = at(&ui);
    assert_eq!(
        (now.open, now.steps, now.goal, now.finished),
        (0, 3, None, false)
    );
    check_frame(&ui.frame(), "proving-listless-not-valid");
    let mut off = ui_over(bytes.clone(), &[], &[]);
    assert_eq!(off.restore_proof(saved), Ok(()));
    try_open(&mut off, "id");
    let now = at(&off);
    assert_eq!(
        (now.open, now.steps, now.finished),
        (0, 3, true),
        "the finish binds it"
    );
    assert!(off.frame() != ui.frame());
    idle(&mut ui);
    clear_pops(&mut ui);
}

#[test]
fn a_goal_with_an_unknown_is_drawn_with_its_unknown_and_use_and_undo_still_work() {
    let bytes = proving_bytes();
    let saved = saved_after(&bytes, "id", &["mpd"]);
    let mut ui = restored(&bytes, "id", saved.clone());
    let now = at(&ui);
    assert_eq!((now.open, now.steps, now.finished), (2, 1, false));
    let goal = now.goal;
    assert!(goal.is_some());
    check_frame(&ui.frame(), "proving-listless-unknown-goal");
    assert!(!ends_in_ellipsis(&ui.frame(), 1));
    let mut off = ui_over(bytes, &[], &[]);
    off.restore_proof(saved).unwrap();
    try_open(&mut off, "id");
    assert!(
        !ends_in_ellipsis(&off.frame(), 1),
        "the switched-off goal shows its tokens"
    );
    let (on_goal, off_goal) = (ui.frame(), off.frame());
    assert!(
        (8..16).all(|y| (0..96).all(|x| on_goal.get(x, y) == off_goal.get(x, y))),
        "the goal row is the same with the switch off or on"
    );

    ui.press_settled(F2);
    assert_eq!(at(&ui).view, View::Hyps);
    ui.press_settled(Clear);
    press(&mut ui, &[F4]);
    let now = at(&ui);
    assert_eq!((now.open, now.steps, now.goal), (1, 0, Some(0)));
    assert!(!ends_in_ellipsis(&ui.frame(), 1));
}

#[test]
fn the_switch_off_again_gives_the_ordinary_root_frame() {
    let mut ui = ui_over(proving_bytes(), &[], &[]);
    ui.set_listless(true);
    ui.set_listless(false);
    try_open(&mut ui, "a1i");
    check_frame(&ui.frame(), "proving-root");
    assert!(at(&ui).candidate.is_some());
}
