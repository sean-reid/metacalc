//! The Tree view across a power down and a replay: a power down with the view settled, and with rows or the list's fill pending
//! behind a tapped 2nd or ALPHA, which is how the OS reaches an auto power down with work pending, 2nd+QUIT in each of those
//! states, and the view after a saved proof is replayed, with the goal Go chose. Each body runs on the stub OS and, ignored, on the
//! reference OS, where the power down is the OS's own timer.

use crate::frame_rig::set_forced_draw;
use crate::list_find_rig::ALPHA;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_arrows::open_partway;
use crate::tree_keys::scanning_tree;
use crate::tree_rig::*;
use crate::tree_wake_check::*;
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

/// How the power down comes. The OS fires it only inside `_GetKey`, where no idle slice runs: with the screen at rest, or with
/// 2nd or ALPHA tapped while work is pending, which sends the shell to the key wait and leaves the work waiting for the key after.
#[derive(Clone, Copy)]
enum Down {
    Rest,
    Chord(u8),
}

const CHORDS: [u8; 2] = [SECOND, ALPHA];

/// The key codes scr_key gets for the letter that wakes the screen and for a second letter after it. With nothing latched a
/// letter is the screen's letter key, 0Ch. The reference OS takes 2nd's latch into the wake's letter, which is 0Ch as well, and
/// keeps ALPHA's, so that letter reaches the screen as an upper case code the shell does not map, 00h; the stub gives 00h for
/// both chords. The latch is spent on the wake's letter, so the second letter is 0Ch after any of them.
fn codes(real: bool, down: Down) -> (u8, u8) {
    match down {
        Down::Chord(scan) if scan == SECOND && real => (0x0C, 0x0C),
        Down::Chord(_) => (0x00, 0x0C),
        Down::Rest => (0x0C, 0x0C),
    }
}

/// Bit 4 of port 3 reads set while the reference OS is powered down.
fn asleep(w: &mut Walker) -> bool {
    w.list.run.m().in_port(3) & 0x10 != 0
}

/// What is still to do on the screen: the frame's bits of rows waiting and the scan's state.
fn pending(w: &mut Walker) -> (u8, Option<(u8, bool, bool)>) {
    (live_frame_of(&mut w.list)[BITS], scan_state(&mut w.list))
}

/// 2nd or ALPHA tapped with the key down for 1,800,000 T, as a hand does: the work stops where it is.
#[track_caller]
fn tap_chord(w: &mut Walker, scan: u8, what: &str) {
    let (bits, scanning) = pending(w);
    assert!(
        bits != 0 || scanning.is_some_and(|s| !s.1),
        "{what}: work is pending"
    );
    let keys = w.list.run.scr_keys();
    w.list.run.m().press_key(scan);
    w.list.run.run(1_800_000);
    w.list.run.m().release_key(scan);
    w.list.run.run(900_000);
    assert_eq!(
        w.list.run.scr_keys(),
        keys,
        "{what}: the chord reached no screen"
    );
    assert_eq!(
        pending(w),
        (bits, scanning),
        "{what}: the work waits for the next key"
    );
}

/// The reference OS's own timer, run to its power down in steps of 5 s: the work pending when it fires is what was pending when
/// the chord was tapped, and the time it took is the OS's.
#[track_caller]
fn timer_power_down(w: &mut Walker, what: &str) {
    let held = pending(w);
    let mut seconds = 0;
    while !asleep(w) {
        assert!(seconds < 400, "{what}: no power down in {seconds} s");
        w.list.run.run(30_000_000);
        seconds += 5;
    }
    println!("{what}: the OS powered down {seconds} s after the last key");
    assert!(
        (270..=285).contains(&seconds),
        "{what}: {seconds} s, 275 measured"
    );
    assert_eq!(pending(w), held, "{what}: the work was still pending");
}

/// ON wakes the OS, which returns to the key wait.
#[track_caller]
fn wake_by_on(w: &mut Walker, what: &str) {
    w.list.run.m().press_key(mcemu::Machine::KEY_ON);
    w.list.run.run(600_000);
    w.list.run.m().release_key(mcemu::Machine::KEY_ON);
    w.list.run.run(4_000_000);
    assert!(!asleep(w), "{what}: ON woke the OS");
}

/// A power down and the letter that wakes the screen. On the stub the power down is the LCD's pixels over saveSScreen as the OS
/// leaves them, with the machine at rest or in the key wait the chord left it in; on the reference OS it is the OS's own timer, then ON, then a key
/// whose code the latch may change, so it is pressed by hand and the screen must have taken it. The frames between the key and the
/// settled view are the app's idle frames, which the model does not define; the settled view is compared: the frame is the model's
/// whole one, no row waits, the scan has ended, and the cursor and first row shown are where they were. `codes` are the key codes
/// scr_key gets for the wake's letter and for a second letter after it, which the latch the chord left decides.
#[track_caller]
fn power_down_and_wake(w: &mut Walker, what: &str, real: bool, down: Down, codes: (u8, u8)) {
    let was = place(w);
    if let Down::Chord(scan) = down {
        tap_chord(w, scan, what);
    }
    let keys = w.list.run.scr_keys();
    w.list.run.shell.finish_frame();
    assert!(
        armed(w),
        "{what}: the sentinel is armed before the power down"
    );
    let blocks = snapshot(w);
    let mut pixels = lcd_packed(w);
    if real {
        timer_power_down(w, what);
        pixels = lcd_packed(w);
        wake_by_on(w, what);
    } else {
        let filled = light_blanks(&blocks, &mut pixels);
        println!("{what}: the screen is blank under {filled:?}, patterned");
        w.list.run.shell.app.poke(SAVE_SCREEN, &pixels);
    }
    assert_wiped(w, what, &blocks, &pixels, !real);
    let blits = w.list.run.blits();
    w.list.run.press(LETTER);
    let refreshes = run_counting_refresh(w, "scr_key", 60_000_000);
    let code = w.list.run.m().regs().af >> 8;
    println!("{what}: the key reached the screen as code {code:02X}, after {refreshes} refreshes");
    assert_eq!(refreshes, 1, "{what}: the refresh ran once before the key");
    assert_eq!(w.list.run.blits(), blits, "{what}: no frame before the key");
    assert_eq!(code, u16::from(codes.0), "{what}: the wake key's code");
    w.list.run.release(LETTER);
    w.list.run.m().resume(1);
    let again = run_counting_refresh(w, "far_ui_blit", 60_000_000);
    assert_eq!(again, 0, "{what}: no second refresh");
    w.list.run.shell.expect_refresh();
    w.list.run.pass_blit();
    assert_eq!(
        run_counting_refresh(w, "app_idle", 60_000_000),
        0,
        "{what}: no refresh in the frame"
    );
    assert_eq!(w.list.run.blits(), blits + 1, "{what}: one frame");
    assert_restored(w, what, &blocks);
    let first = w.list.run.frame();
    lcd_holds(w, &format!("{what}: first frame"), &first);
    w.list.run.run(6_000_000);
    assert_eq!(
        w.list.run.scr_keys(),
        keys + 1,
        "{what}: the screen took the key"
    );
    if codes.0 == 0x0C {
        w.list.ui.press(Key::Letter('A'));
        w.list.log.push(Key::Letter('A'));
    }
    settle(w, what);
    assert_eq!(place(w), was, "{what}: the cursor and the first row");

    let keys = w.list.run.scr_keys();
    w.list.run.press(LETTER);
    let refreshes = run_counting_refresh(w, "scr_key", 60_000_000);
    let code = w.list.run.m().regs().af >> 8;
    println!("{what}: the second key reached the screen as code {code:02X}");
    assert_eq!(refreshes, 0, "{what}: the second key refreshed nothing");
    assert_eq!(code, u16::from(codes.1), "{what}: the second key's code");
    w.list.run.release(LETTER);
    w.list.run.m().resume(1);
    w.list.run.run(6_000_000);
    assert_eq!(w.list.run.scr_keys(), keys + 1, "{what}: the second key");
    if codes.1 == 0x0C {
        w.list.ui.press(Key::Letter('A'));
        w.list.log.push(Key::Letter('A'));
    }
    settle(w, what);
    assert_eq!(place(w), was, "{what}: the cursor and the first row, again");
}

/// The frames of the idle calls to the settled view, with no refresh among them, then the settled frame against the model's
/// and against the LCD's memory.
#[track_caller]
fn settle(w: &mut Walker, what: &str) {
    w.list.run.shell.forget_model();
    for n in 0.. {
        assert!(n < 3_000, "{what}: the view does not settle");
        let (bits, scan) = pending(w);
        if bits == 0 && scan.is_some_and(|s| s.1) {
            break;
        }
        assert_eq!(
            run_counting_refresh(w, "far_ui_blit", 60_000_000),
            0,
            "{what}: no refresh while it settles"
        );
        w.list.run.shell.expect_idle_frame();
        w.list.run.pass_blit();
    }
    w.list.run.run(300_000);
    w.list.ui.set_filling(None);
    let (got, want) = (w.list.run.frame(), w.list.shown());
    same_frame(&format!("{what}: settled"), &got, &want);
    lcd_holds(w, &format!("{what}: settled"), &want);
}

/// The view with four of its six formulas still to draw, a chord tapped and the OS powered down with the rows waiting, then woken:
/// every row's formula comes, the scan ends and the settled frame is the model's with the cursor where it was.
fn power_down_with_rows_waiting(real: bool) {
    let _plain = set_forced_draw(false);
    for scan in CHORDS {
        let (mut w, _) = opened_with(real, "t0", &steps(&[("r6", 15)]));
        let part = open_partway(&mut w, "rows waiting", 2);
        assert_eq!(part.partial(), 2);
        assert_eq!(
            live_frame_of(&mut w.list)[BITS],
            0b11_1100,
            "rows 2 to 5 wait"
        );
        power_down_and_wake(
            &mut w,
            "the wake with rows waiting",
            real,
            Down::Chord(scan),
            codes(real, Down::Chord(scan)),
        );
        power_down_and_wake(
            &mut w,
            "the second wake with rows waiting",
            real,
            Down::Rest,
            codes(real, Down::Rest),
        );
    }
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
    power_down_and_wake(
        &mut w,
        "the wake of the settled view",
        real,
        Down::Rest,
        codes(real, Down::Rest),
    );
    power_down_and_wake(
        &mut w,
        "the second wake of the settled view",
        real,
        Down::Rest,
        codes(real, Down::Rest),
    );

    for scan in CHORDS {
        let (mut w, _, _) = scanning_tree(real, 1);
        power_down_and_wake(
            &mut w,
            "the wake with the list filling",
            real,
            Down::Chord(scan),
            codes(real, Down::Chord(scan)),
        );
        power_down_and_wake(
            &mut w,
            "the second wake with the list filling",
            real,
            Down::Rest,
            codes(real, Down::Rest),
        );
        assert!(w.key(CLEAR, Key::Clear), "CLEAR draws Candidates");
        crate::try_pending::follow_scan(&mut w.list, "the list ends");
        assert_eq!(w.list.run.top_kind(), KIND_TRY);
    }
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
