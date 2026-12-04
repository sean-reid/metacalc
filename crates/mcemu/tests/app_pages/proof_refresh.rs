//! The proof screen after an auto power down and after a pop to it: at rest in several views, in the middle of an
//! open at each phase, after the busy mark, and back down a stack that evicted its first proof screens. The app
//! enters the screen again, so the frame at the key is the pending one and the idle calls draw the model's view,
//! every row sent; the next move is a partial draw with the model's mask.

use crate::proof_libs::{big, chain};
use crate::proof_refusals::fan31;
use crate::proof_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::KIND_THEOREM;
use mcui::Key;

/// A settled view, reached from the open by keys.
struct View {
    name: &'static str,
    keys: &'static [(u8, Key)],
}

const D: (u8, Key) = (DOWN, Key::Down);
const U: (u8, Key) = (UP, Key::Up);
const F: (u8, Key) = (F1, Key::F1);

const FAN: [View; 4] = [
    View {
        name: "cursor on a subgoal",
        keys: &[D, D, D],
    },
    View {
        name: "cursor on the goal",
        keys: &[D, U, U],
    },
    View {
        name: "scrolled",
        keys: &[D, D, D, D, D, D, D, D, D, D, D, D],
    },
    View {
        name: "scrolled back up to the goal",
        keys: &[
            D, D, D, D, D, D, D, D, D, D, D, D, U, U, U, U, U, U, U, U, U, U, U, U, U, U, U, U, U,
        ],
    },
];

const BIG: [View; 4] = [
    View {
        name: "unfolded",
        keys: &[F],
    },
    View {
        name: "unfolded, scrolled down",
        keys: &[F, U, D, D, D, D, D, D, D, D],
    },
    View {
        name: "unfolded, on the second subgoal",
        keys: &[
            F, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D, D,
            D, D, D, D, D, D, D, D, D, D, D,
        ],
    },
    View {
        name: "folded again",
        keys: &[F, F],
    },
];

fn names(key: Key) -> bool {
    matches!(key, Key::Up | Key::Down)
}

/// After the refresh the next move draws a partial frame with the model's mask, counted by the rig's cases.
fn next_move_is_partial(p: &mut Prover, at: &str) {
    let w = p.at_model().unwrap();
    let key = if w.on_goal { D } else { U };
    let before: usize = p.cases.values().sum::<usize>() + p.masks.values().sum::<usize>();
    p.press(key.0, key.1);
    p.same_position(at);
    let after: usize = p.cases.values().sum::<usize>() + p.masks.values().sum::<usize>();
    assert!(
        after > before,
        "{at}: the move after the refresh drew a partial frame"
    );
    assert!(names(key.1));
}

fn at_rest(p: &mut Prover, at: &str, pending: &[u8]) {
    p.power_down_and_wake(pending, true);
    p.same_position(at);
    next_move_is_partial(p, at);
}

#[test]
fn a_power_down_at_rest_brings_back_the_models_view_and_the_next_move_is_partial() {
    let mut seen = 0;
    for (lib, views) in [(fan31(), &FAN), (big(62, 1), &BIG)] {
        let (built, n) = lib;
        for view in views.iter() {
            let mut p = Prover::theorem(built, n);
            p.gate();
            p.why();
            let pending = p.pending_frame();
            p.settle();
            for &(scan, key) in view.keys {
                p.press(scan, key);
            }
            p.same_position(view.name);
            let was = p.at_model().unwrap();
            at_rest(&mut p, view.name, &pending);
            let _ = was;
            seen += 1;
        }
    }
    assert_eq!(seen, 8);
}

/// Cuts the open of `n` after each idle call in turn by a power down, with fm closed first when `cold`: the phases cut.
fn cut_everywhere(built: &'static crate::built::Built, n: usize, cold: bool) -> Vec<u8> {
    let start = |built, n| {
        let mut p = crate::proof_depth::held(built, n);
        if cold {
            crate::proof_depth::close_fm(&mut p);
        }
        p
    };
    let phases = start(built, n).phases();
    assert_eq!(phases.last(), Some(&0));
    assert_eq!(phases[0], 1, "the open starts at fm_drop");
    let mut cut = Vec::new();
    for k in 0..phases.len() - 1 {
        let mut p = start(built, n);
        let pending = p.pending_frame();
        p.allow(k as u8);
        let phase = p.w.list.run.byte("PVW_PHASE");
        assert_eq!(phase, phases[k], "{k} calls in");
        assert_ne!(phase, 0, "the open is under way");
        cut.push(phase);
        p.power_down_and_wake(&pending, false);
        p.same_position("after the cut open");
        if k % 8 == 0 || k + 2 >= phases.len() {
            next_move_is_partial(&mut p, "after the cut open");
        }
    }
    println!("{} calls, phases cut {:?}", phases.len() - 1, cut);
    cut
}

#[test]
fn a_power_down_in_the_middle_of_an_open_at_each_phase_restarts_it_and_it_settles_as_the_model_does()
 {
    let (built, n) = fan31();
    let mut cut = cut_everywhere(built, n, true);
    assert!(cut.len() > 40, "{} calls in the open", cut.len());
    let walked = crate::list_rig::proofs_three();
    cut.extend(cut_everywhere(walked, 33, false));
    for phase in 1..=9u8 {
        assert!(cut.contains(&phase), "phase {phase} was cut: {cut:?}");
    }
}

#[test]
fn a_power_down_after_the_busy_mark_showed_draws_the_pending_frame_without_it_and_settles() {
    let (built, n) = fan31();
    let mut p = crate::proof_depth::held(built, n);
    p.gate_loud();
    crate::proof_busy::slow_up(&mut p);
    let pending = p.pending_frame();
    let line = p.w.list.run.shell.app.label("PVW_BUSY_LINE");
    let fm = p.w.list.run.shell.app.label("PVW_C_FM");
    let cost = p.w.list.run.shell.app.label("PVW_COST");
    p.w.list.run.shell.finish_frame();
    p.w.list.run.run(200_000);
    p.w.list
        .run
        .shell
        .app
        .poke(cost, &(line - fm + 1).to_le_bytes());
    p.allow(1);
    p.w.list.run.shell.finish_frame();
    assert_eq!(p.w.list.run.byte("PVW_FLAGS") & 2, 2, "the mark showed");
    p.w.list.ui.set_busy(true);
    let busy = p.pending_frame();
    assert_ne!(busy, pending);
    p.w.list.ui.set_busy(false);
    p.gate();
    p.power_down_and_wake(&pending, false);
    p.same_position("after the mark");
    assert_eq!(
        p.w.list.run.byte("PVW_FLAGS") & 2,
        0,
        "the open began again"
    );
}

/// F3 on the by row, then Why, until the stack has evicted the first theorem and proof screens, and CLEAR back down.
#[test]
fn clear_back_down_a_stack_that_evicted_its_first_proof_screens_gives_the_models_frame_each_time() {
    let (built, numbers) = chain();
    let mut p = Prover::theorem(built, numbers[6]);
    let mut pendings = Vec::new();
    for k in (3..=6).rev() {
        p.why();
        pendings.push(p.pending_frame());
        p.settle();
        if k > 3 {
            p.press(F3, Key::F3);
            assert_eq!(
                p.w.list.run.top_kind(),
                KIND_THEOREM,
                "the theorem under k{k}"
            );
        }
    }
    assert_eq!(p.w.list.run.depth(), 8, "the stack is full");
    assert_eq!(p.w.list.ui.depth(), 8);
    let at = |p: &mut Prover| p.w.list.run.depth();
    p.press(CLEAR, Key::Clear);
    assert_eq!(
        (p.w.list.run.top_kind(), at(&mut p)),
        (KIND_THEOREM, 7),
        "c3's theorem"
    );
    for (pending, k) in [(&pendings[2], 4), (&pendings[1], 5)] {
        p.pop_to_proof(pending);
        let w = p.at_model().expect("the model is on the proof screen");
        assert_eq!(w.path.len(), 0, "k{k}'s root");
        next_move_is_partial(&mut p, "after a pop");
        p.press(CLEAR, Key::Clear);
        assert_eq!(
            p.w.list.run.top_kind(),
            KIND_THEOREM,
            "k{k}'s theorem screen"
        );
    }
    assert_eq!(at(&mut p), 3, "Libraries, the list and c5's theorem");
    p.press(CLEAR, Key::Clear);
    assert_eq!(
        p.w.list.run.top_kind(),
        KIND_LIST,
        "the first proof screen and its theorem were evicted"
    );
    assert_eq!(at(&mut p), 2);
}
