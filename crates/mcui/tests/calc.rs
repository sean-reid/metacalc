//! The proving screen as the calculator's will be: candidates searched and drawn in database
//! order, no finish, and the keys Auto and Tree not built.

mod support;

use mcui::Key::*;
use mcui::{Ui, View};
use support::kit::{MARKS, aply, at, kept, offered, pack, refused, select, try_open};
use support::{LOGIC, bare_bytes, check_frame, press, proving_bytes, ui_over};

const TOO_LARGE: &str = "Its proof is too large";
const UNCHECKED: &str = "It has not been checked";
const FAILED: &str = "It failed its check";

/// A screen with the search on, the finish off, the keys not built and database order.
fn calc_over(bytes: Vec<u8>, unchecked: &[&str], failed: &[&str]) -> Ui {
    let mut ui = ui_over(bytes, unchecked, failed);
    ui.set_finish(false);
    ui.set_keys(false);
    ui.set_database_order(true);
    ui
}

fn calc(bytes: Vec<u8>, label: &str) -> Ui {
    let mut ui = calc_over(bytes, &[], &[]);
    try_open(&mut ui, label);
    ui
}

fn frame(ui: &Ui, name: &str) {
    check_frame(&ui.frame(), name);
}

/// The goal `tmany` proves has twelve candidates, more than the list has rows.
const TMANY: [&str; 12] = [
    "ax-mp", "a1i", "mpd", "syl", "id", "foo", "axa1", "axa2", "axa3", "axa4", "axa5", "axa6",
];

fn tmany() -> Ui {
    calc(proving_bytes(), "tmany")
}

/// Highlights candidate `label` from the top of the list.
fn pick(ui: &mut Ui, label: &str) {
    press(ui, &[Up; 40]);
    select(ui, label);
}

fn on(ui: &Ui) -> (Option<String>, Option<usize>, Option<char>) {
    let now = at(ui);
    (now.candidate, now.new_goals, now.mark)
}

fn row(label: &str, goals: usize) -> (Option<String>, Option<usize>, Option<char>) {
    (Some(label.to_string()), Some(goals), None)
}

#[test]
fn candidates_come_in_database_order_and_scroll_by_row_and_by_page() {
    let mut ui = tmany();
    assert_eq!(offered(&mut ui), TMANY);

    let mut ui = tmany();
    let top = ui.frame();
    frame(&ui, "proving-calc-top");
    assert_eq!(on(&ui), row("ax-mp", 2));
    ui.press_settled(Down);
    assert_eq!(on(&ui), row("a1i", 1));
    assert!(ui.frame() != top);
    frame(&ui, "proving-calc-moved");

    press(&mut ui, &[Down; 3]);
    assert_eq!(on(&ui), row("id", 0));
    frame(&ui, "proving-calc-row");
    assert!(ui.frame() != top);

    let mut paged = tmany();
    paged.press_settled(Right);
    assert_eq!(on(&paged), row("id", 0));
    frame(&paged, "proving-calc-page");
    paged.press_settled(Right);
    assert_eq!(on(&paged), row("axa3", 0));
    paged.press_settled(Left);
    assert_eq!(on(&paged), row("id", 0));
}

#[test]
fn a_goal_nothing_fits_says_so_and_aply_says_there_is_no_candidate() {
    let mut ui = calc(bare_bytes(), "th");
    assert_eq!(at(&ui).candidate, None);
    frame(&ui, "proving-calc-none");
    refused(
        &mut ui,
        &[Enter],
        "Apply",
        "No candidate",
        Some("proving-calc-notice-none"),
    );
    assert_eq!((at(&ui).steps, at(&ui).open), (0, 1));
}

#[test]
fn a_bare_unknown_goal_says_not_known_yet_and_aply_says_the_same() {
    let mut ui = tmany();
    for label in ["ax-mp", "a1i", "id"] {
        aply(&mut ui, label);
    }
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.goal), (3, 1, Some(1)));
    assert_eq!(now.candidate, None);
    frame(&ui, "proving-calc-unknown");
    refused(
        &mut ui,
        &[Enter],
        "Apply",
        "Not known yet",
        Some("proving-calc-notice-unknown"),
    );
    refused(&mut ui, &[F1], "Apply", "Not known yet", None);
}

fn marked_ui() -> Ui {
    let mut ui = calc_over(pack(MARKS), &["a1u"], &["a1f"]);
    try_open(&mut ui, "tg2");
    ui
}

#[test]
fn a_barred_candidate_shows_its_mark_before_the_count_and_aply_refuses_it() {
    let mut ui = marked_ui();
    frame(&ui, "proving-calc-marked");
    let mut seen = Vec::new();
    for label in ["a1f", "a1u", "a1k"] {
        pick(&mut ui, label);
        let now = at(&ui);
        seen.push((label, now.mark, now.new_goals));
    }
    // the failed one, the unchecked one, and the checked one that has no mark
    assert_eq!(
        seen,
        [
            ("a1f", Some(mcglyph::CROSS), Some(1)),
            ("a1u", Some('?'), Some(1)),
            ("a1k", None, Some(1))
        ]
    );
    pick(&mut ui, "a1u");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        UNCHECKED,
        Some("proving-calc-notice-unchecked"),
    );
    pick(&mut ui, "a1f");
    refused(
        &mut ui,
        &[Enter],
        "Apply",
        FAILED,
        Some("proving-calc-notice-failed"),
    );
    assert_eq!((at(&ui).steps, at(&ui).open), (0, 1));
    pick(&mut ui, "a1k");
    ui.press_settled(F1);
    assert_eq!((at(&ui).steps, at(&ui).open), (1, 1));
}

/// Goals by the dozen, then three assertions that fit `( ps -> ph )` in different ways: `cr` has
/// the shape and does not unify, `cz` neither lists nor unifies.
const CAPS: &str = "
${ cw.1 $e |- ( ph -> ps ) $. cw.2 $e |- ( ph -> ps ) $. cw.3 $e |- ( ph -> ps ) $.
   cw $a |- ( ph -> ps ) $. $}
${ cx.1 $e |- ( ph -> ps ) $. cx.2 $e |- ( ph -> ps ) $. cx $a |- ( ph -> ps ) $. $}
${ cr.1 $e |- ph $. cr $a |- ( ph -> ph ) $. $}
cz $a |- ( ph -> ph ) $.
${ tcw.1 $e |- ph $. tcw $p |- ( ps -> ph ) $= wph wps tcw.1 a1i $. $}
";

/// 94 goals made, one of `cx` away from the goals cap.
fn near_the_cap() -> Ui {
    let mut ui = calc(pack(&format!("{LOGIC}{CAPS}")), "tcw");
    for _ in 0..31 {
        aply(&mut ui, "cw");
    }
    assert_eq!((at(&ui).steps, at(&ui).open), (31, 94 - 31));
    ui
}

fn listed(ui: &mut Ui, labels: &[&str]) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for &label in labels {
        press(ui, &[Up; 40]);
        for _ in 0..300 {
            let now = at(ui);
            if now.candidate.as_deref() == Some(label) {
                out.push((label.to_string(), now.new_goals.unwrap()));
                break;
            }
            let before = ui.frame();
            ui.press_settled(Down);
            if ui.frame() == before {
                break;
            }
        }
    }
    press(ui, &[Up; 40]);
    out
}

#[test]
fn at_the_goals_cap_a_candidate_is_listed_by_its_shape_and_aply_says_it_is_too_large() {
    let mut ui = near_the_cap();
    // one goal of room: cx adds one and unifies, cw adds two and fits, cr adds none and does not unify
    assert_eq!(
        listed(&mut ui, &["cw", "cx", "cr", "cz"]),
        [("cw".to_string(), 3), ("cx".to_string(), 2)]
    );
    frame(&ui, "proving-calc-cap-under");
    aply(&mut ui, "cx");
    let now = at(&ui);
    assert_eq!((now.steps, now.open), (32, 94 - 31 + 1));
    // at the cap: cr adds a goal and fits, cz adds none and does not unify
    assert_eq!(
        listed(&mut ui, &["cw", "cx", "cr", "cz"]),
        [
            ("cw".to_string(), 3),
            ("cx".to_string(), 2),
            ("cr".to_string(), 1)
        ]
    );
    frame(&ui, "proving-calc-cap");
    pick(&mut ui, "cr");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        TOO_LARGE,
        Some("proving-calc-notice-cap"),
    );
    pick(&mut ui, "cw");
    refused(&mut ui, &[Enter], "Apply", TOO_LARGE, None);
    assert_eq!(at(&ui).steps, 32);
}

#[test]
fn a_candidate_that_breaks_a_distinct_variable_rule_is_listed_and_refused() {
    let mut ui = calc(proving_bytes(), "tq");
    pick(&mut ui, "ax-5");
    assert_eq!(at(&ui).new_goals, Some(0));
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "It breaks a distinct variable rule",
        Some("proving-calc-notice-distinct"),
    );
    assert_eq!((at(&ui).steps, at(&ui).open), (0, 1));
}

#[test]
fn aply_that_closes_the_last_goal_finishes_or_says_not_valid_yet() {
    let mut ui = tmany();
    aply(&mut ui, "id");
    let now = at(&ui);
    assert_eq!(
        (now.open, now.steps, now.finished, now.goal),
        (0, 1, true, None)
    );
    frame(&ui, "proving-calc-finished");

    // the unknown the last step leaves is not bound without the finish
    let mut ui = calc(proving_bytes(), "id");
    for label in ["mpd", "ax-1"] {
        aply(&mut ui, label);
    }
    assert_eq!(at(&ui).open, 1);
    aply(&mut ui, "ax-1");
    let now = at(&ui);
    assert_eq!(
        (now.open, now.steps, now.finished, now.goal),
        (0, 3, false, None)
    );
    frame(&ui, "proving-calc-not-valid");
}

#[test]
fn auto_and_tree_say_they_are_not_available_and_leave_the_screen_alone() {
    let mut ui = tmany();
    let start = ui.frame();
    refused(
        &mut ui,
        &[F3],
        "Auto",
        "Not available yet",
        Some("proving-calc-auto"),
    );
    refused(
        &mut ui,
        &[F5],
        "Tree",
        "Not available yet",
        Some("proving-calc-tree"),
    );
    assert!(ui.frame() == start);
    assert_eq!(at(&ui).view, View::Candidates);
    ui.press_settled(F2);
    refused(&mut ui, &[F3], "Auto", "Not available yet", None);
    refused(&mut ui, &[F5], "Tree", "Not available yet", None);
    assert_eq!(at(&ui).view, View::Hyps);
    assert_eq!(at(&ui).steps, 0);
}

#[test]
fn undo_after_aply_gives_the_candidates_back() {
    let mut ui = tmany();
    let start = ui.frame();
    press(&mut ui, &[Down, Down]);
    ui.press_settled(Enter);
    let now = at(&ui);
    assert_eq!((now.steps, now.open), (1, 2));
    assert!(ui.frame() != start);
    assert_eq!(kept(&ui).len(), 1);
    ui.press_settled(F4);
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.goal), (0, 1, Some(0)));
    assert_eq!(on(&ui), row("ax-mp", 2));
    assert!(ui.frame() == start);
    frame(&ui, "proving-calc-undo");
    assert_eq!(kept(&ui), []);
    // the order holds after the trial was rebuilt
    let mut ui = tmany();
    aply(&mut ui, "a1i");
    ui.press_settled(F4);
    assert_eq!(offered(&mut ui), TMANY);
}

fn proving_with(set: impl FnOnce(&mut Ui)) -> Ui {
    let mut ui = ui_over(proving_bytes(), &[], &[]);
    set(&mut ui);
    ui
}

#[test]
fn each_switch_acts_alone() {
    // search off: nothing listed or applied, and Auto still runs
    let mut ui = proving_with(|ui| ui.set_search(false));
    try_open(&mut ui, "foo");
    assert_eq!(at(&ui).candidate, None);
    refused(&mut ui, &[Enter], "Apply", "Not available yet", None);
    ui.press_settled(F3);
    assert!(at(&ui).finished);

    // finish off: the proof ends with its unknown unbound
    let mut ui = proving_with(|ui| ui.set_finish(false));
    try_open(&mut ui, "id");
    for label in ["mpd", "ax-1", "ax-1"] {
        aply(&mut ui, label);
    }
    let now = at(&ui);
    assert_eq!((now.open, now.finished), (0, false));

    // keys not built: the list and Aply stay, Auto and Tree do not run
    let mut ui = proving_with(|ui| ui.set_keys(false));
    try_open(&mut ui, "tmany");
    assert_eq!(at(&ui).candidate.as_deref(), Some("a1i"));
    refused(&mut ui, &[F3], "Auto", "Not available yet", None);
    refused(&mut ui, &[F5], "Tree", "Not available yet", None);
    aply(&mut ui, "id");
    assert!(at(&ui).finished);

    // database order: the same twelve, in statement order
    let mut ui = proving_with(|ui| ui.set_database_order(true));
    try_open(&mut ui, "tmany");
    assert_eq!(offered(&mut ui), TMANY);
    let mut ui = proving_with(|_| {});
    try_open(&mut ui, "tmany");
    let mut section = offered(&mut ui);
    assert_ne!(section, TMANY);
    section.sort();
    let mut database = TMANY.map(String::from).to_vec();
    database.sort();
    assert_eq!(section, database);
}

#[test]
fn listless_is_the_three_switches_off_together() {
    let mut all = ui_over(proving_bytes(), &[], &[]);
    all.set_listless(true);
    let mut one_by_one = proving_with(|ui| {
        ui.set_search(false);
        ui.set_finish(false);
        ui.set_keys(false);
    });
    for ui in [&mut all, &mut one_by_one] {
        try_open(ui, "a1i");
    }
    assert!(all.frame() == one_by_one.frame());
    check_frame(&all.frame(), "proving-listless-root");
    refused(
        &mut one_by_one,
        &[Enter],
        "Apply",
        "Not available yet",
        None,
    );
    refused(&mut one_by_one, &[F3], "Auto", "Not available yet", None);

    // off again, the three are on, and the order stays as it was set
    let mut ui = ui_over(proving_bytes(), &[], &[]);
    ui.set_database_order(true);
    ui.set_listless(true);
    ui.set_listless(false);
    try_open(&mut ui, "tmany");
    assert_eq!(offered(&mut ui), TMANY);
    ui.press_settled(F3);
    assert!(at(&ui).finished, "Auto ran");
}
