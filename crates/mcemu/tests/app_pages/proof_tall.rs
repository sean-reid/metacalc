//! An unfolded goal taller than the window: F1, the goal's scroll down to the by row entering at the bottom, on to the
//! first subgoal and the second, and back up to the goal's top. Every move is a partial draw with the model's mask, and
//! the cases no shipped library reaches are measured on the stub OS.

use crate::proof_ellipsis::entering;
use crate::proof_libs::big;
use crate::proof_rig::*;
use crate::shellrig::*;
use mcui::Key;
use std::collections::BTreeMap;

pub const MOVE_CEILING: u32 = 300_000;

/// Presses `scan` until the model stops moving, tallying each move's case, what its scroll brings in and its cost.
fn sweep(
    p: &mut Prover,
    (scan, key): (u8, Key),
    way: &str,
    tally: &mut BTreeMap<String, Vec<u32>>,
) -> usize {
    for moved in 0..60 {
        let was = p.at_model().unwrap();
        let cost = p.move_cost(scan);
        let before = p.cases.clone();
        p.press(scan, key);
        p.same_position(way);
        let now = p.at_model().unwrap();
        if now == was {
            assert_eq!(cost, None, "a key that stays draws nothing");
            return moved;
        }
        let cost = cost.expect("a move redraws");
        let case = p
            .cases
            .iter()
            .find(|(k, n)| before.get(*k) != Some(n))
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| {
                panic!(
                    "the move drew a case: {was:?} to {now:?}, {before:?} then {:?}",
                    p.cases
                )
            });
        let row = entering(p, &was, &now).unwrap_or("none");
        tally
            .entry(format!("{way}: {case}, {row}"))
            .or_default()
            .push(cost);
    }
    panic!("the view never stopped moving");
}

pub fn print_costs(what: &str, tally: &BTreeMap<String, Vec<u32>>) {
    for (case, costs) in tally {
        let (lo, hi) = (costs.iter().min().unwrap(), costs.iter().max().unwrap());
        println!(
            "{what} {case}: {} moves, {lo} to {hi} T-states",
            costs.len()
        );
        assert!(*hi < MOVE_CEILING, "{case}: {hi}");
        assert!(*lo > 15_000, "{case}: {lo}");
    }
}

#[test]
fn a_tall_unfolded_goal_scrolls_to_the_by_row_the_subgoals_and_back_with_partial_draws_the_model_rules()
 {
    for wn in [1, 2] {
        let (built, n) = big(62, wn);
        let mut p = Prover::at_quiet(built, n);
        p.press(F1, Key::F1);
        p.same_position("unfolded");
        let g = usize::from(p.w.list.run.byte("PVW_G"));
        assert!(
            g > 6,
            "the unfolded goal is taller than the window: {g} rows"
        );
        let rows = g + 1 + 2;
        let mut tally = BTreeMap::new();
        sweep(&mut p, (UP, Key::Up), "to the top", &mut BTreeMap::new());
        let top = p.at_model().unwrap();
        assert_eq!(
            (top.on_goal, top.scroll),
            (true, 0),
            "on the goal's first row"
        );
        let down = sweep(&mut p, (DOWN, Key::Down), "down", &mut tally);
        let at = p.at_model().unwrap();
        assert_eq!(
            (at.on_goal, at.selected, at.scroll),
            (false, 1, rows - 6),
            "the last row at the bottom"
        );
        let up = sweep(&mut p, (UP, Key::Up), "up", &mut tally);
        let at = p.at_model().unwrap();
        assert_eq!((at.on_goal, at.scroll), (true, 0), "back at the top");
        assert_eq!((down, up), (g - 5 + 2, 1 + 1 + g - 3), "moves down and up");
        println!("tall goal of {g} rows, big(62,{wn}): {tally:?}");
        print_costs(&format!("big(62,{wn})"), &tally);
        let count = |k: &str| tally.get(k).map_or(0, Vec::len);
        let name = |way: &str, case: &str, row: &str| format!("{way}: {case}, {row}");
        assert_eq!(
            count(&name("down", "goal>goal scroll +1", "by row")),
            1,
            "the by row enters once"
        );
        assert_eq!(
            count(&name("down", "goal>goal scroll +1", "goal row")),
            g - 6
        );
        assert_eq!(
            count(&name("down", "goal>sub scroll +1", "subgoal row")),
            1,
            "goal to subgoal with a scroll"
        );
        let second = if wn == 2 {
            "ellipsis row"
        } else {
            "subgoal row"
        };
        assert_eq!(count(&name("down", "sub>sub scroll +1", second)), 1);
        assert_eq!(count(&name("up", "goal>goal scroll -1", "goal row")), g - 3);
        assert_eq!(count(&name("up", "sub>goal, no marker", "none")), 1);
        assert_eq!(count(&name("up", "sub>sub", "none")), 1);
    }
}
