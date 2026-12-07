//! The proving screen as the calculator's will be: candidates searched and drawn in section
//! order, no finish and the Tree key built.

mod support;

use mcglyph::Bitmap;
use mcui::Key::*;
use mcui::{Ui, View};
use support::kit::{MARKS, aply, at, kept, offered, pack, refused, select, try_open};
use support::{LOGIC, bare_bytes, check_frame, key_label_is, press, proving_bytes, ui_over};

const TOO_LARGE: &str = "Its proof is too large";
const UNCHECKED: &str = "It has not been checked";
const FAILED: &str = "It failed its check";

/// A screen with the search on, and the finish off.
fn calc_over(bytes: Vec<u8>, unchecked: &[&str], failed: &[&str]) -> Ui {
    let mut ui = ui_over(bytes, unchecked, failed);
    ui.set_finish(false);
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

/// The goal `tmany` proves has twelve candidates, more than the list has rows: the run of its
/// root's syntax axiom with the larger conclusions first, then the two bare conclusions.
const TMANY: [&str; 12] = [
    "a1i", "mpd", "syl", "id", "axa1", "axa2", "axa3", "axa4", "axa5", "axa6", "ax-mp", "foo",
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
fn candidates_come_in_section_order_and_scroll_by_row_and_by_page() {
    let mut ui = tmany();
    assert_eq!(offered(&mut ui), TMANY);

    let mut ui = tmany();
    let top = ui.frame();
    frame(&ui, "proving-calc-top");
    assert_eq!(on(&ui), row("a1i", 1));
    ui.press_settled(Down);
    assert_eq!(on(&ui), row("mpd", 2));
    assert!(ui.frame() != top);
    frame(&ui, "proving-calc-moved");

    press(&mut ui, &[Down; 3]);
    assert_eq!(on(&ui), row("axa1", 0));
    frame(&ui, "proving-calc-row");
    assert!(ui.frame() != top);

    let mut paged = tmany();
    paged.press_settled(Right);
    assert_eq!(on(&paged), row("axa1", 0));
    frame(&paged, "proving-calc-page");
    paged.press_settled(Right);
    assert_eq!(on(&paged), row("axa5", 0));
    paged.press_settled(Left);
    assert_eq!(on(&paged), row("axa1", 0));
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

/// The pixels of the third key, rows 56 to 63.
fn third_key(frame: &Bitmap) -> Vec<bool> {
    (56..64)
        .flat_map(|y| (38..58).map(move |x| (x, y)))
        .map(|(x, y)| frame.get(x, y))
        .collect()
}

#[test]
fn the_third_key_has_no_label_and_does_nothing_in_the_candidates_and_hyps_views() {
    let mut tree = tmany();
    tree.press_settled(F5);
    assert_eq!(at(&tree).view, View::Tree);
    let blank = third_key(&tree.frame());
    assert!(blank.iter().all(|&on| !on), "a key with no label is clear");
    for view in [View::Candidates, View::Hyps] {
        for filling in [None, Some(0), Some(3)] {
            let mut ui = tmany();
            if view == View::Hyps {
                ui.press_settled(F2);
            }
            ui.set_filling(filling);
            assert_eq!(at(&ui).view, view);
            let start = ui.frame();
            let name = format!("{view:?} {filling:?}");
            assert_eq!(third_key(&start), blank, "{name}: no label");
            let first = if view == View::Hyps { "Use" } else { "Aply" };
            for (key, label) in [(0, first), (1, "Hyp"), (3, "Undo"), (4, "Tree")] {
                assert!(key_label_is(&start, key, label), "{name}: {label}");
            }
            let (depth, saved) = (ui.depth(), kept(&ui));
            let state = at(&ui);
            let shown = |w: &support::kit::Where| {
                (
                    w.open,
                    w.steps,
                    w.finished,
                    w.goal,
                    w.candidate.clone(),
                    w.new_goals,
                    w.mark,
                )
            };
            ui.press(F3);
            assert!(ui.frame() == start, "{name}: the frame");
            assert_eq!(ui.depth(), depth, "{name}: the stack");
            assert_eq!(kept(&ui), saved, "{name}: the saved log");
            assert_eq!(shown(&at(&ui)), shown(&state), "{name}: the screen");
            ui.press(F2);
            let other = if view == View::Hyps {
                View::Candidates
            } else {
                View::Hyps
            };
            assert_eq!(at(&ui).view, other, "{name}: the next key");
        }
    }
}

#[test]
fn tree_opens_on_the_calculators_model_and_clear_leaves_it() {
    let mut ui = tmany();
    let start = ui.frame();
    ui.press_settled(F5);
    assert_eq!(at(&ui).view, View::Tree);
    frame(&ui, "proving-calc-tree");
    ui.press_settled(Clear);
    assert_eq!(at(&ui).view, View::Candidates);
    assert!(ui.frame() == start);
    assert_eq!(at(&ui).steps, 0);
}

/// Closes the goal on screen with hypothesis `n`, counting from one.
fn use_hyp(ui: &mut Ui, n: usize) {
    press(ui, &[F2]);
    press(ui, &vec![Down; n - 1]);
    ui.press_settled(F1);
}

#[test]
fn the_tree_of_a_partly_done_parent_on_the_calculators_model() {
    let mut ui = calc(proving_bytes(), "syl");
    aply(&mut ui, "mpd");
    use_hyp(&mut ui, 1);
    assert_eq!((at(&ui).steps, at(&ui).open), (2, 1));
    ui.press_settled(F5);
    assert_eq!(at(&ui).view, View::Tree);
    frame(&ui, "proving-calc-tree-partial");
}

#[test]
fn the_tree_row_of_a_goal_holding_an_unknown_on_the_calculators_model() {
    let mut ui = calc(proving_bytes(), "a1i");
    aply(&mut ui, "ax-mp");
    assert_eq!((at(&ui).steps, at(&ui).open), (1, 2));
    ui.press_settled(F5);
    assert_eq!(at(&ui).view, View::Tree);
    frame(&ui, "proving-calc-tree-unknown");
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
    assert_eq!(on(&ui), row("a1i", 1));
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
    // search off: nothing listed or applied
    let mut ui = proving_with(|ui| ui.set_search(false));
    try_open(&mut ui, "foo");
    assert_eq!(at(&ui).candidate, None);
    refused(&mut ui, &[Enter], "Apply", "Not available yet", None);

    // finish off: the proof ends with its unknown unbound
    let mut ui = proving_with(|ui| ui.set_finish(false));
    try_open(&mut ui, "id");
    for label in ["mpd", "ax-1", "ax-1"] {
        aply(&mut ui, label);
    }
    let now = at(&ui);
    assert_eq!((now.open, now.finished), (0, false));

    // Tree not built: the list and Aply stay, Tree does not open
    let mut ui = proving_with(|ui| ui.set_tree(false));
    try_open(&mut ui, "tmany");
    refused(&mut ui, &[F5], "Tree", "Not available yet", None);
    assert_eq!(at(&ui).view, View::Candidates);
    aply(&mut ui, "id");
    assert!(at(&ui).finished);
}

#[test]
fn listless_is_the_search_and_the_finish_off_together() {
    let mut all = ui_over(proving_bytes(), &[], &[]);
    all.set_listless(true);
    let mut one_by_one = proving_with(|ui| {
        ui.set_search(false);
        ui.set_finish(false);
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

    // off again, the two are on, and the order stays as it was set
    let mut ui = ui_over(proving_bytes(), &[], &[]);
    ui.set_listless(true);
    ui.set_listless(false);
    try_open(&mut ui, "tmany");
    assert_eq!(offered(&mut ui), TMANY);
    aply(&mut ui, "id");
    assert!(at(&ui).finished, "Aply ran");
}
