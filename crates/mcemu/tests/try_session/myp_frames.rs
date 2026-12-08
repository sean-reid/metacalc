//! The My proofs screen's frames against the model's, pixel for pixel, on the stub OS and, ignored, on the reference OS: the
//! enter, the draw and the arrow keys over lists of every size and every state in RAM and archived.

use crate::list_rig::Plant;
use crate::myp_rig::*;
use mcui::{Key, State};
use std::collections::BTreeSet;

/// `n` proofs: sound ones of varied steps, with the other states mixed in once `n` is past 8, a fifth of them archived.
pub fn mixed(n: usize) -> Vec<Plant> {
    let mut out = Vec::new();
    for i in 0..n {
        let k = i + 1;
        let plant = match i {
            1 if n > 8 => changed(k),
            3 if n > 8 => damaged(k),
            5 if n > 8 => foreign(0x200 + k as u16),
            _ => sound(k, [1, 96, 0, 7, 12][i % 5], i % 3 == 2),
        };
        out.push(if i % 5 == 4 || (i % 5 == 1 && i > 5) {
            plant.archived()
        } else {
            plant
        });
    }
    out
}

/// Every key at the model and the app, the frame after each compared, until the cursor has gone over a whole walk:
/// to the end by the page keys, back, to the end by single rows, back.
#[track_caller]
pub fn walk(real: bool, plants: &[Plant], what: &str) -> BTreeSet<String> {
    let mut s = open(real, plants);
    s.enter();
    s.same_frame(&format!("{what}: enter"));
    let mut seen = right_texts(&mut s);
    let mut moved = 0;
    for (scan, key) in [
        (4, Key::Right),
        (3, Key::Left),
        (2, Key::Down),
        (1, Key::Up),
    ]
    .into_iter()
    .flat_map(|k| std::iter::repeat_n(k, plants.len() + 2))
    {
        let before = s.shown();
        let (action, _) = s.key(scan);
        s.ui.press(key);
        let name = format!("{what}: key {scan} after {moved} moves");
        if action == 0 {
            assert_eq!(s.shown(), before, "{name}: nothing moves, nothing is drawn");
            s.same_position(&name);
        } else {
            assert_eq!(action, 1, "{name}: a move redraws");
            moved += 1;
            s.same_frame(&name);
            seen.extend(right_texts(&mut s));
        }
    }
    assert!(moved >= 2 * (plants.len() - 1), "{what}: {moved} moves");
    seen
}

fn right_texts(s: &mut Screen) -> BTreeSet<String> {
    s.ui.frame_calls()
        .1
        .iter()
        .filter_map(|c| match c {
            mcui::canvas::Call::ListRow { right, .. } => Some(right.clone()),
            _ => None,
        })
        .collect()
}

fn the_lists(real: bool) {
    let mut seen = BTreeSet::new();
    for n in [1, 6, 7, 16, 17, 33] {
        seen.extend(walk(real, &mixed(n), &format!("{n} proofs")));
    }
    for want in [
        "done",
        "1 step",
        "96 steps",
        "0 steps",
        "7 steps",
        "changed",
        "damaged",
        "not a proof",
        "* 96 steps",
        "* 12 steps",
        "* done",
    ] {
        assert!(seen.contains(want), "{want} is drawn: {seen:?}");
    }
}

#[test]
fn the_list_is_the_models_for_every_size_on_the_stub_os() {
    the_lists(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_list_is_the_models_for_every_size_on_the_reference_os() {
    the_lists(true);
}

fn empty(real: bool) {
    let mut s = open(real, &[]);
    s.enter();
    s.same_frame("empty");
    let before = s.shown();
    for (scan, _) in keys() {
        assert_eq!(s.key(scan).0, 0, "key {scan} on no rows");
    }
    assert_eq!(s.shown(), before);
    let State::MyProofs { rows, count, .. } = s.ui.state() else {
        panic!()
    };
    assert_eq!((rows, count), (0, 0));
}

#[test]
fn an_empty_list_says_none_on_the_stub_os() {
    empty(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn an_empty_list_says_none_on_the_reference_os() {
    empty(true);
}
