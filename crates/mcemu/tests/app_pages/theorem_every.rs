//! Every key of the theorem screen from every node of every assertion of the fixture, each press
//! checked by the rig, and the cursor-only moves counted by the shape of the move.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_keys::cursor;
use crate::theorem_mirror::Mirror;
use crate::theorem_rig::*;
use mcui::data::Statement;
use mcui::{Key, State};
use std::collections::BTreeSet;

const ARROWS: [(u8, Key); 4] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
];

/// The cursor-only frames of a walk, by the shape of the move.
#[derive(Debug, Default, PartialEq, Eq)]
struct Shapes {
    all: usize,
    from_folded: usize,
    multi_row: usize,
    to_ancestor: usize,
    to_descendant: usize,
    root_to_child: usize,
    child_to_root: usize,
    between_statements: usize,
    shared_row: usize,
}

fn is_hidden(walker: &Walker) -> bool {
    matches!(walker.list.ui.state(), State::Theorem { hidden: true, .. })
}

fn contains(statement: &Statement, s: usize, outer: usize, inner: usize) -> bool {
    let expr = statement.at(s);
    let mut at = expr.parent(inner);
    while let Some(parent) = at {
        if parent == outer {
            return true;
        }
        at = expr.parent(parent);
    }
    false
}

fn node_rows(mirror: &Mirror, s: usize, node: usize) -> usize {
    if node == 0 {
        return 1;
    }
    let (top, bottom) = mirror.span(s, node);
    bottom - top
}

struct Every<'a> {
    walker: Walker,
    statement: &'a Statement,
    shapes: Shapes,
    pressed: BTreeSet<(usize, usize, u8)>,
}

impl Every<'_> {
    /// Presses `key` through the rig and counts the frame if it moved the cursor only.
    fn step(&mut self, scan: u8, key: Key) -> bool {
        let State::Theorem {
            statement: s0,
            node: n0,
            scroll: c0,
            folded: f0,
            hidden,
            ..
        } = self.walker.list.ui.state()
        else {
            panic!("the model is not on a theorem");
        };
        let drew = self.walker.press(scan, key);
        let State::Theorem {
            statement: s1,
            node: n1,
            scroll: c1,
            folded: f1,
            ..
        } = self.walker.list.ui.state()
        else {
            panic!("the model is not on a theorem");
        };
        if !drew || f0 != f1 || c0 != c1 {
            return drew;
        }
        let shapes = &mut self.shapes;
        let mirror = self.walker.mirror();
        let (old, new) = (
            cursor_rows(mirror, s0, n0, c0),
            cursor_rows(mirror, s1, n1, c1),
        );
        shapes.all += 1;
        shapes.from_folded += usize::from(hidden);
        shapes.multi_row +=
            usize::from(node_rows(mirror, s0, n0) > 1 || node_rows(mirror, s1, n1) > 1);
        if s0 == s1 {
            shapes.to_ancestor += usize::from(contains(self.statement, s0, n1, n0));
            shapes.to_descendant += usize::from(contains(self.statement, s0, n0, n1));
            shapes.root_to_child += usize::from(n0 == 0 && n1 != 0);
            shapes.child_to_root += usize::from(n1 == 0 && n0 != 0);
        }
        shapes.between_statements += usize::from(s0 != s1);
        shapes.shared_row += usize::from(old & new != 0);
        true
    }

    /// Takes the cursor to `(s, node)` by keys: across statements at node 0, up to an ancestor of the
    /// node, then down and along, unfolding what hides the way.
    fn go(&mut self, (s, node): (usize, usize)) {
        for _ in 0..64 {
            let (at, n) = cursor(&self.walker);
            if at == s {
                break;
            }
            match (n, at < s) {
                (0, true) => self.step(RIGHT, Key::Right),
                (0, false) => self.step(LEFT, Key::Left),
                _ => self.step(UP, Key::Up),
            };
        }
        assert_eq!(cursor(&self.walker).0, s, "the statement is reached");
        let expr = self.statement.at(s);
        let mut chain = vec![node];
        while let Some(parent) = expr.parent(chain[chain.len() - 1]) {
            chain.push(parent);
        }
        chain.reverse();
        for _ in 0..64 {
            if chain.contains(&cursor(&self.walker).1) {
                break;
            }
            self.step(UP, Key::Up);
        }
        let at = chain
            .iter()
            .position(|&c| c == cursor(&self.walker).1)
            .expect("the cursor is on the node's chain");
        for &next in &chain[at + 1..] {
            if is_hidden(&self.walker) {
                self.step(ENTER, Key::Enter);
            }
            assert!(self.step(DOWN, Key::Down), "Down goes to the first child");
            for _ in 0..64 {
                if cursor(&self.walker).1 == next {
                    break;
                }
                self.step(RIGHT, Key::Right);
            }
        }
        assert_eq!(cursor(&self.walker), (s, node), "the node is reached");
    }

    fn arrows_from(&mut self, at: (usize, usize)) {
        for (scan, key) in ARROWS {
            self.pressed.insert((at.0, at.1, scan));
            self.step(scan, key);
            self.go(at);
        }
    }

    /// Every key from `at`, the arrows with the fold as it is and again with the fold Enter flipped.
    fn every_key_from(&mut self, at: (usize, usize)) {
        self.go(at);
        self.arrows_from(at);
        self.pressed.insert((at.0, at.1, ENTER));
        let folds = |e: &Every| match e.walker.list.ui.state() {
            State::Theorem { folded, .. } => folded,
            other => panic!("{other:?}"),
        };
        let before = folds(self);
        self.step(ENTER, Key::Enter);
        if folds(self) != before {
            self.arrows_from(at);
            self.step(ENTER, Key::Enter);
            assert_eq!(folds(self), before, "Enter again restores the folds");
        }
    }
}

#[test]
fn every_key_from_every_node_of_every_assertion_of_the_fixture_is_the_models() {
    reset_kinds();
    let began = std::time::Instant::now();
    let built = with_library();
    let lib = lib_of(built);
    let mut walker = Walker::on_list(built, None, 0);
    let (mut nodes, mut every_shape) = (0, Shapes::default());
    let mut pressed = 0;
    for n in 0..lib.len() {
        if n > 0 {
            assert!(walker.key(DOWN, Key::Down));
            walker.hold_preview();
        }
        walker.open();
        let statement = lib.statement(n);
        let mut every = Every {
            walker,
            statement: &statement,
            shapes: Shapes::default(),
            pressed: BTreeSet::new(),
        };
        let mut here = 0;
        for s in 0..=statement.hyps.len() {
            for node in 0..statement.at(s).len() {
                every.every_key_from((s, node));
                here += 1;
            }
        }
        assert_eq!(
            every.pressed.len(),
            5 * here,
            "assertion {n}: all five keys from each of {here} nodes"
        );
        nodes += here;
        pressed += every.pressed.len();
        let Shapes {
            all,
            from_folded,
            multi_row,
            to_ancestor,
            to_descendant,
            root_to_child,
            child_to_root,
            between_statements,
            shared_row,
        } = every.shapes;
        every_shape.all += all;
        every_shape.from_folded += from_folded;
        every_shape.multi_row += multi_row;
        every_shape.to_ancestor += to_ancestor;
        every_shape.to_descendant += to_descendant;
        every_shape.root_to_child += root_to_child;
        every_shape.child_to_root += child_to_root;
        every_shape.between_statements += between_statements;
        every_shape.shared_row += shared_row;
        walker = every.walker;
        walker.back();
        walker.hold_preview();
    }
    println!(
        "{} assertions, {nodes} nodes, {pressed} (node, key) pairs, {:?}",
        lib.len(),
        began.elapsed()
    );
    println!("cursor-only shapes: {every_shape:?}");
    let (cursor_only, ..) = walk_frames();
    assert_eq!(
        every_shape.all, cursor_only,
        "every cursor-only frame is counted"
    );
    assert_eq!(
        every_shape,
        Shapes {
            all: 3407,
            from_folded: 289,
            multi_row: 808,
            to_ancestor: 1100,
            to_descendant: 1203,
            root_to_child: 295,
            child_to_root: 272,
            between_statements: 134,
            shared_row: 3154,
        }
    );
    assert_eq!((nodes, pressed), (326, 1630));
    for (name, count) in [
        ("from a folded node", every_shape.from_folded),
        ("over more than one row", every_shape.multi_row),
        ("to an ancestor", every_shape.to_ancestor),
        ("to a descendant", every_shape.to_descendant),
        ("from the root to a child", every_shape.root_to_child),
        ("from a child to the root", every_shape.child_to_root),
        ("between statements", every_shape.between_statements),
        ("sharing a row", every_shape.shared_row),
    ] {
        assert!(count > 0, "no move {name}");
    }
    assert_theorem_walk("every key from every node", (3407, 354, 27), 3842, 81);
}
