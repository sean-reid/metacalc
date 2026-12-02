//! A variable below the workspace deleted or grown while a session is open moves the log and MCWORK in memory: between
//! two steps and between two slices of a replay the session is unharmed, and the frames and the log are the model's. The
//! variable is made, grown and deleted by the OS through the app's own routines, called from the rig on a stack outside
//! the heap, since a call that moves the heap would move a stack inside it. The slices of a replay are counted here too.

use crate::checkrig::WAIT;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use crate::ui_support::same_frame;
use mcui::{Key, SavedProof};

const DUMMY: &str = "DUMMY1";
const DUMMY_SIZE: usize = 40;
const GROWN: u16 = 30;

#[derive(Clone, Copy, Debug)]
enum Move {
    Delete,
    Grow,
}

/// The theorem screen of `theorem` with the dummy variable made first, then the log `steps` saved for it, so the
/// dummy lies below both once the screen opens, and the model holding the same proof.
fn kept_above(
    real: bool,
    theorem: &str,
    goal: u8,
    steps: &[(u8, u16)],
) -> (Walker, usize, Vec<u8>) {
    let n = number(theorem);
    let bytes = saved(&header(), n, goal, steps);
    let mut w = opened(built(), real, n);
    plant(&mut w, DUMMY, &[7; DUMMY_SIZE]);
    plant(&mut w, &log_name(n), &bytes);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: bytes.clone(),
        })
        .expect("the model takes the saved proof");
    (w, n, bytes)
}

fn at(w: &mut Walker, name: &str) -> u16 {
    appvar(w, name)
        .unwrap_or_else(|| panic!("{name} is there"))
        .0
}

/// Deletes the dummy or grows it by GROWN bytes at the log's address, from wherever the machine stands. The log and
/// the workspace move, by the amount asserted, and their bytes stay.
fn shift(w: &mut Walker, n: usize, how: Move) {
    let (dummy, log, work) = (at(w, DUMMY), at(w, &log_name(n)), at(w, "MCWORK"));
    assert!(
        dummy < log && log < work,
        "{dummy:04X} {log:04X} {work:04X}"
    );
    let (log_bytes, work_bytes) = (
        appvar(w, &log_name(n)).unwrap().1,
        appvar(w, "MCWORK").unwrap().1,
    );
    match how {
        Move::Delete => {
            assert_eq!(
                log,
                dummy + 2 + DUMMY_SIZE as u16,
                "the log follows the dummy"
            );
            let f = os_run(w, &["ts_os_find"], DUMMY, [0x1234, 0x1234, 0]);
            os_run(w, &["ts_os_delete"], DUMMY, [f.bc, f.de, f.hl]);
            assert!(appvar(w, DUMMY).is_none(), "the dummy is gone");
            let moved = 2 + DUMMY_SIZE as u16;
            assert_eq!(at(w, &log_name(n)), log - moved);
            assert_eq!(at(w, "MCWORK"), work - moved);
        }
        Move::Grow => {
            os_run(w, &["ts_os_insert"], DUMMY, [0x1234, log, GROWN]);
            assert_eq!(at(w, DUMMY), dummy);
            assert_eq!(at(w, &log_name(n)), log + GROWN);
            assert_eq!(at(w, "MCWORK"), work + GROWN);
        }
    }
    assert_eq!(
        appvar(w, &log_name(n)).unwrap().1,
        log_bytes,
        "the log's bytes"
    );
    assert_eq!(
        appvar(w, "MCWORK").unwrap().1,
        work_bytes,
        "the workspace's bytes"
    );
}

fn between_two_steps(real: bool, how: Move) {
    let ax_mp = number("ax-mp") as u16;
    let (mut w, n, _) = kept_above(real, "two", 1, &[(0x80, ax_mp), (0x82, 0x4001)]);
    try_settled(&mut w, "the open");
    assert!(undo_settled(&mut w, "the first Undo") > 1, "replays");
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    use_hyp(&mut w, 1, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    same_log(&mut w, n, "Use");
    w.list.run.shell.at_rest();
    shift(&mut w, n, how);
    assert_eq!(undo_settled(&mut w, "Undo by restore"), 1, "{how:?}");
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    same_log(&mut w, n, "Undo by restore");
    if let Move::Grow = how {
        w.list.run.shell.at_rest();
        shift(&mut w, n, how);
    }
    assert!(undo_settled(&mut w, "Undo by replay") > 1);
    assert_eq!(w.frame()[FRAME_GOAL], 0);
    same_log(&mut w, n, "Undo by replay");
    assert!(w.key(CLEAR, Key::Clear));
    assert!(appvar(&mut w, &log_name(n)).is_none(), "no step, no AppVar");
}

/// Runs the machine to the start of the next idle call of the Try screen and leaves it there.
fn to_idle(w: &mut Walker) {
    w.list.run.run_to("try_idle_far", WAIT);
}

/// Steps the machine past the stop at an idle call.
fn go_on(w: &mut Walker) {
    w.list.run.m().resume(1);
}

/// Try on the theorem with the log, up to the pending frame and the mark when it comes: `marked` says it must.
fn start_replay(w: &mut Walker, n: usize, marked: bool) {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    w.tap(F4);
    let pending = w.list.run.next_blit();
    assert_eq!(live_frame(w)[PHASE], REPLAYING);
    same_frame("pending", &pending, &pending_frame(n, false));
    if marked {
        let mark = w.list.run.next_blit();
        assert_eq!(live_frame(w)[PHASE], MARKED);
        same_frame("the mark", &mark, &pending_frame(n, true));
    }
}

fn between_two_slices(real: bool, how: Move) {
    let k = longest();
    let (mut w, n, bytes) = kept_above(real, "nv", k as u8, &chain(k));
    start_replay(&mut w, n, true);
    for _ in 0..5 {
        to_idle(&mut w);
        assert_eq!(live_frame(&mut w)[PHASE], MARKED, "a slice is left");
        go_on(&mut w);
    }
    to_idle(&mut w);
    assert_eq!(
        live_frame(&mut w)[PHASE],
        MARKED,
        "{how:?}: the replay is under way"
    );
    shift(&mut w, n, how);
    go_on(&mut w);
    let want = w.list.shown();
    let (frames, phases) = settled_phases(&mut w, &want, "the replay after the move");
    assert_eq!((frames.len(), phases), (1, vec![SETTLED]));
    let (_, held) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(held[..bytes.len()], bytes[..], "the log's bytes");
    same_log(&mut w, n, "after the replay");
    assert!(w.key(CLEAR, Key::Clear));
    assert!(appvar(&mut w, DUMMY).is_some() == matches!(how, Move::Grow));
}

/// The idle calls a replay of `steps` takes from the pending frame to the settled one, counted at the entry of each.
fn slices(real: bool, steps: usize) -> (usize, Vec<u8>) {
    let (mut w, n, _) = kept(real, "nv", steps as u8, &chain(steps));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    w.tap(F4);
    let (mut calls, mut phases) = (0, Vec::new());
    loop {
        to_idle(&mut w);
        let phase = live_frame(&mut w)[PHASE];
        if phase == SETTLED {
            break;
        }
        phases.push(phase);
        calls += 1;
        assert!(calls < 100, "the replay of {steps} steps never ends");
        go_on(&mut w);
    }
    let want = w.list.shown();
    w.list.run.run(600_000);
    same_frame("settled", &w.list.run.frame(), &want);
    let (_, held) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(held.len(), 304);
    (calls, phases)
}

fn one_step_a_slice(real: bool) {
    let (few, many) = (3, longest());
    let (calls, phases) = slices(real, few);
    println!("{few} steps: {calls} idle calls, phases {phases:?}");
    assert_eq!((calls, phases[0]), (few, REPLAYING), "one step a call");
    assert!(phases.iter().all(|&p| p == REPLAYING), "no mark");
    let (calls, phases) = slices(real, many);
    println!("{many} steps: {calls} idle calls");
    assert_eq!(calls, many + 1, "the mark's call, then one step a call");
    assert_eq!(phases[0], REPLAYING);
    assert!(phases[1..].iter().all(|&p| p == MARKED));
}

macro_rules! twins {
    ($($body:ident, $stub:ident, $real:ident, $how:expr;)*) => {$(
        #[test]
        fn $stub() {
            $body(false, $how);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true, $how);
        }
    )*};
}

twins! {
    between_two_steps, delete_between_steps_stub, delete_between_steps_real, Move::Delete;
    between_two_steps, grow_between_steps_stub, grow_between_steps_real, Move::Grow;
    between_two_slices, delete_between_slices_stub, delete_between_slices_real, Move::Delete;
    between_two_slices, grow_between_slices_stub, grow_between_slices_real, Move::Grow;
}

#[test]
fn slices_stub() {
    one_step_a_slice(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn slices_real() {
    one_step_a_slice(true);
}
