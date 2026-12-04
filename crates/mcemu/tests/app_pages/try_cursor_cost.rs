//! What the Candidates view's cursor costs on the reference OS at 6 MHz, from the key's entry to scr_key to the end of the
//! blit, less the interrupt handlers and the acceptance of each: a move inside the page, a scroll by a row and by a page,
//! on a goal of one row and 200 candidates, and the idle call that finds a row inside the window, from its entry to the end
//! of the blit it asks for. Each has an account: the T-states up to the blit's entry (the key's routine and the draw) and
//! the blit's own, and the engine calls, which the cursor makes none of. The design's budget for a move that keeps the
//! first row shown is 4.5 ms (27,000 T-states), which the Hyps view misses by decision at about 45,300; the figures here are
//! printed and pinned within `within` (2% below, 1% above).

use crate::app::TRY_PAGE;
use crate::handled::{Handled, run_counting, step_counting};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_cursor::try_of;
use crate::try_exact::Mark;
use crate::try_pending::*;
use mcui::Key;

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

/// The key `scan` tapped on the settled screen, timed to the blit's entry and to its end, the model not asked.
pub fn timed_split(w: &mut Walker, scan: u8) -> Split {
    follow_scan(&mut w.list, "before the key");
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
    let mut got = Vec::new();
    let mut go = |w: &mut Walker, what: &'static str, scan: u8, key: Key| {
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
    assert_eq!(go(&mut w, "scroll back by a row", UP, Key::Up), (7, 5));
    for (what, s) in &got {
        assert_eq!(s.calls, 0, "{what}: the cursor asks the engine nothing");
    }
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
        assert!(
            run_counting(w.list.run.m(), idle, 20_000_000, &mut handled),
            "an idle call"
        );
        let Some((found, false, _)) = scan_state(&mut w.list) else {
            break;
        };
        let (entry, snapshot) = (w.list.run.m().clock(), w.list.run.m().snapshot());
        step_counting(w.list.run.m(), &mut handled);
        assert!(
            run_counting(w.list.run.m(), idle, 20_000_000, &mut handled),
            "the next idle call"
        );
        let Some((after, ..)) = scan_state(&mut w.list) else {
            break;
        };
        if after > found {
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
        [1, 2, 3, 4, 5, 6],
        "every hit of s1"
    );
}
