//! Subgoals and goals drawn as an ellipsis: a statement past one statement's caps, the store's limits of 768 tokens
//! and 384 nodes, a goal past a cap with its subgoals drawn, an ellipsis subgoal entered and left, and an ellipsis row
//! scrolling into view. Every frame is the model's through the rig; the libraries put the view at each edge, with the
//! precondition asserted from the model's caps.

use crate::built::Built;
use crate::proof_libs::{big, store};
use crate::proof_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::lib_of;
use mcui::Key;
use mcui::caps::{statement_within, subgoals_within};
use mcui::expr::Expr;
use std::collections::BTreeMap;

/// The goal and the subgoals of the root of theorem `n`, as the model reads them.
fn root_of(built: &'static Built, n: usize) -> (Expr, Vec<Expr>) {
    node_of(built, n, &[])
}

fn node_of(built: &'static Built, n: usize, path: &[usize]) -> (Expr, Vec<Expr>) {
    let lib = lib_of(built);
    let goals = lib.goals(n).expect("the model reads the proof");
    let view = lib.view(&goals, &goals.node(path));
    (view.goal, view.subgoals)
}

fn tokens(e: &Expr) -> usize {
    e.tokens().len()
}

fn app_taken(p: &mut Prover) -> (u8, u8) {
    (
        p.w.list.run.byte("PVW_TAKEN"),
        p.w.list.run.byte("PVW_INSTORE"),
    )
}

/// Opens `n`, checks what fm holds against the model's caps, then enters subgoal `k` and comes back with LEFT.
fn open_enter_back(built: &'static Built, n: usize, k: usize, taken: usize) -> Prover {
    let (goal, subs) = root_of(built, n);
    assert_eq!(
        subgoals_within(&goal, &subs),
        taken,
        "the model's caps take {taken}"
    );
    let mut p = Prover::at_quiet(built, n);
    assert_eq!(
        app_taken(&mut p),
        (taken as u8, 1),
        "the store holds the goal and {taken} subgoals"
    );
    for _ in 0..k {
        p.press(DOWN, Key::Down);
    }
    p.press(ENTER, Key::Enter);
    p.same_position("entered");
    assert_eq!(p.at_model().unwrap().path, vec![k]);
    p.press(LEFT, Key::Left);
    p.same_position("back");
    let w = p.at_model().unwrap();
    assert_eq!(
        (w.path.len(), w.selected),
        (0, k),
        "LEFT selects the subgoal it came from"
    );
    p
}

#[test]
fn a_subgoal_of_255_tokens_is_drawn_and_one_of_256_is_an_ellipsis_entered_and_left() {
    for (wn, drawn) in [(1, true), (2, false)] {
        let (built, n) = big(62, wn);
        let (goal, subs) = root_of(built, n);
        assert_eq!(tokens(&subs[1]), if drawn { 255 } else { 256 });
        assert_eq!(statement_within(&subs[1]), drawn);
        assert_eq!(subgoals_within(&goal, &subs), if drawn { 2 } else { 1 });
        let p = open_enter_back(built, n, 1, if drawn { 2 } else { 1 });
        assert_eq!(p.at_model().unwrap().selected, 1);
    }
}

/// A view of a goal and three subgoals at the store's token limit, and one token over.
#[test]
fn a_view_of_768_tokens_takes_all_three_subgoals_and_769_leaves_the_third_out() {
    for (gwn, taken) in [(1, 3), (2, 2)] {
        let (built, n) = store(
            &format!("proof-tok-{gwn}"),
            (0, gwn),
            &[(31, 5), (31, 5), (31, 5)],
        );
        let (goal, subs) = root_of(built, n);
        let total: usize = tokens(&goal) + subs.iter().map(tokens).sum::<usize>();
        assert_eq!(total, 767 + gwn, "the tokens of the view");
        assert!(subs.iter().all(|s| tokens(s) == 255));
        let nodes: usize = goal.len() + subs.iter().map(Expr::len).sum::<usize>();
        assert!(nodes < 150, "the node cap is far: {nodes}");
        open_enter_back(built, n, 2, taken);
    }
}

/// A view at the store's node limit, and one node over, where fm_nodes refuses the third subgoal and fm_trim drops it.
#[test]
fn a_view_of_384_nodes_takes_all_three_subgoals_and_385_leaves_the_third_out() {
    for (gwn, taken) in [(5, 3), (6, 2)] {
        let (built, n) = store(
            &format!("proof-node-{gwn}"),
            (0, gwn),
            &[(0, 125), (0, 125), (0, 125)],
        );
        let (goal, subs) = root_of(built, n);
        let nodes: usize = goal.len() + subs.iter().map(Expr::len).sum::<usize>();
        assert_eq!(nodes, 379 + gwn, "the nodes of the view");
        let total: usize = tokens(&goal) + subs.iter().map(tokens).sum::<usize>();
        assert!(total < 768, "the token cap is far: {total}");
        open_enter_back(built, n, 2, taken);
    }
}

/// A goal of 256 tokens is an ellipsis alone with its by row and subgoals; 255 is drawn.
#[test]
fn a_goal_past_a_cap_is_an_ellipsis_with_its_subgoals_drawn_and_can_be_walked() {
    for (wn, over) in [(1, false), (2, true)] {
        let (built, n) = big(62, wn);
        let (_, subs) = root_of(built, n);
        assert_eq!(statement_within(&subs[1]), !over);
        let mut p = Prover::at_quiet(built, n);
        p.press(DOWN, Key::Down);
        p.press(ENTER, Key::Enter);
        p.same_position("entered");
        let (goal, below) = node_of(built, n, &[1]);
        assert_eq!(statement_within(&goal), !over, "the node's goal");
        assert_eq!(below.len(), 1, "its subgoal is drawn");
        p.press(F1, Key::F1);
        p.same_position("unfolded");
        p.press(F1, Key::F1);
        p.press(ENTER, Key::Enter);
        p.same_position("into the leaf");
        p.press(LEFT, Key::Left);
        p.press(LEFT, Key::Left);
        p.same_position("back at the root");
        assert_eq!(p.at_model().unwrap().path.len(), 0);
    }
}

/// What the row a scroll brings in is, from the app's own view tables.
pub fn entering(p: &mut Prover, was: &Where, now: &Where) -> Option<&'static str> {
    let row = match now.scroll as isize - was.scroll as isize {
        0 => return None,
        1 => now.scroll + 5,
        -1 => now.scroll,
        d => panic!("a scroll of {d}"),
    };
    let run = &mut p.w.list.run;
    let (g, taken, instore) = (
        usize::from(run.byte("PVW_G")),
        usize::from(run.byte("PVW_TAKEN")),
        run.byte("PVW_INSTORE") != 0,
    );
    assert!(instore);
    Some(if row < g {
        "goal row"
    } else if row == g {
        "by row"
    } else if row - g > taken {
        "ellipsis row"
    } else {
        "subgoal row"
    })
}

#[test]
fn ellipsis_rows_scroll_in_going_down_and_going_up_as_partial_draws() {
    let (built, n) = crate::proof_libs::fan_big(62, 2, 10);
    let (goal, expr) = root_of(built, n);
    assert_eq!(expr.len(), 10);
    assert_eq!(
        subgoals_within(&goal, &expr),
        1,
        "every subgoal after the first is an ellipsis"
    );
    let mut p = Prover::at_quiet(built, n);
    assert_eq!(app_taken(&mut p), (1, 1));
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (scan, key, name) in [
        (DOWN, Key::Down, "down"),
        (UP, Key::Up, "up"),
        (DOWN, Key::Down, "down"),
    ] {
        for _ in 0..40 {
            let was = p.at_model().unwrap();
            p.press(scan, key);
            p.same_position(name);
            let now = p.at_model().unwrap();
            if now == was {
                break;
            }
            if let Some(row) = entering(&mut p, &was, &now) {
                *seen.entry(format!("{name}, {row} enters")).or_default() += 1;
            }
        }
    }
    println!("rows entering: {seen:?}");
    let got = |k: &str| seen.get(k).copied().unwrap_or(0);
    assert!(got("down, ellipsis row enters") >= 2, "{seen:?}");
    assert!(got("up, ellipsis row enters") >= 1, "{seen:?}");
}
