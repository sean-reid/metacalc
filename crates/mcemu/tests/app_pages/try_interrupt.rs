//! The Try screen's candidate scan under what interrupts it, through the shell, every frame against the host model with
//! `set_filling` for the rows found so far. The library puts two hundred theorems that fit no goal before the rules, so a
//! goal's first row comes after the scan's sixth slice and the list fills over a hundred and fifty more. Each body runs on the stub OS
//! and, ignored, on the reference OS.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_cursor::{key_while_filling, step_scan};
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use mcui::Key;
use std::sync::OnceLock;

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}

pub fn statements() -> String {
    let mut out = String::new();
    for i in 1..=200 {
        out += &format!("n{i:03} $p |- ( ph <-> ps ) $= wph $.\n");
    }
    for i in 1..=5 {
        out += &format!("m{i:03} $a |- ps $.\n");
    }
    out += "${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}\n";
    for i in 6..=150 {
        out += &format!("m{i:03} $a |- ps $.\n");
    }
    out += "${ two.1 $e |- ph $. two.2 $e |- ( ph -> ps ) $. two $p |- ps $= wph wps two.1 two.2 ax-mp $. $}\n\
            ${ one.1 $e |- ph $. one $p |- ph $= one.1 $. $}\n\
            ax-id2 $a |- ( ph -> ( ps -> ps ) ) $.\n\
            nv $p |- ( ch -> ch ) $= wch wch ax-id2 $.\n";
    out
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-interrupt", &crate::fixture::custom(&statements())))
}

pub fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// What the scan holds in MCWORK: the next assertion, the entries found, the done byte, the goal it was started for, the
/// mark and the numbers of the entries.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Block {
    pub next: u16,
    pub count: u8,
    pub done: u8,
    pub goal: u8,
    pub mark: u8,
    pub list: Vec<usize>,
}

pub fn block(w: &mut Walker) -> Block {
    let (_, work) = appvar(w, "MCWORK").expect("the workspace");
    let app = &w.list.run.shell.app;
    let b = usize::from(app.label("EG_SIZE"));
    let list = b + usize::from(app.label("CB_LIST"));
    let count = work[b + 2];
    Block {
        next: u16::from(work[b]) | u16::from(work[b + 1]) << 8,
        count,
        done: work[b + 3],
        goal: work[b + 4],
        mark: work[b + 6],
        list: (0..usize::from(count))
            .map(|i| usize::from(work[list + 3 * i]) | usize::from(work[list + 3 * i + 1]) << 8)
            .collect(),
    }
}

/// The scan advanced until it holds at least `rows` entries and is not done: every slice that draws is compared with the
/// model, and a hit outside the window draws nothing, so the rest is waited for by running the machine.
#[track_caller]
pub fn until_rows(w: &mut Walker, now: &mut (u8, bool), rows: u8) {
    while now.0 < rows.min(4) {
        let (f, done, mark) = step_scan(w, *now);
        assert!(!done, "the scan ended at {f} rows, wanted {rows}");
        *now = (f, mark);
    }
    for _ in 0..1_000 {
        match scan_state(&mut w.list) {
            Some((f, false, _)) if f < rows => w.list.run.run(3_000),
            _ => break,
        }
    }
    let (f, done, mark) = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(
        !done && f >= rows,
        "{f} rows and done {done}, wanted {rows}"
    );
    *now = (f, mark);
}

/// The scan of the settled Try screen on top, advanced until it holds the row `row` and the candidate cursor put on it,
/// so that the frame's bytes 12 and 13 are not 0 when `row` is past the first page.
#[track_caller]
pub fn cursor_on(w: &mut Walker, now: &mut (u8, bool), row: u8) {
    until_rows(w, now, row + 1);
    for _ in 0..row {
        key_while_filling(w, now, DOWN, Key::Down);
    }
    let f = live_frame(w);
    assert_eq!(
        usize::from(f[12]),
        usize::from(row),
        "the cursor is on the row"
    );
    assert!(
        !scan_state(&mut w.list).expect("settled").1,
        "the scan goes on"
    );
}

/// The state a landing leaves: the cursor bytes 0 and the block the new goal's, empty and not begun. Returns the goal.
#[track_caller]
pub fn fresh(w: &mut Walker, what: &str) -> u8 {
    let f = live_frame(w);
    let b = block(w);
    assert_eq!((f[12], f[13]), (0, 0), "{what}: the cursor bytes");
    assert_eq!(
        (b.next, b.count, b.mark, b.list.len()),
        (0, 0, 0, 0),
        "{what}: the block is empty: {b:?}"
    );
    assert_eq!(b.goal, f[5], "{what}: the block holds the goal on screen");
    assert_eq!(b.done, if f[5] == 0xFF { 2 } else { 0 }, "{what}: {b:?}");
    f[5]
}

/// The slices after a landing: the first slice leaves the new goal's state, and every frame to the end of the scan is the
/// model's for the rows found, so no row of the goal before is drawn under it.
#[track_caller]
pub fn then_scan(w: &mut Walker, goal: u8, was: &Block, what: &str) -> (u8, bool) {
    if goal == 0xFF {
        return (0, false);
    }
    let (f, done, mark) = step_scan(w, (0, false));
    let b = block(w);
    assert!(
        !done && f <= 1,
        "{what}: the first slice does not end the scan: {b:?}"
    );
    assert_eq!(
        b.goal, goal,
        "{what}: the block's goal after the first slice"
    );
    assert!(
        b.next > 0 && b.count <= was.count,
        "{what}: the scan began again: {b:?} after {was:?}"
    );
    (f, mark)
}

/// A key that lands by replay: the pending frames come first, each the composed one, and the settled frame is checked at
/// its blit with the model's, the block and the cursor bytes as `fresh` says. Returns the goal.
#[track_caller]
fn replay_landing(w: &mut Walker, scan: u8, key: Key, what: &str) -> u8 {
    if let Some((found, done, mark)) = scan_state(&mut w.list) {
        assert!(!done, "{what}: the scan goes on");
        w.list.ui.set_filling(Some(usize::from(found)));
        w.list.ui.set_filling_mark(mark);
    }
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.tap(scan);
    let lib = lib_of(built());
    for _ in 0..40 {
        w.list.run.reach_blit();
        let live = live_frame(w);
        let phase = live[PHASE];
        if phase == MARKED {
            w.list.run.shell.expect_idle_frame();
        }
        if phase == SETTLED {
            let goal = fresh(w, what);
            let frame = w.list.run.pass_blit();
            crate::ui_support::same_frame(what, &frame, &want);
            return goal;
        }
        let frame = w.list.run.pass_blit();
        let n = usize::from(live[2]) | usize::from(live[3]) << 8;
        crate::ui_support::same_frame(
            &format!("{what}: pending"),
            &frame,
            &pending_titled(lib.label(n), phase == MARKED),
        );
    }
    panic!("{what}: the replay never settled");
}

fn landings(real: bool) {
    let two = number("two");
    let mut w = opened(built(), real, two);
    let mut now = (0u8, false);
    assert!(w.key(F4, Key::F4));
    assert_eq!(fresh(&mut w, "a fresh Try"), 0);
    cursor_on(&mut w, &mut now, 5);
    let was = block(&mut w);
    assert!(was.list.len() >= 6 && was.done == 0);
    assert!(live_frame(&mut w)[13] > 0, "the first shown moved");
    let (drew, found, at) = key_while_filling(&mut w, &mut now, ENTER, Key::Enter);
    assert!(drew && at == 5 && found >= 6, "{found} rows, cursor {at}");
    let goal = fresh(&mut w, "Aply");
    assert_eq!(goal, 2);
    let mut now = then_scan(&mut w, goal, &was, "Aply");
    cursor_on(&mut w, &mut now, 5);
    let was = block(&mut w);
    key_while_filling(&mut w, &mut now, F2, Key::F2);
    key_while_filling(&mut w, &mut now, DOWN, Key::Down);
    assert!(
        !scan_state(&mut w.list).unwrap().1,
        "the scan goes on in the Hyps view"
    );
    key_while_filling(&mut w, &mut now, ENTER, Key::Enter);
    let goal = fresh(&mut w, "Use");
    assert_eq!(goal, 1);
    let mut now = then_scan(&mut w, goal, &was, "Use");
    cursor_on(&mut w, &mut now, 5);
    let was = block(&mut w);
    key_while_filling(&mut w, &mut now, F4, Key::F4);
    let goal = fresh(&mut w, "Undo by restore");
    assert_eq!(goal, 2);
    let mut now = then_scan(&mut w, goal, &was, "Undo by restore");
    cursor_on(&mut w, &mut now, 5);
    let was = block(&mut w);
    let goal = replay_landing(&mut w, F4, Key::F4, "Undo by replay");
    assert_eq!(goal, 0);
    let mut now = then_scan(&mut w, goal, &was, "Undo by replay");
    cursor_on(&mut w, &mut now, 5);
    let was = block(&mut w);
    key_while_filling(&mut w, &mut now, CLEAR, Key::Clear);
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
    w.list.run.run(300_000);
    assert!(w.key(F4, Key::F4));
    let goal = fresh(&mut w, "a fresh Try after a scan left");
    assert_eq!(goal, 0);
    assert_eq!(
        then_scan(&mut w, goal, &was, "a fresh Try after a scan left").0,
        1,
        "the bare run's first entry fits, so the first slice finds it"
    );
    follow_scan(&mut w.list, "the scan of the fresh Try");

    assert!(w.key(CLEAR, Key::Clear));
    let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    let bytes = saved(&h, two, 2, &[(0x80, number("ax-mp") as u16)]);
    crate::try_open::plant(&mut w, &log_name(two), &bytes);
    w.list
        .ui
        .restore_proof(mcui::SavedProof { library: 0, bytes })
        .expect("the model takes the saved proof");
    let goal = replay_landing(&mut w, F4, Key::F4, "the end of a saved proof's replay");
    assert_eq!(goal, 2);
    then_scan(&mut w, goal, &was, "the end of a saved proof's replay");
    follow_scan(&mut w.list, "the scan after the last landing");
    assert!(w.key(CLEAR, Key::Clear));
}

/// F2 to the Hyps view with rows found: the scan goes on under it, nothing of the list is drawn, and the way back shows the
/// rows found by then; an arrow in the Hyps view moves the hypothesis cursor and leaves the scan alone.
fn hyps_mid_scan(real: bool) {
    let mut w = opened(built(), real, number("two"));
    let mut now = (0u8, false);
    assert!(w.key(F4, Key::F4));
    until_rows(&mut w, &mut now, 3);
    let at_f2 = block(&mut w);
    key_while_filling(&mut w, &mut now, F2, Key::F2);
    assert_eq!(live_frame(&mut w)[6], 1, "the Hyps view");
    key_while_filling(&mut w, &mut now, DOWN, Key::Down);
    assert_eq!(live_frame(&mut w)[7], 1, "the hypothesis cursor moved");
    assert!(
        !scan_state(&mut w.list).unwrap().1,
        "the scan goes on under the Hyps view"
    );
    let frames = follow_scan(&mut w.list, "in the Hyps view");
    assert!(
        frames.len() == 1 && !frames[0].mark,
        "the only frame is the title losing its mark when the scan ends"
    );
    let end = block(&mut w);
    assert!(
        end.done == 1
            && end.list.len() > at_f2.list.len() + 3
            && end.list[..at_f2.list.len()] == at_f2.list[..],
        "rows were found while the Hyps view was up: {at_f2:?} then {end:?}"
    );
    assert_eq!(live_frame(&mut w)[6], 1, "still the Hyps view");
    assert!(w.key(F2, Key::F2), "back shows the rows found");
    assert_eq!(live_frame(&mut w)[6], 0);
    assert_eq!(
        block(&mut w),
        end,
        "the scan's state is as the Hyps view left it"
    );
    assert!(w.key(CLEAR, Key::Clear));
}

/// F3 mid-scan pushes its notice: the scan stands still under it, the pop draws the rows found as they were and the scan goes
/// on to the settled frame.
fn notice_mid_scan(real: bool) {
    let mut w = opened(built(), real, number("two"));
    let mut now = (0u8, false);
    assert!(w.key(F4, Key::F4));
    cursor_on(&mut w, &mut now, 5);
    key_while_filling(&mut w, &mut now, F3, Key::F3);
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    w.list.run.run(300_000);
    let (at, blits) = (block(&mut w), w.list.run.blits());
    assert!(
        at.done == 0 && at.list.len() >= 6,
        "the scan was running: {at:?}"
    );
    w.list.run.run(3_000_000);
    assert_eq!(
        block(&mut w),
        at,
        "the scan does not advance under the notice"
    );
    assert_eq!(
        w.list.run.blits(),
        blits,
        "nothing is drawn under the notice"
    );
    assert!(w.key(CLEAR, Key::Clear), "the pop draws the screen");
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    assert_eq!(block(&mut w), at, "the list is as it was");
    assert_eq!(
        (live_frame(&mut w)[12], live_frame(&mut w)[13]),
        (5, 2),
        "the cursor is where it was"
    );
    let frames = follow_scan(&mut w.list, "after the notice");
    assert!(!frames.is_empty(), "the scan went on after the pop");
    assert!(block(&mut w).done == 1);
    assert!(w.key(CLEAR, Key::Clear));
}

twin!(notice_stub, notice_real, notice_mid_scan);
twin!(hyps_stub, hyps_real, hyps_mid_scan);

twin!(landings_stub, landings_real, landings);
