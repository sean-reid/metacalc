//! The edges of a replay on the proving screen: the limit of 16 saved proofs against a theorem that has one, and an auto
//! power down that lands inside a replay, before or after the busy mark. Each body runs on the stub OS and, ignored, on
//! the reference OS.

use crate::checkrig::WAIT;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use crate::ui_support::same_frame;
use mcui::{Key, SavedProof};

/// How many AppVars of the session's logs there are, and whether the workspace is.
fn counts(w: &mut Walker) -> (usize, bool) {
    let names = names(w);
    let logs = names.iter().filter(|n| n.starts_with(b"MP")).count();
    (logs, names.iter().any(|n| n.as_slice() == b"MCWORK"))
}

fn saved_proofs(real: bool, kept_proofs: usize, theorem: usize) -> Walker {
    let h = header();
    let mut w = opened(built(), real, number(&format!("k{theorem}")));
    for k in 0..kept_proofs {
        let bytes = saved(&h, number(&format!("k{k}")), 0xFF, &[(0x80, 0x4000)]);
        plant(&mut w, &log_name(number(&format!("k{k}"))), &bytes);
        w.list
            .ui
            .restore_proof(SavedProof { library: 0, bytes })
            .expect("the model holds it");
    }
    w
}

fn the_limit_applies_to_new_proofs_only(real: bool) {
    let mut w = saved_proofs(real, 16, 0);
    assert_eq!(counts(&mut w), (16, false), "sixteen logs, no workspace");
    let frames = try_settled(&mut w, "a theorem with a saved proof opens at 16");
    assert!(frames.len() >= 2, "it replays");
    assert_eq!(counts(&mut w), (16, true), "no log made, the workspace is");
    assert!(w.key(CLEAR, Key::Clear));
    assert_eq!(counts(&mut w), (16, false));

    let mut w = saved_proofs(real, 16, 16);
    let before = variables(&mut w);
    assert_eq!(counts(&mut w), (16, false));
    assert!(w.key(F4, Key::F4), "the model's notice is drawn");
    assert_eq!(w.frame()[PHASE], 4, "the screen's own notice");
    assert_eq!(counts(&mut w), (16, false), "nothing was made");
    same_vars("the refused 17th", &variables(&mut w), &before);
    assert!(w.key(CLEAR, Key::Clear));

    let mut w = saved_proofs(real, 15, 16);
    assert_eq!(counts(&mut w), (15, false));
    let frames = try_settled(&mut w, "a theorem with none opens at 15");
    assert_eq!(frames.len(), 1, "no replay");
    assert_eq!(counts(&mut w), (16, true), "its log and the workspace");
    assert!(w.key(CLEAR, Key::Clear));
    assert_eq!(counts(&mut w), (15, false), "no step, no log");
}

#[test]
fn limit_with_a_proof_stub() {
    the_limit_applies_to_new_proofs_only(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn limit_with_a_proof_real() {
    the_limit_applies_to_new_proofs_only(true);
}

/// What an auto power down does to the app's RAM, at the point the machine stands: the LCD's pixels land over
/// saveSScreen. The wake is the next key, which the replay drops.
fn power_wipe(w: &mut Walker) {
    let shell = &mut w.list.run.shell;
    shell.finish_frame();
    let pixels = shell.lcd_bytes();
    shell.expect_refresh();
    shell.app.poke(SAVE_SCREEN, &pixels);
}

/// A replay of `steps` steps of the chain, with a power down after `down` idle calls when `Some`: the settled frame,
/// the log's AppVar and the variables after leaving.
fn replay(real: bool, steps: usize, marked: bool, down: Option<usize>) -> (Vec<u8>, Vec<u8>, Vars) {
    let (mut w, n, bytes) = kept(real, "nv", steps as u8, &chain(steps));
    let before = variables(&mut w);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let pending = crate::try_pending::next_try_blit(&mut w.list);
    same_frame("pending", &pending, &pending_frame(n, false));
    let phases = match down {
        None => settled_phases(&mut w, &want, "undisturbed").1,
        Some(slices) => {
            if marked {
                let mark = crate::try_pending::next_try_blit(&mut w.list);
                same_frame("the mark", &mark, &pending_frame(n, true));
            }
            for _ in 0..slices {
                w.list.run.run_to("try_idle_far", WAIT);
                w.list.run.m().resume(1);
            }
            w.list.run.run_to("try_idle_far", WAIT);
            let here = live_frame(&mut w)[PHASE];
            assert_eq!(
                here,
                if marked { MARKED } else { REPLAYING },
                "a replay is under way"
            );
            power_wipe(&mut w);
            w.tap(LETTER);
            let (_, phases) = settled_phases(&mut w, &want, "after the power down");
            println!("{steps} steps, mark {marked}, down after {slices}: {phases:?}");
            assert!(
                phases.len() >= 2 && phases[0] == here,
                "the wake drew the pending frame of the replay under way: {phases:?}"
            );
            phases
        }
    };
    assert_eq!(phases.last(), Some(&SETTLED));
    let (_, held) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(held[..bytes.len()], bytes[..], "the log's bytes");
    let settled = w.list.run.frame();
    same_log(&mut w, n, "after the replay");
    assert!(w.key(CLEAR, Key::Clear));
    let after = variables(&mut w);
    same_vars("after leaving", &after, &before);
    (settled, held, after)
}

fn a_power_down_in_a_replay_ends_where_an_undisturbed_one_does(real: bool) {
    let long = longest();
    let under = crate::try_mark::line_steps(real) - 1;
    assert!(under > 2, "a replay of several steps has no mark: {under}");
    for (steps, marked, down) in [
        (under, false, 0),
        (under, false, 2),
        (long, true, 0),
        (long, true, 9),
    ] {
        let calm = replay(real, steps, marked, None);
        let hit = replay(real, steps, marked, Some(down));
        assert_eq!(
            hit, calm,
            "{steps} steps, mark {marked}, down after {down} calls"
        );
    }
}

#[test]
fn power_in_replay_stub() {
    a_power_down_in_a_replay_ends_where_an_undisturbed_one_does(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn power_in_replay_real() {
    a_power_down_in_a_replay_ends_where_an_undisturbed_one_does(true);
}
