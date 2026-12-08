//! What the Candidates view's cursor costs on the reference OS at 6 MHz, from the key's entry to scr_key to the end of the
//! blit, less the interrupt handlers and the acceptance of each: a move inside the page, a scroll by a row and by a page,
//! on a goal of one row and 200 candidates, and the idle call that finds a row inside the window, from its entry to the end
//! of the blit it asks for. Each has an account: the T-states up to the blit's entry (the key's routine and the draw) and
//! the blit's own, and the engine calls, which the cursor makes none of. The design's budget for a move that keeps the
//! first row shown is 4.5 ms (27,000 T-states). Both views miss it by decision: the Hyps view's greatest window is 46,527
//! (try_part_cost::IN_PAGE, handlers included) and the Candidates move inside the page is 45,386 to 45,488 less handlers, which
//! is asserted to be no worse than the Hyps figure. The figures here are printed and pinned within `within` (2% below, 1%
//! above).

use crate::app::TRY_PAGE;
use crate::handled::{Handled, run_counting, step_counting};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_cursor::try_of;
use crate::try_exact::Mark;
use crate::try_part_cost::IN_PAGE as HYPS_IN_PAGE;
use crate::try_pending::*;
use mcui::Key;

/// What the moves measured, less handlers and their acceptance: the key's routine and the draw, then the blit, for the first
/// move inside the page, a scroll by a row (two rows shifted and one drawn) and by a page (the list drawn again).
/// To the blit, 22,722, 84,487 and 182,808, and in it 22,664 and 40,126. They hold the rig's status table, which adds 959,
/// 3,860 and 8,909 to the blit's entry (the key's lookups walk one more entry of the OS's symbol table), and the Z80's 418 for
/// each row a draw states: none inside the page, 1 for the scroll by a row and 4 for the page.
const IN_PAGE: (u32, u32) = (22_722, 22_664);
/// The scroll by a page draws the list again, and the rows it draws are the ones section order puts there: 13,653 more
/// than main's 169,155 to the blit, of which 3,072 are the rows, 8,909 the table and 1,672 the Z80. The scroll by a row
/// draws the fifth row, g3 here and g4 on main (s1 now leads the list and main had it after g5), 24 fewer than main's 80,233
/// because a row's draw follows its text, and 4,254 more with the table's 3,860 and the Z80's 418.
const SCROLL_ROW: (u32, u32) = (84_487, 40_126);
const SCROLL_PAGE: (u32, u32) = (182_808, 40_126);
/// The idle calls that find a row inside the window, from the call's entry to the end of the blit, for the first four rows.
/// The first row of `s1` is the first slice's, which also puts the mark up and draws the title, 34,297 more than main's
/// 158,343; main found it after the slices that skipped the 200 rules of another root. The other three are the calls
/// that find the next rows: 9,648, 9,707 and 9,745 more than main's 140,428, 164,667 and 184,921. The rig's status table
/// adds 4,945, 3,917, 3,955 and 3,993 to the four, the Z80 418 to each (the row's lookup of 338 and ty_status), and the call's
/// reads of the run starts the rest of the last three, 5,313, 5,334 and 5,334.
const ARRIVALS: [u32; 4] = [192_520, 150_076, 174_374, 194_666];

/// A window's account: the T-states to the blit's entry and the blit's, less handlers and their acceptance, and the engine
/// calls.
#[derive(Clone, Copy, Debug)]
pub struct Split {
    pub to_blit: u32,
    pub blit: u32,
    pub calls: u32,
}

impl Split {
    pub fn total(&self) -> u32 {
        self.to_blit + self.blit
    }
}

fn marked(w: &mut Walker, handled: Handled, calls: u32) -> Mark {
    Mark {
        clock: w.list.run.m().clock(),
        handled,
        calls,
    }
}

/// The key `scan` tapped on the settled screen, timed to the blit's entry and to its end, the model not asked: the caller
/// has followed the scan and told the model.
pub fn timed_split(w: &mut Walker, scan: u8) -> Split {
    let entered = tap_counting(&mut w.list, scan);
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let first = w.list.run.far_calls();
    let (blit, arm) = {
        let app = &w.list.run.shell.app;
        (app.label("far_ui_blit"), app.label("app_arm"))
    };
    let mut handled = entered.handled;
    assert!(
        run_counting(w.list.run.m(), blit, 20_000_000, &mut handled),
        "the blit was not reached"
    );
    let calls = w.list.run.far_calls() - first;
    let at_blit = marked(w, handled, calls);
    assert!(
        run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
        "the blit's end was not reached"
    );
    let calls = w.list.run.far_calls() - first;
    let end = marked(w, handled, calls);
    w.list.run.run(300_000);
    let start = Mark::at(entered.clock);
    let (a, b) = (start.to(&at_blit), at_blit.to(&end));
    Split {
        to_blit: a.cost,
        blit: b.cost,
        calls: end.calls,
    }
}

/// The figures of one kind of move, printed.
fn show(what: &str, s: Split) {
    println!(
        "COST {what}: {} T-states ({:.1} ms), {} to the blit and {} in it, {} engine calls",
        s.total(),
        f64::from(s.total()) / 6000.0,
        s.to_blit,
        s.blit,
        s.calls
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_moves_of_the_candidates_view_cost_what_they_print() {
    let mut w = try_of(true, "b1");
    follow_scan(&mut w.list, "the list fills");
    let labels: Vec<String> = w
        .list
        .ui
        .candidates()
        .iter()
        .take(9)
        .map(|c| c.0.to_string())
        .collect();
    assert_eq!(
        labels,
        ["s1", "g0", "g1", "g2", "g3", "g4", "g5", "m001", "m002"],
        "the rows of the list: the run's s1 first, then the bare rules"
    );
    let mut got = Vec::new();
    let mut go = |w: &mut Walker, what: &'static str, scan: u8, key: Key| {
        follow_scan(&mut w.list, "before the key");
        w.list.ui.press(key);
        w.list.log.push(key);
        let s = timed_split(w, scan);
        w.list.run.shell.forget_model();
        show(what, s);
        got.push((what, s));
        crate::try_cursor::cursor(w)
    };
    assert_eq!(go(&mut w, "inside the page", DOWN, Key::Down), (1, 0));
    assert_eq!(go(&mut w, "inside the page", DOWN, Key::Down), (2, 0));
    assert_eq!(go(&mut w, "inside the page", DOWN, Key::Down), (3, 0));
    assert_eq!(go(&mut w, "scroll by a row", DOWN, Key::Down), (4, 1));
    assert_eq!(go(&mut w, "scroll by a page", RIGHT, Key::Right), (8, 5));
    assert_eq!(go(&mut w, "inside the page, back", UP, Key::Up), (7, 5));
    for (what, s) in &got {
        assert_eq!(s.calls, 0, "{what}: the cursor asks the engine nothing");
    }
    let (inside, row, page) = (got[0].1, got[3].1, got[4].1);
    for (what, s, pin) in [
        ("inside the page", inside, IN_PAGE),
        ("scroll by a row", row, SCROLL_ROW),
        ("scroll by a page", page, SCROLL_PAGE),
    ] {
        within(&format!("{what}: to the blit"), s.to_blit, pin.0);
        within(&format!("{what}: the blit"), s.blit, pin.1);
    }
    let worst_inside = got
        .iter()
        .filter(|g| g.0.starts_with("inside"))
        .map(|g| g.1.total())
        .max()
        .unwrap();
    assert!(
        worst_inside > 27_000,
        "a move inside the page meets 27,000: {worst_inside}"
    );
    assert!(
        worst_inside <= HYPS_IN_PAGE,
        "a move inside the page does no worse than the Hyps view's {HYPS_IN_PAGE}: {worst_inside}"
    );
}

/// The idle calls of the scan of `s1` that find a row inside the window, each from its entry to the end of the blit it asks
/// for: found by running to the next call and, when it holds one more row, taking the call again from a snapshot.
#[test]
#[ignore = "needs the reference ROM image"]
fn a_row_that_arrives_in_the_window_costs_what_it_prints() {
    let mut w = try_of(true, "s1");
    let (idle, arm) = {
        let app = &w.list.run.shell.app;
        (app.label("try_idle_far"), app.label("app_arm"))
    };
    let mut windows = Vec::new();
    for _ in 0..2_000 {
        let mut handled = Handled::default();
        if !run_counting(w.list.run.m(), idle, 20_000_000, &mut handled) {
            break;
        }
        let Some((found, false, _)) = scan_state(&mut w.list) else {
            break;
        };
        let (entry, snapshot) = (w.list.run.m().clock(), w.list.run.m().snapshot());
        step_counting(w.list.run.m(), &mut handled);
        let ran = run_counting(w.list.run.m(), idle, 20_000_000, &mut handled);
        let Some((after, ..)) = scan_state(&mut w.list).filter(|_| ran) else {
            break;
        };
        if after > found && found < 4 {
            w.list.run.m().restore(&snapshot);
            let mut taken = Handled::default();
            assert!(
                run_counting(w.list.run.m(), arm, 20_000_000, &mut taken),
                "the blit's end"
            );
            let end = w.list.run.m().clock();
            let e = Mark::at(entry).to(&Mark {
                clock: end,
                handled: taken,
                calls: 0,
            });
            println!(
                "COST a row arrives, the {after}th: {} T-states ({:.1} ms), {} whole, {} interrupts",
                e.cost,
                f64::from(e.cost) / 6000.0,
                e.whole,
                e.interrupts
            );
            windows.push((after, e.cost));
        }
    }
    assert_eq!(
        windows.iter().map(|w| w.0).collect::<Vec<_>>(),
        [1, 2, 3, 4],
        "the hits of s1 that lie in the window of four rows"
    );
    for ((n, cost), pin) in windows.iter().zip(ARRIVALS) {
        within(&format!("the row {n} arrives"), *cost, pin);
    }
}
