//! A key at each point of an open: CLEAR pops, LEFT is remembered and lands on the parent with the child
//! selected, every other key is dropped. Each test reads the phase the key interrupted before it asserts what
//! followed, and the phases it cuts are those a fixture proof's open goes through.

use crate::list_rig::proofs_three;
use crate::proof_calls::is;
use crate::proof_depth::close_fm;
use crate::proof_rig::*;
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::{KIND_THEOREM, lib_of};
use crate::ui_support::same_frame;
use mcui::Key;

const FM: u8 = 1;
const WALK0: u8 = 3;
const FIND: u8 = 5;
const DROP: u8 = 6;
const BUILD: u8 = 7;
const NODES: u8 = 8;
const FIT: u8 = 9;
const OPEN: u8 = 2;
const WALK: u8 = 4;
/// Every phase an open can be cut in: fm's drop, its open, the walk's start and its slices, the find, the drop, the
/// build, the node tables and the fit.
const PHASES: [u8; 9] = [FM, OPEN, WALK0, WALK, FIND, DROP, BUILD, NODES, FIT];

/// The first theorem of the fixture whose root has a subgoal, the model showing it.
pub fn with_subgoals() -> (&'static crate::built::Built, usize) {
    let built = proofs_three();
    let bytes = built.library.clone().unwrap();
    let lib = lib_of(built);
    for n in Ring::of(&bytes).theorems {
        if lib.goals(n).is_err() {
            continue;
        }
        let mut p = Prover::at(built, n);
        p.press(DOWN, Key::Down);
        if !p.at_model().unwrap().on_goal || p.at_model().unwrap().selected > 0 {
            return (built, n);
        }
        let mut q = p;
        q.press(DOWN, Key::Down);
        if !q.at_model().unwrap().on_goal {
            return (built, n);
        }
    }
    panic!("no theorem with a subgoal");
}

/// A proof screen one node down, pending, with the model pending too: the app's idle phase is FM.
fn child_pending() -> Prover {
    let (built, n) = with_subgoals();
    let mut p = Prover::at(built, n);
    for _ in 0..400 {
        if !p.at_model().unwrap().on_goal {
            break;
        }
        p.press(DOWN, Key::Down);
    }
    assert!(!p.at_model().unwrap().on_goal, "a subgoal is highlighted");
    p.press_pending(ENTER, Key::Enter);
    assert_eq!(p.w.list.run.byte("PVW_PHASE"), FM);
    p
}

/// The phase before each idle call of the child's open, and the one after the last.
fn child_seq() -> Vec<u8> {
    child_pending().phases()
}

/// Why on theorem `n` of `built`, with fm's open mark cleared when `close`, and the phase before each idle call
/// of its open.
fn open_phases(built: &'static crate::built::Built, n: usize, close: bool) -> Vec<u8> {
    let mut p = Prover::theorem(built, n);
    p.w.list.run.shell.app.poke(GATE_COUNT, &[0]);
    p.why();
    if close {
        close_fm(&mut p);
    }
    p.phases()
}

/// The kernel's ready mark before the idle call that runs `phase`: fm's open mark, FM_WALKED from the walk's start
/// until the drop takes it over (pw.z80), and 0 where fm was closed and its drop has not run.
fn mark_before(phase: u8, close: bool) -> &'static str {
    match phase {
        FM if close => "ZERO",
        FM | OPEN | WALK0 => "FM_OWNED",
        WALK | FIND | DROP => "FM_WALKED",
        _ => "FM_OWNED",
    }
}

fn mark_is(p: &mut Prover, want: &str) -> bool {
    if want == "ZERO" {
        let app = &mut p.w.list.run.shell.app;
        let at = usize::from(app.label("kv_ready") - 0xC000);
        return app.m.ram_page(crate::support::SPARE_PAGE)[at..at + 2] == [0, 0];
    }
    is(&mut p.w.list.run.shell.app, "kv_ready", want)
}

/// CLEAR after each idle call of the open of `n`: the phase it interrupts, the walk's mark as pw.z80 states it, the
/// theorem screen's frame as the model's, and fm the app's again. Returns the phases cut.
fn clear_at_every_cut(built: &'static crate::built::Built, n: usize, close: bool) -> Vec<u8> {
    let seq = open_phases(built, n, close);
    assert_eq!(*seq.last().unwrap(), 0, "the open ends settled");
    let mut cut = Vec::new();
    for (calls, &phase) in seq.iter().enumerate().take(seq.len() - 1) {
        let mut p = Prover::theorem(built, n);
        p.w.list.run.shell.app.poke(GATE_COUNT, &[0]);
        p.why();
        if close {
            close_fm(&mut p);
        }
        p.allow(calls as u8);
        assert!(
            mark_is(&mut p, mark_before(phase, close)),
            "the mark before phase {phase} after {calls} calls"
        );
        let seen = p.tap_key(CLEAR);
        assert_eq!(
            seen, phase,
            "the key interrupted the phase after {calls} calls"
        );
        let list = &mut p.w.list;
        let before = list.shown();
        let depth = list.ui.depth();
        list.ui.press(Key::Clear);
        let want = list.shown();
        assert_eq!(list.ui.depth(), depth - 1, "the model pops");
        assert_eq!(want, before, "the old picture was the theorem screen's");
        list.run.shell.expect_model(before, want.clone());
        let frame = list.run.next_blit();
        same_frame("CLEAR in an open", &frame, &want);
        assert_eq!(list.run.top_kind(), KIND_THEOREM);
        assert_eq!(list.run.depth(), list.ui.depth());
        list.run.run(3_000_000);
        let app = &mut list.run.shell.app;
        assert!(
            is(app, "kv_ready", "FM_OWNED"),
            "fm is the app's again after {calls} calls"
        );
        cut.push(seen);
    }
    cut
}

#[test]
fn clear_pops_at_each_phase_and_the_theorem_screen_draws_as_the_model_does() {
    let (built, n) = with_subgoals();
    let first = open_phases(built, n, false);
    assert_eq!(first[..3], [FM, WALK0, FIND], "the first calls of an open");
    let mut cut = clear_at_every_cut(built, n, false);
    cut.extend(clear_at_every_cut(built, n, true));
    cut.extend(clear_at_every_cut(
        crate::list_rig::proofs_three(),
        33,
        false,
    ));
    for phase in PHASES {
        assert!(cut.contains(&phase), "phase {phase} was cut");
    }
}

#[test]
fn left_is_remembered_through_the_first_phases_and_lands_on_the_parent_with_the_child_selected() {
    let seq = child_seq();
    for (calls, &phase) in seq.iter().enumerate().take(seq.len() - 1) {
        let mut p = child_pending();
        let child = p.at_model().unwrap();
        assert_eq!(child.path.len(), 1);
        p.allow(calls as u8);
        let seen = p.tap_key(LEFT);
        assert_eq!(
            seen, phase,
            "LEFT interrupted the phase after {calls} calls"
        );
        p.w.list.ui.press(Key::Left);
        p.settle();
        p.same_position("after Left");
        let up = p.at_model().unwrap();
        assert!(up.path.is_empty(), "the parent is the root");
        assert_eq!(p.w.list.run.byte("PVW_PHASE"), 0);
    }
}

#[test]
fn enter_the_arrows_and_the_folds_are_dropped_while_an_open_runs() {
    let keys = [
        (ENTER, Key::Enter),
        (RIGHT, Key::Right),
        (UP, Key::Up),
        (DOWN, Key::Down),
        (F1, Key::F1),
        (F3, Key::F3),
    ];
    let seq = child_seq();
    for (calls, &phase) in seq.iter().enumerate().take(seq.len() - 1) {
        for (scan, key) in keys {
            let mut p = child_pending();
            p.allow(calls as u8);
            let seen = p.tap_key(scan);
            assert_eq!(
                seen, phase,
                "{key:?} interrupted the phase after {calls} calls"
            );
            let list = &mut p.w.list;
            let before = list.shown();
            list.ui.press(key);
            assert_eq!(
                list.shown(),
                before,
                "the model drops {key:?} while pending"
            );
            assert_eq!(
                list.run.top_kind(),
                KIND_PROOF,
                "{key:?} left the screen alone"
            );
            p.settle();
            p.same_position("after a dropped key");
        }
    }
}
