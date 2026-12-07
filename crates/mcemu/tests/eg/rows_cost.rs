use crate::oracle::Both;
use crate::rig::*;
use crate::rows_deep::{grow, shapes};

/// A tree of `n` goals grown breadth first, each step on the first open goal: `m2` until the goals left to make are
/// 3 or fewer, then the one assertion that makes them. Its leaves are closed with `zero` when `closed`.
fn grown(b: &mut Both, n: usize, closed: bool) {
    loop {
        let have = usize::from(b.eg.var("V_NGOAL"));
        let label = match n - have {
            0 => break,
            1 => "m1",
            3 => "m3",
            _ => "m2",
        };
        let goal = (0..have as u32)
            .find(|&g| b.trial.session().is_open(g))
            .expect("a goal is open");
        grow(b, label, goal, &format!("{n} goals, {have} made"));
    }
    assert_eq!(usize::from(b.eg.var("V_NGOAL")), n);
    if closed {
        while let Some(goal) = (0..n as u32).find(|&g| b.trial.session().is_open(g)) {
            grow(b, "zero", goal, &format!("{n} goals, closing {goal}"));
        }
    }
}

/// T-states of eg_row and eg_row_of on the first, a middle and the last row of trees of 4, 13, 51 and 96 goals, each
/// with every leaf open and with every leaf closed, where the first row is the dearest because its subtree has no open goal to stop at.
type Cost = (usize, bool, [(u32, u32); 3]);

fn costs() -> Vec<Cost> {
    let l = shapes();
    let mut out = Vec::new();
    for n in [4, 13, 51, 96] {
        for closed in [false, true] {
            let got = crate::caps::run(&l, "t", WS_BELOW, |b| {
                grown(b, n, closed);
                let outline = mcui::outline(b.trial.session());
                let mut rows = [(0, 0); 3];
                for (slot, row) in [0, n / 2, n - 1].into_iter().enumerate() {
                    let goal = outline[row].0 as u8;
                    let (status, by_row) = b.eg.row(row as u8);
                    assert_eq!(status, OK);
                    let (status, by_goal) = b.eg.row_of(goal);
                    assert_eq!(status, OK);
                    rows[slot] = (by_row.tstates, by_goal.tstates);
                }
                rows
            });
            out.push((n, closed, got));
        }
    }
    out
}

/// A measured figure inside 2 percent of the pinned one.
fn pinned(what: &str, got: u32, want: u32) {
    let (g, w) = (u64::from(got) * 100, u64::from(want) * 100);
    assert!(
        g >= w * 98 / 100 && g <= w * 102 / 100,
        "{what}: {got} against {want}"
    );
}

/// eg_row and eg_row_of, for the first, a middle and the last row, by goals and by whether the leaves are closed.
const COSTS: [Cost; 8] = [
    (4, false, [(2447, 2423), (2991, 2967), (3703, 3679)]),
    (4, true, [(4081, 4057), (3039, 3015), (3751, 3727)]),
    (13, false, [(3783, 3759), (5759, 5735), (9951, 9927)]),
    (13, true, [(10293, 10269), (5807, 5783), (9999, 9975)]),
    (51, false, [(5119, 5095), (20395, 20371), (36247, 36223)]),
    (51, true, [(36437, 36413), (23445, 23421), (36295, 36271)]),
    (96, false, [(5787, 5763), (34823, 34799), (67367, 67343)]),
    (96, true, [(67377, 67353), (34871, 34847), (67415, 67391)]),
];

/// A walk to the last row of 96 goals is under 12 ms at 6 MHz.
const TWELVE_MS: u32 = 72_000;

#[test]
fn what_a_row_and_a_goal_cost_on_trees_of_4_13_51_and_96_goals() {
    let got = costs();
    for (n, closed, rows) in &got {
        println!(
            "COST {n} goals, leaves {}: first, middle, last row, (eg_row, eg_row_of) {rows:?}",
            if *closed { "closed" } else { "open" }
        );
    }
    assert_eq!(got.len(), COSTS.len());
    for ((n, closed, rows), want) in got.iter().zip(COSTS) {
        assert_eq!((*n, *closed), (want.0, want.1));
        for (i, (&(by_row, by_goal), &(want_row, want_goal))) in
            rows.iter().zip(&want.2).enumerate()
        {
            let at = ["first", "middle", "last"][i];
            pinned(
                &format!("{n} goals closed {closed}: eg_row, {at} row"),
                by_row,
                want_row,
            );
            pinned(
                &format!("{n} goals closed {closed}: eg_row_of, {at} row"),
                by_goal,
                want_goal,
            );
        }
        for &(by_row, by_goal) in rows {
            assert!(
                by_row < TWELVE_MS && by_goal < TWELVE_MS,
                "{n} goals: {by_row} and {by_goal} T-states"
            );
        }
    }
    let worst = got
        .iter()
        .flat_map(|c| c.2)
        .flat_map(|r| [r.0, r.1])
        .max()
        .unwrap();
    println!(
        "COST the dearest call is {worst} T-states, {:.1} ms at 6 MHz",
        f64::from(worst) / 6000.0
    );
}
