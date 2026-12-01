//! Every key at every cursor position of every node of the fixture's proofs, the app and the model together:
//! each frame the app draws is the model's, through the rig's checks a to e.

use crate::list_rig::proofs_three;
use crate::proof_rig::*;
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::lib_of;
use mcui::Key;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub theorems: usize,
    pub nodes: usize,
    pub opens: usize,
    pub ups: usize,
    pub downs: usize,
    pub enters: usize,
    pub stays: usize,
    pub lefts: usize,
    pub folds: usize,
    pub thms: usize,
}

/// Presses `key` until the model's place stops changing, at most `limit` times; returns how many changed it.
fn until_still(p: &mut Prover, scan: u8, key: Key, limit: usize) -> usize {
    for moved in 0..limit {
        let before = p.at_model().expect("the model is on a proof screen");
        p.press(scan, key);
        p.same_position("moving");
        if p.at_model().unwrap() == before {
            return moved;
        }
    }
    panic!("the view never stopped moving");
}

/// Visits the node the screens are on and every node below it.
pub fn visit(p: &mut Prover, c: &mut Counts, depth: usize) {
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
    crate::frame_counts::reset_mask_counts();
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
    let mut frames = Vec::new();
    let mut slow = 0;
    for n in shown {
        let mut p = Prover::theorem(built, n);
        p.gate_loud();
        p.why();
        p.settle();
        p.same_position("opened");
        visit(&mut p, &mut c, 0);
        c.theorems += 1;
        frames.push(p.frames);
        slow += p.slow_frames;
        println!(
            "theorem {n} {}: {c:?}, {} frames, {} slow",
            ring.labels[n], p.frames, p.slow_frames
        );
    }
    println!("{c:?}");
    println!("frames per theorem {frames:?}, pending frames {slow}");
    assert_eq!(
        c,
        Counts {
            theorems: 4,
            nodes: 15,
            opens: 22,
            ups: 21,
            downs: 26,
            enters: 11,
            stays: 23,
            lefts: 11,
            folds: 30,
            thms: 0
        },
        "what the walk visited"
    );
    assert_eq!(frames, [26, 15, 18, 21], "frames per theorem");
    assert_eq!(slow, 3, "the opens whose account passed the slow line");
    let masks = crate::frame_counts::mask_counts_of(crate::proof_rig::KIND_PROOF);
    println!("frames of the walk by mask: {masks:?}");
    assert_eq!(
        masks.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(),
        [(0x00, 4), (0x0A, 12), (0x18, 5), (0xFF, 59)],
        "the frames of the walk by mask"
    );
    assert_eq!(
        masks.get(&0x01),
        None,
        "no open of the fixtures' walk shows the busy mark: the account stays under the line"
    );
    assert!(c.nodes > c.theorems, "the walk went below the roots");
}
