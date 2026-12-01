//! A goal past the caps of one statement is an ellipsis alone, and the proof can still be walked
//! through it: its by row and its subgoals are drawn as usual.

mod support;

use mcui::Key::*;
use mcui::canvas::{STATEMENT_WIDTH, TEXT_WIDTH};
use mcui::caps::statement_within;
use mcui::data::{Installed, Lib};
use mcui::expr::Expr;
use mcui::fold::{Folds, Layout, layout};
use mcui::{State, Ui, goal_layout, subgoal_layouts};
use support::{check_frame, db, index_of, open, pack_all, statuses, ui_over};

/// `|- Q` with `wi` layers of implication and `wn` negations over `ph`, as a statement and as the
/// steps that build it.
fn wff(wi: usize, wn: usize) -> (String, String) {
    let (mut text, mut steps) = ("ph".to_string(), "wph".to_string());
    for _ in 0..wi {
        text = format!("( ph -> {text} )");
        steps = format!("wph {steps} wi");
    }
    for _ in 0..wn {
        text = format!("-. {text}");
        steps = format!("{steps} wn");
    }
    (text, steps)
}

/// A theorem `big` of two hypotheses, `|- ph` and `|- Q`, whose root has two subgoals: `|- ph` and
/// `|- ( ph -> Q )`, which is four tokens longer than the root. The second one is proved from `|- Q`.
fn library(wi: usize, wn: usize) -> Vec<u8> {
    let (q, steps) = wff(wi, wn);
    let src = format!(
        "$c ( ) -> -. wff |- $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\n\
         wi $a wff ( ph -> ps ) $.\nwn $a wff -. ph $.\n\
         ${{\n  min $e |- ph $.\n  maj $e |- ( ph -> ps ) $.\n  ax-mp $a |- ps $.\n$}}\n\
         ${{\n  bi.1 $e |- ps $.\n  ax-b $a |- ( ph -> ps ) $.\n$}}\n\
         ${{\n  big.1 $e |- ph $.\n  big.2 $e |- {q} $.\n  big $p |- {q} $= \
         wph {steps} big.1 wph {steps} big.2 ax-b ax-mp $.\n$}}\n"
    );
    pack_all(&db(&src)).expect("the library packs")
}

/// The goal of the node at `path` in `big`, as the model reads it.
fn goal_at(bytes: &[u8], path: &[usize]) -> Expr {
    let lib = Lib::new(
        Installed {
            name: "logic".into(),
            bytes: bytes.to_vec(),
        },
        statuses(bytes, &[], &[]),
    )
    .expect("the library loads");
    let goals = lib.goals(index_of(bytes, "big")).expect("the proof reads");
    lib.view(&goals, &goals.node(path)).goal
}

fn ellipsis_alone(goal: &Expr) -> Layout {
    layout(goal, &Folds::none(goal), STATEMENT_WIDTH).clipped(STATEMENT_WIDTH, 0)
}

fn ellipsis_in(goal: &Expr, indent: usize) -> Layout {
    let width = TEXT_WIDTH - indent;
    layout(goal, &Folds::none(goal), width).clipped(width, 0)
}

fn proof_at(ui: &Ui) -> (Vec<usize>, usize, bool) {
    match ui.state() {
        State::Proof {
            path,
            selected,
            on_goal,
            pending: false,
            ..
        } => (path, selected, on_goal),
        other => panic!("not a settled proof: {other:?}"),
    }
}

#[test]
fn a_goal_of_256_tokens_is_an_ellipsis_with_its_by_row_and_its_subgoals_and_can_be_walked() {
    let bytes = library(62, 2);
    let root = goal_at(&bytes, &[]);
    let over = goal_at(&bytes, &[1]);
    assert_eq!((root.tokens().len(), over.tokens().len()), (252, 256));
    assert!(statement_within(&root) && !statement_within(&over));
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    open(&mut ui, "big");
    ui.press_settled(F3);
    assert_eq!(proof_at(&ui), (vec![], 0, false));
    let subs = subgoal_layouts(&root, &[goal_at(&bytes, &[0]), over.clone()]);
    assert_eq!(
        subs[1].0,
        ellipsis_in(&over, subs[1].1),
        "the second subgoal is an ellipsis"
    );
    ui.press_settled(Down);
    ui.press_settled(Enter);
    assert_eq!(proof_at(&ui), (vec![1], 0, false));
    assert_eq!(goal_layout(&over, false), ellipsis_alone(&over));
    assert_eq!(
        goal_layout(&over, true),
        ellipsis_alone(&over),
        "folded or not"
    );
    check_frame(&ui.frame(), "proof-goal-over-cap");
    ui.press_settled(Enter);
    assert_eq!(
        proof_at(&ui),
        (vec![1, 0], 0, true),
        "a leaf proved by a hypothesis"
    );
    ui.press_settled(Left);
    assert_eq!(proof_at(&ui), (vec![1], 0, false));
    ui.press_settled(F1);
    assert_eq!(proof_at(&ui), (vec![1], 0, false));
}

#[test]
fn a_goal_of_255_tokens_is_drawn_and_its_neighbour_of_256_is_not() {
    let bytes = library(62, 1);
    let at_cap = goal_at(&bytes, &[1]);
    assert_eq!(at_cap.tokens().len(), 255);
    assert!(statement_within(&at_cap));
    assert_ne!(goal_layout(&at_cap, false), ellipsis_alone(&at_cap));
    let subs = subgoal_layouts(
        &goal_at(&bytes, &[]),
        &[goal_at(&bytes, &[0]), at_cap.clone()],
    );
    assert_ne!(
        subs[1].0,
        ellipsis_in(&at_cap, subs[1].1),
        "the subgoal at the cap is drawn"
    );
    let mut ui = ui_over(bytes, &[], &[]);
    open(&mut ui, "big");
    ui.press_settled(F3);
    ui.press_settled(Down);
    ui.press_settled(Enter);
    assert_eq!(proof_at(&ui), (vec![1], 0, false));
}
