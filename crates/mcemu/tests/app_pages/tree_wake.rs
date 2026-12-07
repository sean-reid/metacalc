//! The Tree view across a power down and across a visit: a power down where the machine stands with rows still waiting, with the
//! view settled and with the list still filling, 2nd+QUIT in each of those states, and the view after a saved proof is replayed,
//! with the goal Go chose. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::frame_rig::set_forced_draw;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_arrows::open_partway;
use crate::tree_keys::scanning_tree;
use crate::tree_rig::*;
use crate::try_goals::{opened_with, steps};
use crate::try_pending::{live_frame_of, scan_state, settled_phases_of};
use crate::try_screen::*;
use crate::try_tree::{both, standings};
use crate::try_tree_go::{go_from, seven_rows};
use crate::try_use::{FRAME_GOAL, appvar, log_name, model_bytes, same_log};
use crate::ui_support::same_frame;
use mcui::Key;

/// The cursor and the first row shown in the live frame.
fn place(w: &mut Walker) -> (u8, u8) {
    let live = live_frame_of(&mut w.list);
    (live[AT], live[TOP])
}

/// A power down with the machine at rest (`rest`), or where it stands, as try_interrupt_keys.rs leaves one: the frame under way finished and the LCD's pixels
/// over saveSScreen as an auto power down leaves them, then a letter that wakes the screen. The frames between the key and the
/// settled view are the app's idle frames, which the model does not define; the settled view is compared: the frame is the model's
/// whole one, no row waits, the scan has ended, and the cursor and first row shown are where they were.
#[track_caller]
fn power_down_and_wake(w: &mut Walker, what: &str, rest: bool) {
    let was = place(w);
    let shell = &mut w.list.run.shell;
    if rest {
        shell.power_down();
    } else {
        shell.finish_frame();
        let pixels = shell.lcd_bytes();
        shell.app.poke(SAVE_SCREEN, &pixels);
    }
    pause(w);
    tap(&mut w.list, LETTER);
    w.list.ui.press(Key::Letter('A'));
    w.list.log.push(Key::Letter('A'));
    w.list.run.shell.forget_model();
    for n in 0.. {
        assert!(n < 3_000, "{what}: the view does not settle");
        w.list.run.reach_blit();
        w.list.run.shell.expect_idle_frame();
        w.list.run.pass_blit();
        let live = live_frame_of(&mut w.list);
        let scan = scan_state(&mut w.list).expect("a settled Try screen");
        if live[BITS] == 0 && scan.1 {
            break;
        }
    }
    w.list.run.run(300_000);
    w.list.ui.set_filling(None);
    let (got, want) = (w.list.run.frame(), w.list.shown());
    same_frame(&format!("{what}: settled"), &got, &want);
    assert_eq!(place(w), was, "{what}: the cursor and the first row");
}

/// The view with four of its six formulas still to draw, powered down and woken: every row's formula comes, the scan ends and the
/// settled frame is the model's with the cursor where it was.
fn power_down_with_rows_waiting(real: bool) {
    let _plain = set_forced_draw(false);
    let (mut w, _) = opened_with(real, "t0", &steps(&[("r6", 15)]));
    let part = open_partway(&mut w, "rows waiting", 2);
    assert_eq!(part.partial(), 2);
    assert_eq!(
        live_frame_of(&mut w.list)[BITS].count_ones(),
        4,
        "four rows wait"
    );
    power_down_and_wake(&mut w, "the wake with rows waiting", false);
}

/// The view settled with the cursor away from where it opened, and the same with the list still filling under it.
fn power_down_settled(real: bool) {
    let _plain = set_forced_draw(false);
    let (mut w, _) = opened_with(real, "t0", &steps(&[("r6", 15)]));
    open_tree(&mut w, "the chain");
    cursor_on(&mut w, 4, "the cursor on row 4");
    assert_eq!(place(&mut w), (4, 4), "the cursor and the first row");
    tree_scan(&mut w.list, "settled");
    w.list.run.run(600_000);
    power_down_and_wake(&mut w, "the wake of the settled view", true);

    let (mut w, _, _) = scanning_tree(real, 1);
    power_down_and_wake(&mut w, "the wake with the list filling", false);
    assert!(w.key(CLEAR, Key::Clear), "CLEAR draws Candidates");
    crate::try_pending::follow_scan(&mut w.list, "the list ends");
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
}

both!(
    waiting_stub, waiting_real, power_down_with_rows_waiting;
    settled_stub, settled_real, power_down_settled;
);

/// 2nd+QUIT with the view up, which the OS does by the two exit vectors 2nd+OFF runs too: the workspace is gone and the log is cut to
/// the model's saved proof, whether the rows were all drawn, some still waited or the list was filling when the keys went down.
fn leaving_with_the_view_up(real: bool) {
    let _plain = set_forced_draw(false);
    for state in ["settled", "rows waiting", "list filling"] {
        let what = format!("2nd+QUIT, {state}");
        let (mut w, n) = match state {
            "list filling" => {
                let (w, n, _) = scanning_tree(real, 1);
                (w, n)
            }
            _ => {
                let (mut w, n) = seven_rows(real);
                if state == "settled" {
                    open_tree(&mut w, &what);
                } else {
                    open_partway(&mut w, &what, 2);
                }
                (w, n)
            }
        };
        same_log(&mut w, n, &what);
        let want = model_bytes(&w).expect("the model keeps the proof");
        assert!(
            appvar(&mut w, "MCWORK").is_some(),
            "{what}: the workspace is there"
        );
        put_away(&mut w.list.run, real);
        assert!(
            appvar(&mut w, "MCWORK").is_none(),
            "{what}: the workspace is gone"
        );
        let (_, log) = appvar(&mut w, &log_name(n)).expect("the log stays");
        assert_eq!(
            log, want,
            "{what}: the log is cut to the model's saved proof"
        );
    }
}

both!(quit_stub, quit_real, leaving_with_the_view_up);

/// A proof of seven rows with Go taken to the goal of row 3, left by CLEAR and replayed by Try: the view opens on the goal Go chose,
/// with the tree the model has, and the frames of the replay and of the view are the model's.
fn the_view_after_a_replay(real: bool) {
    let _plain = set_forced_draw(false);
    let (mut w, n) = seven_rows(real);
    open_tree(&mut w, "the proof");
    let before = standings(&w);
    assert_eq!(before.len(), 7);
    assert!(w.key(CLEAR, Key::Clear));
    go_from(&mut w, n, 3, "Go to row 3");
    let chosen = live_frame_of(&mut w.list)[FRAME_GOAL];
    assert_ne!(chosen, 0xFF, "a goal is on screen");
    assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves Try");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
    assert!(appvar(&mut w, "MCWORK").is_none(), "the workspace is gone");
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log stays");
    assert_eq!(log[11], chosen, "the log holds the goal Go chose");
    assert_eq!(
        Some(log),
        model_bytes(&w),
        "the log is the model's saved form"
    );
    let lib = lib_of(w.built);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let (frames, _) = settled_phases_of(&mut w, &want, "Try on the saved proof", &|k| {
        lib.label(k).to_string()
    });
    assert!(frames.len() > 1, "a saved proof is replayed");
    assert_eq!(
        live_frame_of(&mut w.list)[FRAME_GOAL],
        chosen,
        "the replay lands on the goal Go chose"
    );
    let fill = open_tree(&mut w, "the view after the replay");
    assert_eq!(standings(&w), before, "the tree is the one that was left");
    assert_eq!(
        fill.outline.at, 3,
        "the cursor is on the row of the goal Go chose"
    );
    assert_eq!(
        fill.outline.top,
        Outline::opening_top(3),
        "the first row shown"
    );
    assert_eq!(usize::from(live_frame_of(&mut w.list)[AT]), 3);
    assert!(w.key(CLEAR, Key::Clear));
    same_log(&mut w, n, "after the view");
}

both!(replay_stub, replay_real, the_view_after_a_replay);
