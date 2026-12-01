//! The cursor moves a ring walk never makes, built on the fixture, each with its precondition read from
//! the model before the key: the old statement scrolled out of the window, a move from a node an ellipsis
//! hides to the folded node itself, and a move right after Enter flipped the flag of a hidden node.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_keys::{cursor, onto_a_hidden_node, scroll};
use crate::theorem_rig::*;
use mcui::{Key, State};

/// The frames of the walk so far that moved the cursor only and that drew rows 1 to 6 only.
fn kinds() -> (usize, usize) {
    let (cursor, body, _, _) = walk_frames();
    (cursor, body)
}

/// Presses `key`, asserts a frame was drawn and that it is of the kind `(cursor only, body only)` the model's
/// states give.
#[track_caller]
fn pressed_as(walker: &mut Walker, scan: u8, key: Key, want: (usize, usize), what: &str) {
    let before = kinds();
    assert!(walker.press(scan, key), "{what}: a frame is drawn");
    let after = kinds();
    assert_eq!(
        (after.0 - before.0, after.1 - before.1),
        want,
        "{what}: cursor only, body only"
    );
}

fn folded_of(walker: &Walker) -> usize {
    match walker.list.ui.state() {
        State::Theorem { folded, .. } => folded,
        other => panic!("{other:?}"),
    }
}

/// The text rows of the window the cursor on (`s`, `node`) is drawn on, in the model's view.
fn rows_of(walker: &mut Walker, s: usize, node: usize) -> u8 {
    let at = scroll(walker);
    cursor_rows(walker.mirror(), s, node, at)
}

#[test]
fn a_move_from_a_statement_scrolled_out_of_the_window_draws_the_new_side_alone() {
    reset_kinds();
    let built = with_library();
    let lib = lib_of(built);
    let (n, f) = find(&lib, |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    let ones: Vec<usize> = lib
        .statement(n)
        .hyps
        .iter()
        .enumerate()
        .filter(|(_, e)| e.len() == 1)
        .map(|(i, _)| i)
        .collect();
    assert!(
        !ones.is_empty(),
        "the assertion has a hypothesis of one node"
    );
    let (mut scrolls, mut built_cases) = (0, [[0usize; 2]; 2]);
    for &s in &ones {
        for (by, down) in [(0, true), (1, false)] {
            for (to, right) in [(0, false), (1, true)] {
                let mut walker = Walker::at(built, None, 0, n);
                for _ in 0..f.hyps - s {
                    walker.press(LEFT, Key::Left);
                }
                assert_eq!(cursor(&walker), (s, 0));
                let (scan, key) = if down {
                    (DOWN, Key::Down)
                } else {
                    (UP, Key::Up)
                };
                loop {
                    let at = scroll(&walker);
                    let (_, rows) = walker.mirror().starts();
                    if walker.mirror().out_of_window(s, 0, at)
                        || (down && at + 6 >= rows)
                        || (!down && at == 0)
                    {
                        break;
                    }
                    pressed_as(
                        &mut walker,
                        scan,
                        key,
                        (0, 1),
                        "a scroll with the cursor kept",
                    );
                    scrolls += 1;
                    assert_eq!(cursor(&walker), (s, 0), "the cursor is kept");
                }
                let at = scroll(&walker);
                let target = if right { Some(s + 1) } else { s.checked_sub(1) };
                let mirror = walker.mirror();
                let Some(t) = target.filter(|_| mirror.out_of_window(s, 0, at)) else {
                    continue;
                };
                if mirror.out_of_window(t, 0, at) || mirror.followed(t, 0, at) != at {
                    continue;
                }
                assert_eq!(
                    rows_of(&mut walker, s, 0),
                    0,
                    "the old side has no row in the window"
                );
                assert_ne!(rows_of(&mut walker, t, 0), 0, "the new side has");
                let (scan, key) = if right {
                    (RIGHT, Key::Right)
                } else {
                    (LEFT, Key::Left)
                };
                pressed_as(&mut walker, scan, key, (1, 0), "the move");
                assert_eq!(cursor(&walker), (t, 0));
                assert_eq!(scroll(&walker), at, "the view stays");
                built_cases[by][to] += 1;
            }
        }
    }
    println!(
        "scrolls {scrolls}, moves from out of the window by (down, up) x (left, right): {built_cases:?}"
    );
    assert!(scrolls >= 1, "{scrolls} scrolls with the cursor kept");
    assert_eq!(
        built_cases,
        [[0, 1], [1, 0]],
        "the neighbour on the side the statement scrolled off is out of the window too: only a move toward the \
         window has a new side in it"
    );
    assert_theorem_walk(
        "a_move_from_a_statement_scrolled_out_of_the_window",
        (26, 40, 8),
        122,
        56,
    );
}

/// Presses the keys of `keys` in turn until one draws a frame; the nodes before it have the model's frame
/// and no draw. Returns the key that drew.
fn until_a_frame(walker: &mut Walker, keys: &[(u8, Key)]) -> Key {
    for &(scan, key) in keys {
        if walker.press(scan, key) {
            return key;
        }
    }
    panic!("none of the keys drew a frame");
}

/// Up from nodes an ellipsis hides stays on them, and onto the folded node it answers no frame: the
/// pictures are the same. Returns the folded node it ends on.
fn up_to_the_fold(walker: &mut Walker) -> usize {
    for _ in 0..40 {
        let (s, node) = cursor(walker);
        if !walker.mirror().hides(s, node) {
            assert!(
                walker.mirror().is_folded(s, node),
                "the node it reached is the fold"
            );
            return node;
        }
        let before = kinds();
        assert!(
            !walker.press(UP, Key::Up),
            "Up between the fold's nodes draws nothing"
        );
        assert_eq!(kinds(), before, "no frame, no kind");
    }
    panic!("the cursor never left the hidden nodes");
}

fn hidden_total(n: usize) -> usize {
    let lib = lib_of(with_library());
    let fresh = crate::theorem_mirror::Mirror::new(&lib, n);
    let statement = lib.statement(n);
    (0..statement.hyps.len() + 1)
        .map(|s| {
            (0..statement.at(s).len())
                .filter(|&node| fresh.hides(s, node))
                .count()
        })
        .sum()
}

#[test]
fn a_move_from_a_hidden_node_to_the_fold_draws_nothing_and_to_node_0_flips_the_fold_and_the_marker()
{
    reset_kinds();
    let built = with_library();
    let (n, _) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    let total = hidden_total(n);
    assert!(total >= 8, "{total} nodes a refit hides");
    for skip in 0..8 {
        let mut walker = Walker::at(built, None, 0, n);
        onto_a_hidden_node(&mut walker, skip);
        let fold = up_to_the_fold(&mut walker);
        assert_ne!(fold, 0, "a fold below the root");
    }
    let built = around("theorem-roots", &crate::theorem_stay::roots_folded());
    let mut moves = 0;
    for s in [6, 4, 1] {
        let mut walker = crate::theorem_stay::under_a_folded_root(built, s);
        while cursor(&walker).1 != 1 {
            walker.press(LEFT, Key::Left);
        }
        let at = scroll(&walker);
        let m = walker.mirror();
        assert!(m.hides(s, 1) && m.is_folded(s, 0), "under a folded root");
        let old = cursor_rows(m, s, 1, at);
        assert_ne!(old, 0, "the old side has the root's rows in the window");
        let before = kinds();
        assert!(walker.press(UP, Key::Up), "Up onto the root draws");
        assert_eq!(cursor(&walker), (s, 0));
        assert_eq!(kinds(), (before.0 + 1, before.1), "cursor only");
        let new = rows_of(&mut walker, s, 0);
        assert_ne!(new, 0, "the marker's row");
        moves += 1;
    }
    assert_eq!(moves, 3);
    assert_theorem_walk(
        "a_move_from_a_hidden_node_to_the_fold_draws_nothin",
        (499, 90, 22),
        685,
        96,
    );
}

/// The assertion of the fixture with the most nodes an ellipsis hides that can themselves be folded.
pub fn most_hidden_foldable(lib: &mcui::data::Lib) -> (usize, usize) {
    (0..lib.len())
        .filter(|&i| !facts(lib, i).large)
        .map(|i| {
            let fresh = crate::theorem_mirror::Mirror::new(lib, i);
            let st = lib.statement(i);
            let count = (0..=st.hyps.len())
                .map(|s| {
                    (0..st.at(s).len())
                        .filter(|&node| fresh.hides(s, node) && st.at(s).foldable(node))
                        .count()
                })
                .sum();
            (i, count)
        })
        .max_by_key(|&(_, count)| count)
        .unwrap()
}

/// Enter on the `skip`th hidden node of `n`: whether it flipped the flag with no frame, and if so the
/// walker after the cursor has been taken to the fold and a key has drawn the next frame, whose kind is
/// asserted.
fn after_the_flip(built: &'static Built, n: usize, skip: usize) -> bool {
    let mut walker = Walker::at(built, None, 0, n);
    onto_a_hidden_node(&mut walker, skip);
    let before = folded_of(&walker);
    let at = cursor(&walker);
    let drew = walker.press(ENTER, Key::Enter);
    if drew || folded_of(&walker) == before {
        return false;
    }
    assert_eq!(cursor(&walker), at, "Enter keeps the cursor");
    up_to_the_fold(&mut walker);
    let before = kinds();
    let keys = [
        (RIGHT, Key::Right),
        (LEFT, Key::Left),
        (UP, Key::Up),
        (DOWN, Key::Down),
    ];
    until_a_frame(&mut walker, &keys);
    assert_eq!(
        kinds(),
        (before.0 + 1, before.1),
        "the first frame is cursor only"
    );
    true
}

/// The hidden nodes before the one at index 13 take Enter's flag with no frame and the next move is the
/// model's.
#[test]
fn the_next_move_after_enter_flipped_the_flag_of_a_hidden_node_is_the_models_cursor_only_frame() {
    reset_kinds();
    let built = with_library();
    let (n, foldable) = most_hidden_foldable(&lib_of(built));
    assert!(foldable >= 10, "{foldable} hidden nodes can be folded");
    let flipped = (0..13)
        .filter(|&skip| after_the_flip(built, n, skip))
        .count();
    println!("assertion {n}: {flipped} of 13 hidden nodes took Enter's flag with no frame");
    assert!(flipped >= 5, "{flipped} hidden nodes took the flag");
    assert_theorem_walk(
        "the_next_move_after_enter_flipped_the_flag_of_a_hi",
        (734, 49, 26),
        900,
        117,
    );
}

/// UP on node 63 of the fixture's longest statement, right after Enter flipped its flag, draws nothing and
/// costs more than a frame's budget: 314,774 T-states on the stub, 90,351 of them the fold pass the
/// stale records wait for.
#[test]
fn up_from_node_63_right_after_enter_flipped_its_flag_stores_the_parent() {
    let built = with_library();
    let (n, _) = most_hidden_foldable(&lib_of(built));
    let mut walker = Walker::at(built, None, 0, n);
    onto_a_hidden_node(&mut walker, 13);
    assert_eq!(cursor(&walker), (0, 63));
    assert!(!walker.press(ENTER, Key::Enter), "Enter answers no frame");
    let quiet = quiet_keys().0;
    assert!(!walker.press(UP, Key::Up), "Up onto node 61 draws nothing");
    let (count, _, spent) = quiet_keys();
    assert_eq!(count, quiet + 1, "the key ran to scr_key's return");
    println!("UP from node 63 after Enter: {spent} T-states");
    assert_eq!(cursor(&walker), (0, 61));
    assert_eq!(walker.var("TV_N"), 61, "the app stored the parent");
    assert!(spent > 300_000, "the key costs more than a frame's budget");
    assert!(spent <= 321_000, "the key costs {spent} T-states");
}
