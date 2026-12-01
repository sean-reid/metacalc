//! Every key at every cursor position of every node of the fixture's proofs, the app and the model together:
//! each frame the app draws is the model's, through the rig's checks a to e.

use crate::list_rig::proofs_three;
use crate::proof_rig::*;
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::lib_of;
use mcui::Key;

#[derive(Default, Debug, PartialEq, Eq)]
struct Counts {
    theorems: usize,
    nodes: usize,
    opens: usize,
    ups: usize,
    downs: usize,
    enters: usize,
    stays: usize,
    lefts: usize,
    folds: usize,
    thms: usize,
}

/// Presses `key` until the model's place stops changing, at most `limit` times; returns how many changed it.
fn until_still(p: &mut Prover, scan: u8, key: Key, limit: usize) -> usize {
    let mut moved = 0;
    for _ in 0..limit {
        let before = p.at_model().expect("the model is on a proof screen");
        p.press(scan, key);
        p.same_position("moving");
        if p.at_model().unwrap() == before {
            return moved;
        }
        moved += 1;
    }
    panic!("the view never stopped moving");
}

/// Visits the node the screens are on and every node below it.
fn visit(p: &mut Prover, c: &mut Counts, depth: usize) {
    c.nodes += 1;
    c.ups += until_still(p, UP, Key::Up, 400) + 1;
    p.press(F1, Key::F1);
    p.same_position("folded");
    p.press(F1, Key::F1);
    p.same_position("unfolded");
    c.folds += 2;
    if depth == 0 {
        for (scan, key) in [(LEFT, Key::Left), (F2, Key::F2)] {
            let at = p.at_model().unwrap();
            p.press(scan, key);
            assert_eq!(p.at_model().unwrap(), at, "{key:?} at the root stays");
            c.stays += 1;
        }
    }
    for _ in 0..400 {
        let here = p.at_model().unwrap();
        if here.on_goal {
            let at = here.clone();
            p.press(ENTER, Key::Enter);
            assert_eq!(p.at_model().unwrap(), at, "ENTER on the goal stays");
            c.stays += 1;
        } else {
            p.press(ENTER, Key::Enter);
            c.enters += 1;
            c.opens += 1;
            let child = p.at_model().expect("a subgoal opens the proof screen");
            assert_eq!(child.path.len(), depth + 1);
            p.same_position("entered");
            visit(p, c, depth + 1);
            p.press(LEFT, Key::Left);
            c.lefts += 1;
            c.opens += 1;
            p.same_position("back");
            let back = p.at_model().unwrap();
            assert_eq!(
                (back.place, back.selected),
                (here.place, here.selected),
                "Left selects the child"
            );
        }
        let before = p.at_model().unwrap();
        p.press(DOWN, Key::Down);
        c.downs += 1;
        p.same_position("down");
        if p.at_model().unwrap() == before {
            break;
        }
    }
}

#[test]
fn every_key_at_every_node_of_the_fixture_proofs_is_the_models() {
    let built = proofs_three();
    let bytes = built.library.clone().unwrap();
    let ring = Ring::of(&bytes);
    let lib = lib_of(built);
    let shown: Vec<usize> = ring
        .theorems
        .iter()
        .copied()
        .filter(|&n| lib.goals(n).is_ok())
        .take(4)
        .collect();
    assert!(
        !shown.is_empty(),
        "the fixture has theorems the model shows"
    );
    let mut c = Counts::default();
    for n in shown {
        let mut p = Prover::at(built, n);
        p.same_position("opened");
        visit(&mut p, &mut c, 0);
        c.theorems += 1;
        println!("theorem {n} {}: {c:?}, {} frames", ring.labels[n], p.frames);
    }
    println!("{c:?}");
    assert!(c.nodes > c.theorems, "the walk went below the roots");
}
