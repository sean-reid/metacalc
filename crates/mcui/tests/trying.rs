//! The proving screen on the logged trial: what it saves, what it replays, what it marks and which
//! assertion it applies, driven by keys against small libraries built in the support kit.

mod support;

use mcui::Key::*;
use mcui::Ui;
use support::kit::{
    TWO_STEPS, at, kept, marked, marks, notice, offered, pack, refused, select, steps_of, try_open,
};
use support::{LOGIC, check_frame, index_of, press, ui_over};

/// Writes the sum of every byte but the sum's own two into `bytes`.
fn summed(mut bytes: Vec<u8>) -> Vec<u8> {
    let sum = [&bytes[..14], &bytes[16..]]
        .concat()
        .iter()
        .fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
    bytes
}

#[test]
fn a_saved_proof_is_the_logs_bytes() {
    let bytes = support::logic_bytes();
    let numbers = ["a1i", "ax-mp", "ax-1"].map(|l| index_of(&bytes, l));
    assert_eq!(numbers, [6, 4, 2]);
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    try_open(&mut ui, "a1i");
    select(&mut ui, "ax-mp");
    ui.press_settled(F1);
    select(&mut ui, "ax-1");
    ui.press_settled(F1);
    assert_eq!(at(&ui).goal, Some(1));
    let saved = kept(&ui).remove(0);
    let mut want = b"MCTP\x01".to_vec();
    want.extend(&bytes[4..8]);
    want.extend([6, 0, 1, 2, 0, 0, 0]);
    want.extend([0x80, 4, 0, 0x82, 2, 0]);
    assert_eq!(saved.bytes, summed(want));
    assert_eq!(saved.bytes.len(), 22);
    assert_eq!(
        (saved.theorem(), saved.steps(), saved.goal()),
        (Some(6), Some(2), Some(1))
    );
}

#[test]
fn restoring_a_saved_proof_gives_the_same_screen_goal_and_undo() {
    let bytes = support::logic_bytes();
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    try_open(&mut ui, "a1i");
    select(&mut ui, "ax-mp");
    ui.press_settled(F1);
    select(&mut ui, "ax-1");
    ui.press_settled(F1);
    let saved = kept(&ui).remove(0);
    let mut fresh = ui_over(bytes, &[], &[]);
    assert_eq!(fresh.restore_proof(saved.clone()), Ok(()));
    try_open(&mut fresh, "a1i");
    assert_eq!(kept(&fresh), [saved]);
    assert_eq!((at(&fresh).goal, at(&fresh).steps), (Some(1), 2));
    assert!(fresh.frame() == ui.frame());
    for steps in [1, 0] {
        press(&mut ui, &[F4]);
        press(&mut fresh, &[F4]);
        assert_eq!(at(&fresh).steps, steps);
        assert_eq!(at(&ui).goal, at(&fresh).goal);
        assert!(fresh.frame() == ui.frame(), "after undoing to {steps}");
    }
    assert_eq!(at(&fresh).goal, Some(0));
    press(&mut ui, &[F4]);
    press(&mut fresh, &[F4]);
    assert_eq!(notice(&ui), "Undo");
    assert!(fresh.frame() == ui.frame());
}

#[test]
fn one_undo_takes_back_a_whole_auto() {
    let mut ui = ui_over(pack(&format!("{LOGIC}{TWO_STEPS}")), &[], &[]);
    try_open(&mut ui, "tt");
    let start = ui.frame();
    press(&mut ui, &[F3]);
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.finished), (2, 0, true));
    assert_eq!(kept(&ui).len(), 1);
    press(&mut ui, &[F4]);
    let now = at(&ui);
    assert_eq!(
        (now.steps, now.open, now.finished, now.goal),
        (0, 1, false, Some(0))
    );
    assert!(ui.frame() == start);
    assert_eq!(kept(&ui), []);
}

#[test]
fn a_restored_two_step_group_goes_with_one_undo() {
    let bytes = pack(&format!("{LOGIC}{TWO_STEPS}"));
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    try_open(&mut ui, "tt");
    let start = ui.frame();
    press(&mut ui, &[F3]);
    let saved = kept(&ui).remove(0);
    let marks: Vec<u8> = steps_of(&saved).iter().map(|s| s.0 & 0x80).collect();
    assert_eq!(marks, [0x80, 0], "one group of two steps");

    let mut fresh = ui_over(bytes, &[], &[]);
    assert_eq!(fresh.restore_proof(saved.clone()), Ok(()));
    try_open(&mut fresh, "tt");
    let now = at(&fresh);
    assert_eq!((now.steps, now.open, now.finished), (2, 0, true));
    assert!(fresh.frame() == ui.frame());
    press(&mut fresh, &[F4]);
    let now = at(&fresh);
    assert_eq!(
        (now.steps, now.open, now.finished, now.goal),
        (0, 1, false, Some(0))
    );
    assert!(fresh.frame() == start);
    let left = kept(&fresh);
    assert_eq!(left.len(), 1, "a restored proof is kept for the table");
    assert_eq!(left[0].steps(), Some(0));
}

#[test]
fn undo_after_a_step_a_hypothesis_closed_reopens_the_parent() {
    let mut ui = ui_over(marks(), &[], &[]);
    try_open(&mut ui, "tt3");
    let start = ui.frame();
    let before = at(&ui);
    assert_eq!((before.open, before.steps), (1, 0));
    select(&mut ui, "axfour");
    assert_eq!(
        at(&ui).new_goals,
        Some(1),
        "one of its two hypotheses is the theorem's"
    );
    ui.press_settled(F1);
    let now = at(&ui);
    assert_eq!((now.open, now.steps, now.goal), (1, 1, Some(2)));
    check_frame(&ui.frame(), "proving-closed-by-hypothesis");
    select(&mut ui, "axtwo");
    ui.press_settled(F1);
    let now = at(&ui);
    assert_eq!((now.open, now.steps, now.finished), (0, 2, true));

    let mut only = ui_over(marks(), &[], &[]);
    try_open(&mut only, "tt3");
    select(&mut only, "axfour");
    only.press_settled(F1);
    press(&mut ui, &[F4]);
    let (now, want) = (at(&ui), at(&only));
    assert_eq!((now.open, now.steps, now.goal), (1, 1, Some(2)));
    assert_eq!(
        (now.open, now.steps, now.goal, now.finished, now.view),
        (want.open, want.steps, want.goal, want.finished, want.view)
    );
    assert!(
        ui.frame() == only.frame(),
        "the replayed step closed its goal"
    );
    assert_eq!(kept(&ui), kept(&only));
    press(&mut ui, &[F4]);
    let now = at(&ui);
    assert_eq!((now.open, now.steps, now.goal), (1, 0, Some(0)));
    assert!(ui.frame() == start);
}

#[test]
fn a_candidate_whose_hypothesis_is_the_theorems_leaves_one_goal_fewer() {
    let mut ui = ui_over(marks(), &[], &[]);
    try_open(&mut ui, "tt3");
    let mut found = Vec::new();
    let labels = offered(&mut ui);
    for label in labels {
        press(&mut ui, &[Up; 40]);
        select(&mut ui, &label);
        found.push((label, at(&ui).new_goals));
    }
    let list: Vec<(&str, Option<usize>)> = found.iter().map(|(l, n)| (l.as_str(), *n)).collect();
    let expect = [
        ("a1f", Some(0)),
        ("a1u", Some(0)),
        ("a1k", Some(0)),
        ("axtwo", Some(0)),
        ("axfour", Some(1)),
        ("ax-mp", Some(2)),
    ];
    assert_eq!(list, expect);
}

#[test]
fn undo_after_the_finish_takes_the_bound_variables_away() {
    let mut ui = ui_over(support::proving_bytes(), &[], &[]);
    try_open(&mut ui, "id");
    for label in ["mpd", "ax-1"] {
        select(&mut ui, label);
        ui.press_settled(F1);
    }
    assert_eq!(at(&ui).open, 1);
    let (screen, bytes) = (ui.frame(), kept(&ui));
    select(&mut ui, "ax-1");
    ui.press_settled(F1);
    assert!(at(&ui).finished);
    assert_ne!(kept(&ui), bytes);
    assert_eq!(at(&ui).steps, 3);
    press(&mut ui, &[F4]);
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.finished), (2, 1, false));
    assert!(ui.frame() == screen, "the unknown is an unknown again");
    assert_eq!(kept(&ui), bytes);
}

/// What the candidates of the goal on screen are, top to bottom: label, mark and goals left.
fn listed(ui: &mut Ui) -> Vec<(String, Option<char>, Option<usize>)> {
    let labels = offered(ui);
    press(ui, &[Up; 40]);
    let mut out = Vec::new();
    for label in labels {
        select(ui, &label);
        let now = at(ui);
        out.push((label, now.mark, now.new_goals));
        press(ui, &[Up; 40]);
    }
    out
}

#[test]
fn an_unchecked_and_a_failed_candidate_are_listed_in_order_with_their_marks() {
    let mut ui = marked();
    try_open(&mut ui, "tg2");
    check_frame(&ui.frame(), "proving-candidates-marked");
    let row = |l: &str, m, n| (l.to_string(), m, Some(n));
    assert_eq!(
        listed(&mut ui),
        [
            row("a1f", Some(mcglyph::CROSS), 1),
            row("a1u", Some('?'), 1),
            row("a1k", None, 1),
            row("ax-mp", None, 2),
        ]
    );
    let mut checked = ui_over(marks(), &[], &[]);
    try_open(&mut checked, "tg2");
    let labels: Vec<String> = listed(&mut checked).into_iter().map(|c| c.0).collect();
    assert_eq!(labels, ["a1f", "a1u", "a1k", "ax-mp"]);
    assert!(listed(&mut checked).iter().all(|c| c.1.is_none()));
}

#[test]
fn aply_refuses_an_unchecked_and_a_failed_candidate_and_applies_a_checked_one() {
    let mut ui = marked();
    try_open(&mut ui, "tg2");
    select(&mut ui, "a1k");
    ui.press_settled(F1);
    assert_eq!((at(&ui).steps, at(&ui).open), (1, 1));
    check_frame(&ui.frame(), "proving-after-checked-candidate");
    select(&mut ui, "a1u");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "It has not been checked",
        Some("proving-notice-unchecked"),
    );
    press(&mut ui, &[Up; 4]);
    select(&mut ui, "a1f");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "It failed its check",
        Some("proving-notice-failed"),
    );
    assert_eq!(at(&ui).steps, 1);
    press(&mut ui, &[Down; 2]);
    assert_eq!(at(&ui).candidate.as_deref(), Some("a1k"));
    ui.press_settled(F1);
    assert_eq!(
        (at(&ui).steps, at(&ui).open, at(&ui).finished),
        (2, 0, true)
    );
}

#[test]
fn an_axiom_is_never_barred_whatever_its_status() {
    let mut ui = ui_over(marks(), &["ax-mp"], &[]);
    try_open(&mut ui, "tg2");
    let found = listed(&mut ui);
    let axiom = found
        .iter()
        .find(|c| c.0 == "ax-mp")
        .expect("ax-mp is listed");
    assert_eq!(axiom.1, None);
    select(&mut ui, "ax-mp");
    ui.press_settled(F1);
    assert_eq!((at(&ui).steps, at(&ui).open), (1, 2));
}

#[test]
fn auto_does_not_use_an_unchecked_or_a_failed_assertion_and_finds_the_route_around() {
    let mut open_ui = ui_over(marks(), &[], &[]);
    try_open(&mut open_ui, "tg2");
    press(&mut open_ui, &[F3]);
    let first: Vec<u16> = steps_of(&kept(&open_ui)[0]).iter().map(|s| s.1).collect();
    let bytes = marks();
    let number = |l: &str| index_of(&bytes, l) as u16;
    assert_eq!(
        first,
        [number("a1f"), number("a1f")],
        "with all checked the first in order is used"
    );

    let mut ui = marked();
    try_open(&mut ui, "tg2");
    press(&mut ui, &[F3]);
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.finished), (2, 0, true));
    let used: Vec<u16> = steps_of(&kept(&ui)[0]).iter().map(|s| s.1).collect();
    assert_eq!(used, [number("a1k"), number("a1k")]);
    check_frame(&ui.frame(), "proving-auto-found");
}

#[test]
fn a_saved_proof_that_uses_an_unchecked_or_failed_theorem_still_opens() {
    let mut all = ui_over(marks(), &[], &[]);
    try_open(&mut all, "tg2");
    select(&mut all, "a1u");
    all.press_settled(F1);
    select(&mut all, "a1f");
    all.press_settled(F1);
    let saved = kept(&all).remove(0);
    let bytes = marks();
    let used: Vec<u16> = steps_of(&saved).iter().map(|s| s.1).collect();
    assert_eq!(
        used,
        [
            index_of(&bytes, "a1u") as u16,
            index_of(&bytes, "a1f") as u16
        ]
    );
    let mut ui = marked();
    assert_eq!(ui.restore_proof(saved.clone()), Ok(()));
    try_open(&mut ui, "tg2");
    assert_eq!((at(&ui).steps, at(&ui).finished), (2, true));
    assert_eq!(kept(&ui), [saved]);
}
