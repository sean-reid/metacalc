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
            8 if n > 16 => changed(k).archived(),
            10 if n > 16 => damaged(k).archived(),
            12 if n > 16 => foreign(0x200 + k as u16).archived(),
            13 if n > 16 => of(number(LONG_LABEL), 96, false).archived(),
            14 if n > 16 => of(number(LONGER_LABEL), 12, false),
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

/// The keys of a walk that moved the cursor, that moved the first row too, and that did nothing.
#[derive(Debug, PartialEq, Eq)]
pub struct Tally {
    pub moves: usize,
    pub scrolls: usize,
    pub stops: usize,
}

/// Every key at the model and the app, the frame after each compared, until the cursor has gone over a whole walk:
/// to the end by the page keys, back, to the end by single rows, back. The keys that moved, scrolled and stopped.
#[track_caller]
pub fn walk(real: bool, plants: &[Plant], what: &str) -> (BTreeSet<String>, Tally) {
    let mut s = open(real, plants);
    s.enter();
    s.same_frame(&format!("{what}: enter"));
    let mut seen = right_texts(&mut s);
    let mut tally = Tally {
        moves: 0,
        scrolls: 0,
        stops: 0,
    };
    let mut top = 0;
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
        let name = format!("{what}: key {scan} after {} moves", tally.moves);
        if action == 0 {
            assert_eq!(s.shown(), before, "{name}: nothing moves, nothing is drawn");
            s.same_position(&name);
            tally.stops += 1;
        } else {
            assert_eq!(action, 1, "{name}: a move redraws");
            tally.moves += 1;
            s.same_frame(&name);
            seen.extend(right_texts(&mut s));
            let State::MyProofs { top: now, .. } = s.ui.state() else {
                panic!("{name}: the model left My proofs")
            };
            tally.scrolls += usize::from(now != top);
            top = now;
        }
    }
    (seen, tally)
}

/// The walk's keys by a mirror of the screen's rules: a page is `CONTENT_ROWS` rows, the cursor stops at either end, the first
/// row moves the least that shows the cursor, and the list holds 32 rows at most. The four keys are pressed `n + 2` times.
fn mirror(n: usize) -> Tally {
    let (rows, page) = (n.min(32), mcui::canvas::CONTENT_ROWS);
    let last = rows - 1;
    let (mut cursor, mut top) = (0, 0);
    let mut tally = Tally {
        moves: 0,
        scrolls: 0,
        stops: 0,
    };
    for key in [Key::Right, Key::Left, Key::Down, Key::Up] {
        for _ in 0..n + 2 {
            let next = match key {
                Key::Right => (cursor + page).min(last),
                Key::Left => cursor.saturating_sub(page),
                Key::Down => (cursor + 1).min(last),
                _ => cursor.saturating_sub(1),
            };
            if next == cursor {
                tally.stops += 1;
                continue;
            }
            cursor = next;
            let first = if cursor < top {
                cursor
            } else if cursor >= top + page {
                cursor + 1 - page
            } else {
                top
            };
            tally.scrolls += usize::from(first != top);
            top = first;
            tally.moves += 1;
        }
    }
    tally
}

fn right_texts(s: &mut Screen) -> BTreeSet<String> {
    s.ui.frame_calls()
        .1
        .iter()
        .flat_map(|c| match c {
            mcui::canvas::Call::ListRow { left, right, .. } if left.starts_with("a-theorem") => {
                vec![right.clone(), format!("{left}|{right}")]
            }
            mcui::canvas::Call::ListRow { right, .. } => vec![right.clone()],
            _ => vec![],
        })
        .collect()
}

fn the_lists(real: bool) {
    let mut seen = BTreeSet::new();
    for (n, moves, scrolls, stops) in [
        (1, 0, 0, 12),
        (6, 12, 0, 20),
        (7, 14, 4, 22),
        (16, 36, 26, 36),
        (17, 38, 28, 38),
        (33, 74, 64, 66),
    ] {
        let (texts, tally) = walk(real, &mixed(n), &format!("{n} proofs"));
        let want = Tally {
            moves,
            scrolls,
            stops,
        };
        assert_eq!(tally, want, "{n} proofs: moves, scrolls and stops");
        assert_eq!(tally, mirror(n), "{n} proofs: the mirror of the rules");
        seen.extend(texts);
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
        "* changed",
        "* damaged",
        "* not a proof",
    ] {
        assert!(seen.contains(want), "{want} is drawn: {seen:?}");
    }
    let cut = format!("a-theorem{}|* 96 steps", mcglyph::ELLIPSIS);
    assert!(seen.contains(&cut), "{cut} is drawn: {seen:?}");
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
