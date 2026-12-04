//! The Try screen's keys timed from the key's delivery to the first instruction after the blit that draws the frame,
//! less the interrupt handlers and the acceptance of each: a window with both ends at fixed instructions, which is
//! the same on every run of the same code.

use crate::app::TRY_PAGE;
use crate::handled::{ACCEPTANCE, Handled, run_counting};
use crate::theorem_rig::*;
use crate::try_pending::*;
use crate::try_screen::KIND_TRY;
use mcui::Key;

/// What a window cost, with its handlers and less them and their acceptance, the far calls from page 4 to the engine's page
/// in it and the interrupts taken in it.
#[derive(Clone, Copy, Debug)]
pub struct Exact {
    pub whole: u32,
    pub cost: u32,
    pub calls: u32,
    pub interrupts: u32,
}

/// A point of a run: the clock, the handlers run and the far calls counted since the key's delivery.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub clock: u32,
    pub handled: Handled,
    pub calls: u32,
}

impl Mark {
    /// The key's delivery.
    pub fn at(clock: u32) -> Mark {
        Mark {
            clock,
            handled: Handled::default(),
            calls: 0,
        }
    }

    /// The window from here to `end`, less the handlers and the acceptance of each interrupt taken in it.
    pub fn to(&self, end: &Mark) -> Exact {
        let taken = end.handled.taken - self.handled.taken;
        let handlers = end.handled.tstates - self.handled.tstates;
        let whole = end.clock.wrapping_sub(self.clock);
        Exact {
            whole,
            cost: whole - handlers - ACCEPTANCE * taken,
            calls: end.calls - self.calls,
            interrupts: taken,
        }
    }
}

/// Starts counting the far calls and returns the count so far.
pub fn start_counting(w: &mut Walker) -> u32 {
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    w.list.run.far_calls()
}

/// The window of one key that draws one frame.
pub fn exact_key(w: &mut Walker, scan: u8, key: Key) -> Exact {
    follow_scan(&mut w.list, "before the key");
    let (before, blits) = (w.list.shown(), w.list.run.blits());
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap_counting(&mut w.list, scan);
    let first = start_counting(w);
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled = entered.handled;
    assert!(
        run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
        "the blit's end was not reached"
    );
    let end = Mark {
        clock: w.list.run.m().clock(),
        handled,
        calls: w.list.run.far_calls() - first,
    };
    assert_eq!(w.list.run.blits(), blits + 1, "one frame was drawn");
    w.list.run.run(300_000);
    Mark::at(entered.clock).to(&end)
}

/// The window of a key that replays a saved proof, to the end of the blit of the first frame the live frame's phase
/// calls settled, and the window of that frame alone, from the end of the blit before it.
pub fn exact_replay(w: &mut Walker, scan: u8, key: Key) -> (Exact, Exact) {
    follow_scan(&mut w.list, "before the key");
    let before = w.list.shown();
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap_counting(&mut w.list, scan);
    let first = start_counting(w);
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled = entered.handled;
    let (entry, mut from) = (Mark::at(entered.clock), Mark::at(entered.clock));
    for _ in 0..200 {
        assert!(
            run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
            "a blit's end was not reached"
        );
        let now = Mark {
            clock: w.list.run.m().clock(),
            handled,
            calls: w.list.run.far_calls() - first,
        };
        let live = live_frame(w);
        let phase = if live[0] == KIND_TRY { live[PHASE] } else { 0 };
        if phase == SETTLED {
            w.list.run.run(300_000);
            return (entry.to(&now), from.to(&now));
        }
        from = now;
    }
    panic!("the replay never settled");
}
