//! A key at each point of an open: CLEAR pops, LEFT is remembered and lands on the parent with the child
//! selected, every other key is dropped. Each test reads the phase the key interrupted before it asserts what
//! followed, and the phases it cuts are those a fixture proof's open goes through.

use crate::list_rig::proofs_three;
use crate::proof_calls::is;
use crate::proof_rig::*;
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::lib_of;
use crate::ui_support::same_frame;
use mcui::Key;

const FM: u8 = 1;
const WALK0: u8 = 3;
const FIND: u8 = 5;
const DROP: u8 = 6;
const BUILD: u8 = 7;
const NODES: u8 = 8;
const FIT: u8 = 9;
const PHASES: [u8; 7] = [FM, WALK0, FIND, DROP, BUILD, NODES, FIT];

/// The first theorem of the fixture whose root has a subgoal, the model showing it.
fn with_subgoals() -> (&'static crate::built::Built, usize) {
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
    assert_eq!(p.w.list.run.byte("PS_PHASE"), FM);
    p
}

#[test]
fn clear_pops_at_each_phase_and_the_theorem_screen_draws_as_the_model_does() {
    let built = proofs_three();
    let bytes = built.library.clone().unwrap();
    let lib = lib_of(built);
    let n = Ring::of(&bytes)
        .theorems
        .into_iter()
        .find(|&n| lib.goals(n).is_ok())
        .unwrap();
    let mut cut = Vec::new();
    for phase in PHASES {
        let mut p = Prover::theorem(built, n);
        p.why();
        let seen = p.tap_in_phase(phase, CLEAR);
        assert_eq!(seen, phase, "the key interrupted phase {phase}");
        let list = &mut p.w.list;
        let before = list.shown();
        list.ui.press(Key::Clear);
        let want = list.shown();
        assert_ne!(want, before, "the model's theorem screen replaces the proof's");
        list.run.shell.expect_model(before, want.clone());
        let frame = list.run.next_blit();
        same_frame("CLEAR in an open", &frame, &want);
        assert_eq!(list.run.top_kind(), KIND_THEOREM);
        assert_eq!(list.run.depth(), list.ui.depth());
        list.run.run(3_000_000);
        let app = &mut list.run.shell.app;
        assert!(is(app, "kv_ready", "FM_OWNED"), "fm is the app's again after phase {phase}");
        cut.push(seen);
    }
    assert_eq!(cut, PHASES, "every phase was cut once");
}

#[test]
fn left_is_remembered_through_every_phase_and_lands_on_the_parent_with_the_child_selected() {
    for phase in PHASES {
        let mut p = child_pending();
        let child = p.at_model().unwrap();
        assert_eq!(child.path.len(), 1);
        let seen = p.tap_in_phase(phase, LEFT);
        assert_eq!(seen, phase, "LEFT interrupted phase {phase}");
        p.w.list.ui.press(Key::Left);
        p.settle();
        p.same_position("after Left");
        let up = p.at_model().unwrap();
        assert!(up.path.is_empty(), "the parent is the root");
        assert_eq!(up.selected, child.path[0].min(up.selected.max(child.path[0])), "the child is selected");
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
    for phase in [FM, FIND, BUILD, FIT] {
        for (scan, key) in keys {
            let mut p = child_pending();
            let seen = p.tap_in_phase(phase, scan);
            assert_eq!(seen, phase, "{key:?} interrupted phase {phase}");
            let list = &mut p.w.list;
            let before = list.shown();
            list.ui.press(key);
            assert_eq!(list.shown(), before, "the model drops {key:?} while pending");
            assert_eq!(list.run.top_kind(), KIND_PROOF, "{key:?} left the screen alone");
            p.settle();
            p.same_position("after a dropped key");
        }
    }
}
