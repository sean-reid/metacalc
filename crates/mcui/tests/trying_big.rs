//! A goal past 192 bytes of term on the proving screen, the most the calculator holds for a search: the goal is the
//! ellipsis row, the list area is blank, Aply says there is no candidate, and the Hyps view, Use and Undo work.

mod support;

use mcui::Key::*;
use mcui::{SavedProof, Ui, View};
use support::kit::{at, refused, summed, try_open};
use support::{LOGIC, check_frame, db, index_of, pack_all, ui_over};

const BIG: &str = "
$c sq $.
$v th ta et $.
wth $f wff th $.
wta $f wff ta $.
wet $f wff et $.
wsq $a wff sq ph ps $.
${ r6.1 $e |- sq ph ps $. r6 $a |- ps $. $}
${ r9.1 $e |- sq ph sq ps sq ch sq th sq ta et $. r9 $a |- et $. $}
${ hy.1 $e |- ( ph -> ch ) $. hy $p |- ch $= wch $. $}
";

/// The saved proof of `hy` that applies `r9` 12 times and `r6` as many times as `r6s`, each to the newest goal.
fn saved(bytes: &[u8], r6s: usize) -> SavedProof {
    let rules = [("r9", 12), ("r6", r6s)];
    let steps: Vec<(u8, u16)> = rules
        .iter()
        .flat_map(|&(rule, times)| std::iter::repeat_n(rule, times))
        .enumerate()
        .map(|(i, rule)| (0x80 | i as u8, index_of(bytes, rule) as u16))
        .collect();
    let mut out = b"MCTP\x01".to_vec();
    out.extend(&bytes[4..8]);
    out.extend((index_of(bytes, "hy") as u16).to_le_bytes());
    out.push(steps.len() as u8);
    out.extend((steps.len() as u16).to_le_bytes());
    out.extend([0, 0]);
    for (goal, rule) in steps {
        out.push(goal);
        out.extend(rule.to_le_bytes());
    }
    SavedProof {
        library: 0,
        bytes: summed(out),
    }
}

fn opened(r6s: usize) -> Ui {
    opened_on(r6s, |_| {})
}

fn opened_on(r6s: usize, set: impl FnOnce(&mut Ui)) -> Ui {
    let bytes = pack_all(&db(&format!("{LOGIC}{BIG}"))).expect("the library packs");
    let proof = saved(&bytes, r6s);
    let mut ui = ui_over(bytes, &[], &[]);
    set(&mut ui);
    assert_eq!(ui.restore_proof(proof), Ok(()));
    try_open(&mut ui, "hy");
    ui
}

#[test]
fn a_goal_of_190_bytes_has_its_list_and_one_of_193_has_none() {
    let fits = opened(3);
    assert_eq!(fits.goal_term_bytes(), Some(190));
    assert!(
        !fits.candidates().is_empty(),
        "a goal of 190 bytes is searched"
    );
    let ui = opened(4);
    assert_eq!(ui.goal_term_bytes(), Some(193));
    assert!(
        ui.candidates().is_empty(),
        "no list for a goal of 193 bytes"
    );
    assert_eq!(at(&ui).candidate, None);
}

#[test]
fn a_goal_past_192_bytes_draws_an_ellipsis_and_no_list_and_the_keys_work() {
    let mut ui = opened(4);
    let rows = ui.frame();
    assert!(
        (8 * 3..8 * 7).all(|y| (0..96).all(|x| !rows.get(x, y))),
        "the list area is blank"
    );
    check_frame(&rows, "proving-term-past-192");
    let before = at(&ui);
    refused(&mut ui, &[Enter], "Apply", "No candidate", None);
    assert_eq!((at(&ui).steps, at(&ui).open), (before.steps, before.open));
    ui.press_settled(F2);
    assert_eq!(at(&ui).view, View::Hyps);
    refused(&mut ui, &[Enter], "Use", "No match", None);
    ui.press_settled(F2);
    assert_eq!(at(&ui).view, View::Candidates);
    let steps = at(&ui).steps;
    ui.press_settled(F4);
    assert_eq!(at(&ui).steps, steps - 1, "Undo takes the last step back");
    assert_eq!(ui.goal_term_bytes(), Some(190));
}

#[test]
fn a_tree_row_past_192_bytes_is_the_ellipsis_row_on_the_calculators_model() {
    let mut ui = opened_on(4, |ui| {
        ui.set_finish(false);
        ui.set_auto(false);
    });
    assert_eq!(ui.goal_term_bytes(), Some(193));
    ui.press_settled(F5);
    assert_eq!(at(&ui).view, View::Tree);
    check_frame(&ui.frame(), "proving-calc-tree-term-past-192");
    let mut fits = opened_on(3, |ui| {
        ui.set_finish(false);
        ui.set_auto(false);
    });
    assert_eq!(fits.goal_term_bytes(), Some(190));
    fits.press_settled(F5);
    assert!(fits.frame() != ui.frame(), "190 bytes draws, 193 does not");
}
