//! The Try screen's keys timed from the key's delivery to the first instruction after the blit that draws the frame,
//! less the interrupt handlers and the acceptance of each: a window with both ends at fixed instructions, which is
//! the same on every run of the same code.

use crate::app::TRY_PAGE;
use crate::handled::{ACCEPTANCE, Handled, run_counting};
use crate::theorem_rig::*;
use crate::try_pending::*;
use crate::try_screen::KIND_TRY;
use mcui::Key;

/// What a window cost, with its handlers and less them and their acceptance, and the far calls from page 4 to the engine's page in it.
#[derive(Clone, Copy, Debug)]
pub struct Exact {
    pub whole: u32,
    pub cost: u32,
    pub calls: u32,
}

fn cost_of(start: u32, end: u32, handled: &Handled) -> u32 {
    end.wrapping_sub(start) - handled.tstates - ACCEPTANCE * handled.taken
}

fn start_counting(w: &mut Walker) -> u32 {
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    w.list.run.far_calls()
}

/// The window of one key that draws one frame.
pub fn exact_key(w: &mut Walker, scan: u8, key: Key) -> Exact {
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
    let end = w.list.run.m().clock();
    assert_eq!(w.list.run.blits(), blits + 1, "one frame was drawn");
    let calls = w.list.run.far_calls() - first;
    w.list.run.run(300_000);
    Exact {
        whole: end.wrapping_sub(entered.clock),
        cost: cost_of(entered.clock, end, &handled),
        calls,
    }
}

/// The window of a key that replays a saved proof, to the end of the blit of the first frame the live frame's phase
/// calls settled, and the window of that frame alone, from the end of the blit before it.
pub fn exact_replay(w: &mut Walker, scan: u8, key: Key) -> (Exact, Exact) {
    let before = w.list.shown();
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap_counting(&mut w.list, scan);
    let first = start_counting(w);
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled = entered.handled;
    let (mut from, mut from_handled, mut from_calls) = (entered.clock, handled, 0);
    for _ in 0..200 {
        assert!(
            run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
            "a blit's end was not reached"
        );
        let (now, calls) = (w.list.run.m().clock(), w.list.run.far_calls() - first);
        let live = live_frame(w);
        let phase = if live[0] == KIND_TRY { live[PHASE] } else { 0 };
        if phase == SETTLED {
            w.list.run.run(300_000);
            let last = Handled {
                taken: handled.taken - from_handled.taken,
                tstates: handled.tstates - from_handled.tstates,
            };
            return (
                Exact {
                    whole: now.wrapping_sub(entered.clock),
                    cost: cost_of(entered.clock, now, &handled),
                    calls,
                },
                Exact {
                    whole: now.wrapping_sub(from),
                    cost: cost_of(from, now, &last),
                    calls: calls - from_calls,
                },
            );
        }
        (from, from_handled, from_calls) = (now, handled, calls);
    }
    panic!("the replay never settled");
}
