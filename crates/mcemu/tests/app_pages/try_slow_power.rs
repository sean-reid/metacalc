//! A pending finish on the slow fixture of try_slow.rs across 2nd+OFF, an auto power down, ON held, 2nd+QUIT and CLEAR, in
//! its first slice and a middle one, and one finish with the workspace below, across and above C000h. The power
//! tests mirror try_wake.rs (a replay's power down: the settled frame, the log's bytes and the variables after leaving equal
//! an undisturbed run's) and try_finish.rs's wake_stub (the finish goes on after the wake to the model's frame); ON mirrors
//! try_interrupt_keys.rs (ON reaches no screen and the work goes on); the placement mirrors try_high.rs. Each body runs on the
//! stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::{
    FINISHING, V_FSTATE, finish_progress, grew, power_wipe, to_settled, work_byte,
};
use crate::try_high::{Where, assert_placed, base_of_block, base_of_table, place};
use crate::try_pending::*;
use crate::try_refused::{Step, before_the_last_in, label_in, log_of_steps_in, number_in};
use crate::try_screen::*;
use crate::try_slow::{built, idle_call, log_of, start_finish};
use crate::try_use::{FRAME_GOAL, appvar, same_log};
use mcui::Key;

#[derive(Clone, Copy, Debug)]
enum Moment {
    First,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    Off,
    Auto,
    On,
}

/// The finish after `moment` idle slices: still pending, and for the middle one cut inside its search with both the visits
/// spent and the assigns made grown.
fn placed_at(w: &mut Walker, moment: Moment) {
    match moment {
        Moment::First => {}
        Moment::Middle => {
            let started = finish_progress(w);
            for _ in 0..3 {
                idle_call(w);
            }
            grew(started, finish_progress(w), "after 3 idle slices");
            let state = work_byte(w, V_FSTATE);
            assert!(state == 1 || state == 2, "in the search, V_FSTATE {state}");
        }
    }
    idle_to_the_entry(w);
    assert_eq!(
        live_frame_of(&mut w.list)[PHASE],
        FINISHING,
        "{moment:?}: still finishing"
    );
}

fn idle_to_the_entry(w: &mut Walker) {
    w.list.run.run_to("try_idle_far", crate::checkrig::WAIT);
}

/// What a run leaves: the settled frame, the log's AppVar, and the variables after leaving.
type Left = (Vec<u8>, Vec<u8>, Vars);

/// The pending finish of `step`, put at `moment`, hit by `event` when there is one, to its end and out by CLEAR.
fn finished(real: bool, step: Step, hit: Option<(Moment, Event)>) -> Left {
    let (mut w, n) = before_the_last_in(built(), real, step);
    let label = label_in(built(), n);
    let want = start_finish(&mut w, &label);
    let mut expect = vec![SETTLED];
    if let Some((moment, event)) = hit {
        placed_at(&mut w, moment);
        let (keys, was) = (w.list.run.scr_keys(), finish_progress(&mut w));
        match event {
            Event::Off => {
                w.list.run.shell.finish_frame();
                w.tap(LETTER);
            }
            Event::Auto => {
                power_wipe(&mut w);
                w.tap(LETTER);
                expect = vec![FINISHING, SETTLED];
            }
            Event::On => {
                w.list.run.m().press_key(mcemu::Machine::KEY_ON);
                w.list.run.run(3_000_000);
                w.list.run.m().release_key(mcemu::Machine::KEY_ON);
                assert_eq!(w.list.run.scr_keys(), keys, "ON reached no screen");
                let (now, phase) = (finish_progress(&mut w), live_frame_of(&mut w.list)[PHASE]);
                println!(
                    "{moment:?}: ON down 3,000,000 T: (visits, assigns) {was:?} then {now:?}, phase {phase}"
                );
                assert!(
                    now.1 > was.1 || phase == SETTLED,
                    "{moment:?}: the finish went on while ON was down: {was:?} then {now:?}, phase {phase}"
                );
            }
        }
    }
    let what = format!("{step:?} {hit:?}");
    let phases = to_settled(&mut w.list, &want, &label, &what);
    println!("{what}: frames {phases:?}");
    assert_eq!(phases, expect, "{what}: the frames after the event");
    assert_eq!(
        w.frame()[FRAME_GOAL],
        0xFF,
        "{what}: no goal, not valid yet"
    );
    assert_eq!(
        log_of(&mut w, n)[11],
        0xFF,
        "{what}: the header says unfinished"
    );
    same_log(&mut w, n, &what);
    let log = log_of(&mut w, n);
    let settled = w.list.run.frame();
    assert!(w.key(CLEAR, Key::Clear));
    assert!(
        appvar(&mut w, "MCWORK").is_none(),
        "{what}: the workspace is gone"
    );
    (settled, log, variables(&mut w))
}

fn a_power_down_or_on_in_a_pending_finish_ends_where_an_undisturbed_one_does(real: bool) {
    for step in [Step::Apply, Step::Use] {
        let calm = finished(real, step, None);
        for moment in [Moment::First, Moment::Middle] {
            for event in [Event::Off, Event::Auto, Event::On] {
                let hit = finished(real, step, Some((moment, event)));
                assert_eq!(hit, calm, "{step:?} {moment:?} {event:?}");
            }
        }
    }
}

#[test]
fn power_in_finish_stub() {
    a_power_down_or_on_in_a_pending_finish_ends_where_an_undisturbed_one_does(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn power_in_finish_real() {
    a_power_down_or_on_in_a_pending_finish_ends_where_an_undisturbed_one_does(true);
}

/// 2nd+QUIT in the pending finish closes the session as CLEAR does: the workspace is gone, the log is the proof before the
/// finish, and on the stub OS the free RAM is what CLEAR leaves.
fn leaving(real: bool, step: Step, moment: Moment, quit: bool) -> (Vec<u8>, u16) {
    let (mut w, n) = before_the_last_in(built(), real, step);
    let label = label_in(built(), n);
    start_finish(&mut w, &label);
    placed_at(&mut w, moment);
    if quit {
        put_away(&mut w.list.run, real);
    } else {
        tap(&mut w.list, CLEAR);
        for _ in 0..400 {
            if w.list.run.top_kind() == KIND_THEOREM {
                break;
            }
            w.list.run.run(50_000);
        }
        w.list.run.run(300_000);
    }
    assert!(
        appvar(&mut w, "MCWORK").is_none(),
        "{step:?} {moment:?}: the workspace is gone"
    );
    let cut = log_of_steps_in(built(), step.theorem(), &step.steps());
    let log = log_of(&mut w, n);
    assert_eq!(
        log[..cut.len()],
        cut[..],
        "{step:?} {moment:?}: the log left"
    );
    (log, variables(&mut w).1)
}

fn a_putaway_in_a_pending_finish_leaves_what_clear_leaves(real: bool) {
    for step in [Step::Apply, Step::Use] {
        for moment in [Moment::First, Moment::Middle] {
            let clear = leaving(real, step, moment, false);
            let quit = leaving(real, step, moment, true);
            assert_eq!(quit.0, clear.0, "{step:?} {moment:?}: the log");
            if !real {
                assert_eq!(quit.1, clear.1, "{step:?} {moment:?}: the free RAM");
            }
        }
    }
}

#[test]
fn quit_in_finish_stub() {
    a_putaway_in_a_pending_finish_leaves_what_clear_leaves(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn quit_in_finish_real() {
    a_putaway_in_a_pending_finish_leaves_what_clear_leaves(true);
}

/// One pending finish with MCWORK's table or block `base` puts below, across or above C000h.
fn long_finish_placed(real: bool, at: (usize, bool), table: Where, block: Where) {
    let step = Step::Apply;
    let n = number_in(built(), step.theorem());
    let mut w = opened(built(), real, n);
    let start = if at.1 {
        base_of_block(&mut w, at.0)
    } else {
        base_of_table(&mut w, at.0)
    };
    let base = place(&mut w, start, None);
    assert!(w.key(F4, Key::F4), "Try draws");
    assert_placed(&mut w, base, table, block);
    let all = step.steps();
    for &(_, label) in &all[..all.len() - 1] {
        crate::try_aply::aply(&mut w, n, label);
    }
    crate::try_aply::cursor_to(&mut w, "axv");
    follow_scan(&mut w.list, "before the last step");
    let label = label_in(built(), n);
    let want = start_finish(&mut w, &label);
    assert_placed(&mut w, base, table, block);
    let phases = to_settled(&mut w.list, &want, &label, "the placed finish");
    assert_eq!(phases.last(), Some(&SETTLED));
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    same_log(&mut w, n, "the placed finish");
    assert!(w.key(CLEAR, Key::Clear));
}

const BANK_C: usize = 0xC000;

#[test]
fn finish_low_stub() {
    long_finish_placed(false, (0x9E20 + 3345, false), Where::Below, Where::Below);
}

#[test]
fn finish_table_across_stub() {
    long_finish_placed(false, (BANK_C - 64, false), Where::Across, Where::Above);
}

#[test]
fn finish_block_across_stub() {
    long_finish_placed(false, (BANK_C - 432, true), Where::Below, Where::Across);
}

#[test]
fn finish_above_stub() {
    long_finish_placed(false, (BANK_C, false), Where::Above, Where::Above);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn finish_low_real() {
    long_finish_placed(true, (0x9E20 + 3345, false), Where::Below, Where::Below);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn finish_table_across_real() {
    long_finish_placed(true, (BANK_C - 64, false), Where::Across, Where::Above);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn finish_block_across_real() {
    long_finish_placed(true, (BANK_C - 432, true), Where::Below, Where::Across);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn finish_above_real() {
    long_finish_placed(true, (BANK_C, false), Where::Above, Where::Above);
}
