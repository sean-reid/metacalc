//! Every path of the proof screen's key routine, from a settled view and from a pending one: the stack it uses, the
//! action it answers, and what it writes (the variables, the frame's bytes, and no byte outside the build's regions).

use crate::proof_depth::trace_key;
use crate::proof_rig::*;
use crate::proof_watch::{frame_bytes, set, wrote};
use crate::shellrig::*;
use mcui::Key;

const WALK_UP: [usize; 8] = [4, 5, 6, 8, 11, 12, 13, 15];

type Setup = fn() -> Prover;

fn fan() -> Prover {
    let (built, n) = crate::proof_refusals::fan31();
    Prover::at(built, n)
}

fn on_the_goal() -> Prover {
    let mut p = fan();
    p.press(UP, Key::Up);
    assert!(p.at_model().unwrap().on_goal);
    p
}

fn child_pending() -> Prover {
    let mut p = fan();
    p.press_pending(ENTER, Key::Enter);
    assert_eq!(p.w.list.run.byte("PVW_PHASE"), 1);
    p
}

fn child_settled() -> Prover {
    let mut p = fan();
    p.press(ENTER, Key::Enter);
    assert_eq!(p.w.list.run.byte("PVW_PHASE"), 0);
    p
}

/// A pending child whose find has not run: bytes 11 to 13 of its frame are FFFFFFh, as a Left leaves them.
fn parent_unknown() -> Prover {
    let mut p = child_pending();
    let depth = p.w.list.run.depth() as u16;
    let app = &mut p.w.list.run.shell.app;
    let frame = app.label("SCR_STACK") + 16 * (depth - 1);
    assert_ne!(
        app.peek(frame + 4, 3),
        [0, 0, 0],
        "the child is not the root"
    );
    app.poke(frame + 11, &[0xFF; 3]);
    p
}

fn by_hypothesis() -> Prover {
    let mut p = child_settled();
    let by = p.w.list.run.shell.app.label("PVW_BY");
    assert!(
        p.w.list.run.peek(by + 1, 1)[0] & 0x80 != 0,
        "the by row names a hypothesis"
    );
    p
}

/// (the path, how to reach it, the key, the stack, the action, variables written, frame bytes written)
type Path = (
    &'static str,
    Setup,
    u8,
    u16,
    u8,
    &'static [&'static str],
    &'static [usize],
);

const OPENS: &[&str] = &["PVW_COST", "PVW_FLAGS", "PVW_PHASE"];

const PATHS: [Path; 17] = [
    ("a letter", fan, LETTER, 4, 0, &[], &[]),
    ("F4", fan, F4, 4, 0, &[], &[]),
    ("F5", fan, F5, 4, 0, &[], &[]),
    ("LEFT at the root", fan, LEFT, 4, 0, &[], &[]),
    ("F2 at the root", fan, F2, 4, 0, &[], &[]),
    (
        "ENTER on the goal's row",
        on_the_goal,
        ENTER,
        4,
        0,
        &[],
        &[],
    ),
    (
        "RIGHT on the goal's row",
        on_the_goal,
        RIGHT,
        4,
        0,
        &[],
        &[],
    ),
    ("F3 on a hypothesis", by_hypothesis, F3, 4, 0, &[], &[]),
    ("CLEAR", fan, CLEAR, 2, 3, &[], &[]),
    (
        "ENTER into a subgoal",
        fan,
        ENTER,
        4,
        0,
        OPENS,
        &[4, 5, 6, 7, 8, 11, 12, 13, 14],
    ),
    ("LEFT, settled", child_settled, LEFT, 4, 0, OPENS, &WALK_UP),
    ("F2, settled", child_settled, F2, 4, 0, OPENS, &WALK_UP),
    ("F1", fan, F1, 4, 0, OPENS, &[8]),
    ("a letter, pending", child_pending, LETTER, 4, 0, &[], &[]),
    ("UP, pending", child_pending, UP, 4, 0, &[], &[]),
    (
        "LEFT, pending, the parent known",
        child_pending,
        LEFT,
        4,
        0,
        &["PVW_PHASE"],
        &WALK_UP,
    ),
    (
        "LEFT, pending, the parent unknown",
        parent_unknown,
        LEFT,
        4,
        0,
        &[],
        &[8],
    ),
];

#[test]
fn every_path_of_the_key_has_the_stack_the_action_and_the_writes_the_header_states() {
    for (name, setup, scan, depth, action, vars, bytes) in PATHS {
        let mut p = setup();
        let frame_depth = p.w.list.run.depth();
        let t = trace_key(&mut p, scan, true);
        assert_eq!(
            (t.depth, t.action),
            (depth, action),
            "{name}: the stack and the action"
        );
        let mut p = setup();
        p.w.list.run.run(1_000_000);
        p.w.list.run.m().press_key(scan);
        let w = wrote(&mut p, "proof_key");
        assert!(
            w.other.is_empty(),
            "{name}: wrote outside every region: {:?}",
            w.other
        );
        assert_eq!(w.vars, set(vars), "{name}: variables");
        assert_eq!(
            frame_bytes(&w, frame_depth).into_iter().collect::<Vec<_>>(),
            bytes,
            "{name}: frame bytes"
        );
    }
}

#[test]
fn f3_on_an_assertion_pushes_with_eight_bytes_of_stack_and_writes_scr_new() {
    let (built, n) = crate::proof_refusals::fan31();
    let mut p = Prover::at(built, n);
    let t = trace_key(&mut p, F3, true);
    assert_eq!((t.depth, t.action), (8, 2));
    let mut p = Prover::at(built, n);
    p.w.list.run.run(1_000_000);
    p.w.list.run.m().press_key(F3);
    let w = wrote(&mut p, "proof_key");
    assert_eq!(
        (w.regions, w.vars, w.other),
        (set(&["SCR_VARS"]), set(&[]), Default::default())
    );
}

#[test]
fn a_left_while_the_parent_is_unknown_adds_one_to_the_count_in_byte_8_and_changes_nothing_else() {
    let mut p = parent_unknown();
    let depth = p.w.list.run.depth() as u16;
    let app = &mut p.w.list.run.shell.app;
    let frame = app.label("SCR_STACK") + 16 * (depth - 1);
    let before = app.peek(frame, 16);
    assert_eq!(before[8] >> 4, 0, "no Left is asked yet");
    p.w.list.run.run(1_000_000);
    p.w.list.run.m().press_key(LEFT);
    let w = wrote(&mut p, "proof_key");
    assert_eq!(w.action, 0, "the key answers no redraw");
    let after = p.w.list.run.shell.app.peek(frame, 16);
    let mut want = before.clone();
    want[8] += 0x10;
    assert_eq!(after, want);
    assert_eq!(p.w.list.run.byte("PVW_PHASE"), 1, "the phase is the same");
}
