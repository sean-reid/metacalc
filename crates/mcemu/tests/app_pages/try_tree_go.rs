//! Go and Undo in the Tree view, through the shell: Go lands on the cursor's open row through the landing alone, no step and
//! nothing appended to the log, and Undo keeps the view. Every frame is the model's, the log is the model's saved form, and a
//! key that changes nothing leaves the workspace as it was.

use crate::frame_rig::{Mask, set_forced_draw};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::*;
use crate::try_aply::{aply, refused, settled_try, snap};
use crate::try_pending::{PHASE, SETTLED, follow_scan, live_frame_of, pending_titled};
use crate::try_screen::*;
use crate::try_tree::{both, standings};
use crate::try_use::{FRAME_GOAL, appvar, same_log};
use crate::ui_support::same_frame;
use mcui::{Key, Standing, State};

/// The variables of the OS and the regions, with the engine's walk area zeroed: a call of eg_row writes it.
pub fn quiet(w: &mut Walker) -> (Vars, Vec<Vec<u8>>) {
    let mut vars = variables(w);
    let app = &mut w.list.run.shell.app;
    let trail = usize::from(app.label("EG_TRAIL"));
    let size = usize::from(app.label("EG_TRAIL_SIZE"));
    for v in &mut vars.0 {
        if v.1.iter().rev().eq(b"MCWORK") {
            v.2[trail..trail + size].fill(0);
        }
    }
    (vars, regions(w))
}

/// Enter in the view on a row that is not open: nothing is drawn, and the frame, the variables, the regions and the log are
/// as they were.
#[track_caller]
pub fn nothing_happens(w: &mut Walker, scan: u8, what: &str) {
    let blits = w.list.run.blits();
    let (before, frame) = (quiet(w), live_frame_of(&mut w.list));
    pause(w);
    w.tap(scan);
    w.list.run.run(300_000);
    assert_eq!(w.list.run.blits(), blits, "{what}: nothing is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: the screen stays");
    let after = quiet(w);
    same_vars(what, &after.0, &before.0);
    assert_eq!(after.1, before.1, "{what}: the regions");
    assert_eq!(live_frame_of(&mut w.list), frame, "{what}: the frame");
}

/// Enter in the view on an open row, for the app and the model: the landing's frame is the model's, no step was taken or
/// appended, the engine's copy and session are as they were, and the log is the model's saved form with the new goal.
#[track_caller]
pub fn go(w: &mut Walker, n: usize, what: &str) {
    let State::Proving { goal: was, .. } = w.list.ui.state() else {
        panic!("{what}: the proving screen");
    };
    let row = usize::from(live_frame_of(&mut w.list)[AT]);
    assert_eq!(standings(w)[row], Standing::Open, "{what}: an open row");
    let before = snap(w, n);
    assert!(w.key(ENTER, Key::Enter), "{what}: Go draws the landing");
    let State::Proving { goal, view, .. } = w.list.ui.state() else {
        panic!("{what}: the proving screen");
    };
    assert_eq!(format!("{view:?}"), "Candidates", "{what}: the view");
    let frame = live_frame_of(&mut w.list);
    assert_eq!(Some(u32::from(frame[FRAME_GOAL])), goal, "{what}: the goal");
    println!("{what}: goal {was:?} to {goal:?}");
    assert_eq!(
        (frame[4], frame[VIEW]),
        (1, 0),
        "{what}: settled, Candidates"
    );
    assert_eq!(frame[7..9], [0, 0], "{what}: the Hyps cursor");
    assert_eq!(frame[12..14], [0, 0], "{what}: the list cursor");
    let after = snap(w, n);
    assert_eq!(after.session, before.session, "{what}: the session");
    assert_eq!(
        (after.state, after.copy),
        (before.state, before.copy),
        "{what}: the copy"
    );
    let (old, new) = (before.log.expect("a log").1, after.log.expect("a log").1);
    assert_eq!(new.len(), old.len(), "{what}: the log's size");
    assert_eq!(new[..11], old[..11], "{what}: the log's header");
    assert_eq!(new[12..14], old[12..14], "{what}: the steps");
    assert_eq!(new[16..], old[16..], "{what}: the steps' words");
    assert_eq!(
        new[11], frame[FRAME_GOAL],
        "{what}: the goal on screen in the log"
    );
    same_log(w, n, what);
    let scan = follow_scan(&mut w.list, what);
    println!("{what}: {} frames of the scan", scan.len());
}

/// Go from the row `row` of a tree held open: the cursor there, then Go; the tree is opened again for the next.
#[track_caller]
pub fn go_from(w: &mut Walker, n: usize, row: usize, what: &str) {
    open_tree(w, what);
    cursor_on(w, row, what);
    go(w, n, what);
}

/// A tree of seven rows with four open goals, on tmp: ax-mp applied to the goal, to the goal on screen after it and again to
/// the one after that. The goal on screen is the last row, the unknowns' goals being behind the others.
pub fn seven_rows(real: bool) -> (Walker, usize) {
    let (mut w, n) = settled_try(real, "tmp");
    for _ in 0..3 {
        aply(&mut w, n, "ax-mp");
    }
    (w, n)
}

fn go_to_each_open_goal(real: bool) {
    let (mut w, n) = seven_rows(real);
    let fill = open_tree(&mut w, "the seven rows");
    {
        use Standing::*;
        assert_eq!(
            standings(&w),
            [Partial, Open, Partial, Open, Partial, Open, Open]
        );
    }
    assert_eq!((fill.outline.at, fill.outline.top), (6, 1));
    assert!(w.key(CLEAR, Key::Clear));
    for (row, what) in [
        (1, "Go to the top"),
        (3, "Go to the middle"),
        (5, "Go to the one before the last"),
        (6, "Go to the bottom"),
    ] {
        go_from(&mut w, n, row, what);
        let fill = open_tree(&mut w, &format!("{what}, opened again"));
        assert_eq!(fill.outline.at, row, "{what}: the cursor opens on the goal");
        assert_eq!(
            fill.outline.top,
            Outline::opening_top(row),
            "{what}: the window"
        );
        assert!(w.key(CLEAR, Key::Clear));
    }
}

fn go_on_rows_that_are_not_open(real: bool) {
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter), "Use closes the goal");
    open_tree(&mut w, "the tree");
    {
        use Standing::*;
        assert_eq!(standings(&w), [Partial, Open, Done]);
    }
    for (row, what) in [
        (0, "Enter on a partly done row"),
        (2, "Enter on a done row"),
    ] {
        cursor_on(&mut w, row, what);
        nothing_happens(&mut w, ENTER, what);
        nothing_happens(&mut w, F1, what);
    }
    same_log(&mut w, n, "after the keys");
}

/// Go taken between two rows' formulas, on a row whose own formula is still blank.
fn go_before_the_row_is_drawn(real: bool) {
    let (mut w, n) = seven_rows(real);
    open_tree(&mut w, "the tree");
    cursor_on(&mut w, 5, "the row before the last");
    let _plain = set_forced_draw(false);
    tree_scan(&mut w.list, "the scan");
    w.list.run.run(600_000);
    w.list.run.shell.power_down();
    w.list.ui.press(Key::Letter('A'));
    w.list.log.push(Key::Letter('A'));
    pause(&mut w);
    tap(&mut w.list, LETTER);
    w.list.run.reach_blit();
    w.list.run.shell.expect_mask(Mask::Full);
    w.list.run.pass_blit();
    w.list.ui.press(Key::Enter);
    w.list.log.push(Key::Enter);
    let want = w.list.shown();
    let before = snap(&mut w, n);
    tap(&mut w.list, ENTER);
    let live = live_frame_of(&mut w.list);
    let (at, top) = (usize::from(live[AT]), usize::from(live[TOP]));
    assert_ne!(
        live[BITS] >> (at - top) & 1,
        0,
        "the cursor's row has no formula when Go is taken"
    );
    assert!(live[BITS] != 0 && live[VIEW] == TREE);
    let frame = w.list.run.next_blit();
    same_frame("the landing", &frame, &want);
    let after = snap(&mut w, n);
    assert_eq!(after.session, before.session, "the session");
    let (old, new) = (before.log.expect("log").1, after.log.expect("log").1);
    assert_eq!(new[12..14], old[12..14], "the steps' count");
    assert_eq!(new[16..], old[16..], "the steps");
    assert_eq!(live_frame_of(&mut w.list)[PHASE], SETTLED);
    same_log(&mut w, n, "Go before the formula");
    follow_scan(&mut w.list, "the new goal's scan");
}

both!(
    go_stub, go_real, go_to_each_open_goal;
    not_open_stub, not_open_real, go_on_rows_that_are_not_open;
    blank_stub, blank_real, go_before_the_row_is_drawn;
);

/// F4 in the view for the app and the model, to the settled view: the pending frames of a replay come first.
#[track_caller]
pub fn undo_in_the_view(w: &mut Walker, what: &str) -> (usize, Fill) {
    crate::try_pending::follow_scan(&mut w.list, what);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    pause(w);
    tap(&mut w.list, F4);
    let _plain = set_forced_draw(false);
    let label = lib_of(w.built)
        .label(usize::from(live_frame_of(&mut w.list)[2]))
        .to_string();
    let mut pending = 0;
    loop {
        assert!(pending < 400, "{what}: the replay does not end");
        w.list.run.reach_blit();
        let live = live_frame_of(&mut w.list);
        if live[PHASE] == SETTLED {
            break;
        }
        let mark = live[PHASE] == 3;
        if mark {
            w.list.run.shell.expect_idle_frame();
        }
        let frame = w.list.run.pass_blit();
        same_frame(what, &frame, &pending_titled(&label, mark));
        pending += 1;
    }
    let fill = follow_fill_from(w, &want, what, true);
    (pending, fill)
}

fn undo_by_restore_and_by_replay(real: bool) {
    use Standing::*;
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter), "Use");
    open_tree(&mut w, "before Undo");
    let (pending, fill) = undo_in_the_view(&mut w, "Undo by restore");
    assert_eq!(pending, 0, "a restore has no pending frame");
    assert_eq!(standings(&w), [Partial, Open, Open]);
    assert_eq!(
        fill.outline.at, 2,
        "the cursor is on the goal the group began on"
    );
    same_log(&mut w, n, "after Undo");
    assert_eq!(live_frame_of(&mut w.list)[VIEW], TREE, "the view stays");
    assert!(w.key(CLEAR, Key::Clear));
    let (mut w, n) = settled_try(real, "tcap");
    aply(&mut w, n, "m32");
    aply(&mut w, n, "m32");
    refused(&mut w, n, "m32", "over the goals cap");
    open_tree(&mut w, "before Undo by replay");
    let (pending, fill) = undo_in_the_view(&mut w, "Undo by replay");
    assert!(pending > 0, "a replay draws its pending frame");
    assert!(fill.outline.at > 0, "the goal the undone group began on");
    assert_eq!(live_frame_of(&mut w.list)[VIEW], TREE, "the view stays");
    same_log(&mut w, n, "after Undo by replay");
}

/// Undo after Go: the copy is still the one before the last step, so Undo restores and the model's goal is the group's.
fn undo_after_go(real: bool) {
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    go_from(&mut w, n, 1, "Go to the first goal");
    let frames = crate::try_pending::undo_settled(&mut w, "Undo after Go");
    println!("Undo after Go: {frames} frames");
    assert_eq!(
        live_frame_of(&mut w.list)[FRAME_GOAL],
        0,
        "the goal the group began on"
    );
    same_log(&mut w, n, "after Undo");
    let _ = appvar(&mut w, "MCWORK");
}

both!(
    undo_stub, undo_real, undo_by_restore_and_by_replay;
    after_go_stub, after_go_real, undo_after_go;
);
