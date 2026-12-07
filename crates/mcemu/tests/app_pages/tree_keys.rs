//! Every key of the keypad in the Tree view, and the keys that arrive while the candidate list still fills under it. The keys the
//! view takes do what the model does and every frame is the model's; every other key leaves the LCD, the frame's bytes, the OS's
//! variables, the regions and the log as they were. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::frame_rig::{Mask, set_forced_draw};
use crate::keys::PROBES;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_arrows::{GO, Kind, arrow};
use crate::tree_rig::*;
use crate::try_aply::{aply, settled_try, snap};
use crate::try_cursor::step_scan;
use crate::try_pending::{follow_scan, live_frame_of, scan_state};
use crate::try_proofs_run::app_rows;
use crate::try_screen::*;
use crate::try_tree::{both, standings};
use crate::try_tree_go::{go, quiet, seven_rows, undo_in_the_view};
use crate::try_use::{appvar, log_name, same_log};
use crate::ui_support::same_frame;
use mcui::{Key, Standing};

/// What a key that changes nothing must leave alone.
struct Held {
    blits: u16,
    lcd: Vec<u8>,
    frame: Vec<u8>,
    state: (Vars, Vec<Vec<u8>>),
    log: Option<Vec<u8>>,
    model: Vec<u8>,
}

fn hold(w: &mut Walker, n: usize) -> Held {
    Held {
        blits: w.list.run.blits(),
        lcd: w.list.run.frame(),
        frame: live_frame_of(&mut w.list),
        state: quiet(w),
        log: appvar(w, &log_name(n)).map(|a| a.1),
        model: w.list.shown(),
    }
}

/// `tap` is the app's press; the model is given `key` if the key has one. Nothing is drawn, and the frame, its bytes, the variables
/// from the label file, the regions, the log and the model's frame are as they were.
#[track_caller]
fn unchanged(
    w: &mut Walker,
    n: usize,
    key: Option<Key>,
    what: &str,
    tap: impl FnOnce(&mut Walker),
) {
    let held = hold(w, n);
    pause(w);
    tap(w);
    w.list.run.run(300_000);
    if let Some(key) = key {
        w.list.ui.press(key);
        w.list.log.push(key);
    }
    let now = hold(w, n);
    assert_eq!(now.blits, held.blits, "{what}: nothing is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: the screen stays");
    assert_eq!(now.lcd, held.lcd, "{what}: the LCD");
    assert_eq!(now.frame, held.frame, "{what}: the frame's bytes");
    same_vars(what, &now.state.0, &held.state.0);
    assert_eq!(now.state.1, held.state.1, "{what}: the regions");
    assert_eq!(now.log, held.log, "{what}: the log");
    assert_eq!(now.model, held.model, "{what}: the model's frame");
}

/// What the keys of the keypad did in the view.
#[derive(Debug, Default, PartialEq, Eq)]
struct Keys {
    moved: usize,
    went: usize,
    stayed: usize,
    left: usize,
    undone: usize,
}

/// Every key the app can produce (keys.rs) from an open row and from a partly done one of a tree of seven rows.
fn every_key_of_the_keypad(real: bool) {
    let mut tally = Keys::default();
    let mut runs = 0;
    for probe in &PROBES {
        for (row, standing) in [(5, Standing::Open), (4, Standing::Partial)] {
            let what = format!("{} on a {standing:?} row", probe.name);
            let (mut w, n) = seven_rows(real);
            open_tree(&mut w, &what);
            cursor_on(&mut w, row, &what);
            assert_eq!(standings(&w)[row], standing, "{what}: the row");
            let scan = *probe.scans.last().expect("a key");
            runs += 1;
            match (probe.name, standing) {
                ("up" | "down" | "left" | "right", _) => {
                    let moved = arrow(&mut w, scan, probe.model.expect("an arrow"), &what);
                    assert_ne!(moved.kind, Kind::Stayed, "{what}: the cursor moves");
                    tally.moved += 1;
                }
                ("enter" | "f1", Standing::Open) => {
                    go(&mut w, n, &what);
                    tally.went += 1;
                }
                ("clear" | "f5", _) => {
                    assert!(
                        w.key(scan, probe.model.expect("a key")),
                        "{what}: Candidates is drawn"
                    );
                    assert_eq!(live_frame_of(&mut w.list)[VIEW], 0, "{what}: the view");
                    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: the screen stays");
                    tally.left += 1;
                }
                ("f4", _) => {
                    let (pending, _) = undo_in_the_view(&mut w, &what);
                    assert_eq!(pending, 0, "{what}: the copy is there, so Undo restores");
                    assert_eq!(
                        live_frame_of(&mut w.list)[VIEW],
                        TREE,
                        "{what}: the view stays"
                    );
                    tally.undone += 1;
                }
                ("2nd and 1, no key", _) => {
                    unchanged(&mut w, n, None, &what, |w| w.list.tap_ignored());
                    tally.stayed += 1;
                }
                _ => {
                    unchanged(&mut w, n, probe.model, &what, |w| w.tap(scan));
                    tally.stayed += 1;
                }
            }
        }
    }
    assert_eq!(runs, 2 * PROBES.len());
    assert_eq!(
        tally,
        Keys {
            moved: 8,
            went: 2,
            stayed: 12,
            left: 4,
            undone: 2
        },
        "the arrows, Go on an open row, the keys that change nothing (Go on a row that is not open, F2, F3, a letter, a digit, 2nd and 1), CLEAR and F5, Undo"
    );
}

both!(keypad_stub, keypad_real, every_key_of_the_keypad);

/// The goal of `tmp` after ax-mp, its list still being scanned: three rows (`Partial`, `Open`, `Open`), the view opened with F5
/// after `slices` slices of the scan, the rows drawn and the scan not ended.
pub fn scanning_tree(real: bool, slices: usize) -> (Walker, usize, Fill) {
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    let mut now = (0u8, false);
    for _ in 0..slices {
        let (found, done, mark) = step_scan(&mut w, now);
        assert!(!done, "the scan is still going");
        now = (found, mark);
    }
    pause(&mut w);
    let before = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(!before.1, "the list is still filling");
    w.list.ui.set_filling(Some(usize::from(before.0)));
    w.list.ui.set_filling_mark(before.2);
    w.list.ui.press(Key::F5);
    w.list.log.push(Key::F5);
    let want = w.list.shown();
    tap(&mut w.list, F5);
    let fill = follow_fill_open(&mut w, &want, "F5 during the scan");
    let after = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(!after.1, "the list has not ended when the view is settled");
    assert_eq!(fill.outline.rows.len(), 3);
    (w, n, fill)
}

/// `scan` tapped while the list fills under the view: the model is told how far the scan was when the key arrived, and the key's
/// first frame is its. Returns that frame.
#[track_caller]
fn press_while_filling(
    w: &mut Walker,
    scan: u8,
    key: Key,
    mask: Option<Mask>,
    what: &str,
) -> Vec<u8> {
    assert!(
        matches!(scan_state(&mut w.list), Some((_, false, _))),
        "{what}: the list is filling"
    );
    if scan == F5 && w.gap > 0 {
        w.list.run.run(w.gap / 2);
    }
    tap(&mut w.list, scan);
    let (found, done, mark) = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(!done, "{what}: the list had not ended when the key arrived");
    w.list.ui.set_filling(Some(usize::from(found)));
    w.list.ui.set_filling_mark(mark);
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    if let Some(mask) = mask {
        w.list.run.shell.expect_mask(mask);
    }
    let frame = w.list.run.next_blit();
    same_frame(&format!("{what}: the key's frame"), &frame, &want);
    frame
}

/// The list the app holds is the model's, label and goals left for each row, and the frame is the model's whole one.
#[track_caller]
fn list_ends_as_the_model(w: &mut Walker, what: &str) {
    follow_scan(&mut w.list, what);
    w.list.run.shell.at_rest();
    let lib = lib_of(w.built);
    let want: Vec<(String, usize)> = w
        .list
        .ui
        .candidates()
        .into_iter()
        .map(|(label, goals, _)| (label, goals))
        .collect();
    assert!(!want.is_empty(), "{what}: the goal has candidates");
    assert_eq!(app_rows(w, &lib), want, "{what}: the list is the model's");
    assert!(
        matches!(scan_state(&mut w.list), Some((_, true, false))),
        "{what}: the scan ended and the mark is down"
    );
}

/// The settled Tree view's scan run to its end, then CLEAR, and the list the model's.
#[track_caller]
fn leave_and_compare(w: &mut Walker, what: &str) {
    tree_scan(&mut w.list, what);
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR draws Candidates");
    list_ends_as_the_model(w, what);
}

/// F5 while the scan runs, then each of an arrow, Go, Undo, F5 and CLEAR before the list has ended, on a fresh session each time.
fn a_key_while_the_list_fills(real: bool) {
    let _plain = set_forced_draw(false);
    let arrow_mask = |at0: usize, top0: usize, at1: usize, go_changed: bool| {
        Mask::Exact(1 << (at0 - top0 + 1) | 1 << (at1 - top0 + 1) | u8::from(go_changed) << 7)
    };
    {
        let (mut w, n, fill) = scanning_tree(real, 1);
        let (at, top) = (fill.outline.at, fill.outline.top);
        let key = if at > 0 { Key::Up } else { Key::Down };
        let to = if at > 0 { at - 1 } else { at + 1 };
        let was = standings(&w);
        let go_changed = (was[at] == Standing::Open) != (was[to] == Standing::Open);
        let scan = if at > 0 { UP } else { DOWN };
        press_while_filling(
            &mut w,
            scan,
            key,
            Some(arrow_mask(at, top, to, go_changed)),
            "an arrow",
        );
        let live = live_frame_of(&mut w.list);
        assert_eq!(
            (usize::from(live[AT]), live[GO]),
            (to, u8::from(was[to] == Standing::Open))
        );
        leave_and_compare(&mut w, "an arrow");
        same_log(&mut w, n, "an arrow");
    }
    {
        let (mut w, n, fill) = scanning_tree(real, 1);
        assert_eq!(
            standings(&w)[fill.outline.at],
            Standing::Open,
            "the cursor is on an open row"
        );
        let before = snap(&mut w, n);
        press_while_filling(&mut w, ENTER, Key::Enter, None, "Go");
        assert_eq!(
            live_frame_of(&mut w.list)[VIEW],
            0,
            "Go lands on Candidates"
        );
        let after = snap(&mut w, n);
        assert_eq!(after.session, before.session, "Go: the session");
        list_ends_as_the_model(&mut w, "Go");
        same_log(&mut w, n, "Go");
    }
    {
        let (mut w, n, _) = scanning_tree(real, 1);
        assert!(
            matches!(scan_state(&mut w.list), Some((_, false, _))),
            "Undo: the list is filling"
        );
        undo_while_filling(&mut w, "Undo");
        assert_eq!(
            live_frame_of(&mut w.list)[VIEW],
            TREE,
            "Undo: the view stays"
        );
        leave_and_compare(&mut w, "Undo");
        same_log(&mut w, n, "Undo");
    }
    for (scan, key, what) in [(F5, Key::F5, "F5"), (CLEAR, Key::Clear, "CLEAR")] {
        let (mut w, n, _) = scanning_tree(real, 1);
        press_while_filling(&mut w, scan, key, None, what);
        assert_eq!(live_frame_of(&mut w.list)[VIEW], 0, "{what}: Candidates");
        list_ends_as_the_model(&mut w, what);
        same_log(&mut w, n, what);
    }
}

/// Undo with the view up and the list filling: the frames to the settled view are the model's, the scan of the goal it lands
/// on is a new one.
#[track_caller]
fn undo_while_filling(w: &mut Walker, what: &str) {
    assert!(
        matches!(scan_state(&mut w.list), Some((_, false, _))),
        "{what}: filling"
    );
    pause(w);
    tap(&mut w.list, F4);
    w.list.ui.set_filling(None);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    follow_fill_from(w, &want, what, false);
}

both!(filling_stub, filling_real, a_key_while_the_list_fills);
