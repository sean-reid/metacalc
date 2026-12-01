//! The first cursor move after each event that leaves a frame the next move must not reuse: a fold, a
//! scroll and a power down's refresh. The event's frame is full (rows 1 to 6 for the fold and the scroll)
//! and the move after it cursor only, counted by kind.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_keys::{cursor, scroll};
use crate::theorem_return::next_node;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::data::Statement;
use mcui::{Key, State};

const ARROWS: [(u8, Key); 4] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
];

/// The theorem frames drawn so far since `reset_kinds`: cursor only, rows 1 to 6 only, full.
fn kinds() -> (usize, usize, usize) {
    let (cursor, body, full, _) = walk_frames();
    (cursor, body, full)
}

/// What the frames drawn since `before` were: cursor only, rows 1 to 6 only, full.
fn since(before: (usize, usize, usize)) -> (usize, usize, usize) {
    let now = kinds();
    (now.0 - before.0, now.1 - before.1, now.2 - before.2)
}

fn hidden(walker: &Walker) -> bool {
    matches!(walker.list.ui.state(), State::Theorem { hidden: true, .. })
}

/// Where `key` takes the cursor, from the tree: the parent, the first child of a node that is not folded,
/// a sibling, and across statements at node 0.
fn target(walker: &Walker, statement: &Statement, key: Key) -> Option<(usize, usize)> {
    let (s, node) = cursor(walker);
    let expr = statement.at(s);
    match key {
        Key::Up => expr.parent(node).map(|p| (s, p)),
        Key::Down if !hidden(walker) => expr.children(node).first().map(|&c| (s, c)),
        Key::Left | Key::Right => {
            let forward = key == Key::Right;
            match expr.sibling(node, forward) {
                Some(next) => Some((s, next)),
                None if node == 0 && forward => (s < statement.hyps.len()).then_some((s + 1, 0)),
                None if node == 0 => s.checked_sub(1).map(|p| (p, 0)),
                None => None,
            }
        }
        _ => None,
    }
}

/// A key that moves the cursor and keeps the scroll, from the model's tree and the mirror's view.
fn keeping_the_scroll(walker: &mut Walker, statement: &Statement) -> (u8, Key, (usize, usize)) {
    let at = scroll(walker);
    for (scan, key) in ARROWS {
        if let Some(to) = target(walker, statement, key)
            && walker.mirror().followed(to.0, to.1, at) == at
        {
            return (scan, key, to);
        }
    }
    panic!("no key moves the cursor and keeps the scroll");
}

/// Presses a key that moves the cursor and keeps the scroll, asserting the precondition first and that the
/// frame was cursor only.
#[track_caller]
fn moves_and_keeps(walker: &mut Walker, statement: &Statement, what: &str) {
    let (scan, key, to) = keeping_the_scroll(walker, statement);
    assert_ne!(cursor(walker), to, "{what}: the key moves the cursor");
    let at = scroll(walker);
    let before = kinds();
    assert!(walker.press(scan, key), "{what}: a frame is drawn");
    assert_eq!(cursor(walker), to, "{what}: the cursor moved");
    assert_eq!(scroll(walker), at, "{what}: the scroll is kept");
    assert_eq!(since(before), (1, 0, 0), "{what}: the move's frame");
}

fn the_assertion() -> (&'static Built, usize, Facts) {
    let built = with_library();
    let (n, f) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    (built, n, f)
}

#[test]
fn the_move_after_a_fold_is_cursor_only() {
    reset_kinds();
    let (built, n, _) = the_assertion();
    let statement = lib_of(built).statement(n);
    let mut walker = Walker::at(built, None, 0, n);
    let (s, hyps) = (cursor(&walker).0, statement.hyps.len());
    assert_eq!(s, hyps, "the cursor starts on the conclusion");
    for _ in 0..statement.conclusion.len() {
        let (s, node) = cursor(&walker);
        if !hidden(&walker) && statement.at(s).foldable(node) && !walker.mirror().is_folded(s, node)
        {
            break;
        }
        assert!(next_node(&mut walker), "a node that can be folded");
    }
    let (s, node) = cursor(&walker);
    assert!(statement.at(s).foldable(node) && !hidden(&walker));
    let folds = |w: &Walker| match w.list.ui.state() {
        State::Theorem { folded, .. } => folded,
        other => panic!("{other:?}"),
    };
    let (before, folded) = (kinds(), folds(&walker));
    assert!(walker.press(ENTER, Key::Enter), "the fold draws");
    assert_eq!(since(before), (0, 1, 0), "the fold's frame is rows 1 to 6");
    assert_ne!(folds(&walker), folded, "the fold changed what shows");
    assert!(hidden(&walker), "the cursor's node is folded");
    moves_and_keeps(&mut walker, &statement, "after a fold");
    assert_theorem_walk("the move after a fold", (1, 1, 1), 9, 7);
}

#[test]
fn the_move_after_a_scroll_is_cursor_only() {
    reset_kinds();
    let (built, n, f) = the_assertion();
    let statement = lib_of(built).statement(n);
    let one = statement
        .hyps
        .iter()
        .position(|e| e.len() == 1)
        .expect("a hypothesis of one node");
    let mut walker = Walker::at(built, None, 0, n);
    for _ in 0..f.hyps - one {
        walker.press(LEFT, Key::Left);
    }
    assert_eq!(cursor(&walker), (one, 0));
    let at = scroll(&walker);
    let (scan, key) = if at + 6 < f.rows {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    };
    let before = kinds();
    assert!(walker.press(scan, key), "the scroll draws");
    assert_eq!(
        since(before),
        (0, 1, 0),
        "the scroll's frame is rows 1 to 6"
    );
    assert_eq!(cursor(&walker), (one, 0), "the cursor stays");
    assert_ne!(scroll(&walker), at, "the view moved");
    moves_and_keeps(&mut walker, &statement, "after a scroll");
    assert_theorem_walk("the move after a scroll", (4, 4, 1), 15, 7);
}

#[test]
fn the_move_after_a_power_downs_refresh_is_cursor_only() {
    reset_kinds();
    let (built, n, f) = the_assertion();
    let statement = lib_of(built).statement(n);
    let mut walker = Walker::at(built, None, 0, n);
    assert!(walker.press(DOWN, Key::Down), "the cursor moves");
    let (scan, key, to) = keeping_the_scroll(&mut walker, &statement);
    assert_eq!(
        walker.var("scr_patch"),
        1,
        "a cursor move leaves scr_patch 1"
    );
    walker.list.run.shell.power_down();
    let blits = walker.list.run.blits();
    let at = walker.list.run.shell.app.label("TV_TOTAL");
    walker.list.run.m().load_ram(at, &[0xFF, 0xFF]);
    let shown = walker.list.shown();
    let keys = [Key::F2, Key::Clear, key];
    for key in keys {
        walker.list.ui.press(key);
    }
    walker.list.log.extend(keys);
    let refit = walker.list.shown();
    walker.list.run.shell.expect_model(shown, refit.clone());
    let before = kinds();
    walker
        .list
        .run
        .shell
        .expect_mask(crate::frame_rig::Mask::Exact(0xFF));
    walker.tap(scan);
    walker.list.run.run_to("far_ui_blit", crate::checkrig::WAIT);
    assert_eq!(
        walker.var("scr_patch"),
        0,
        "the shell cleared scr_patch after the key that followed its refresh"
    );
    let frame = walker.list.run.frame();
    if let Err(crate::frame_rig::Found(why)) =
        walker.list.run.shell.try_check_at_blit("the refresh")
    {
        panic!("{why}");
    }
    walker.list.run.m().resume(1);
    walker.list.run.run(2_000);
    assert_eq!(walker.var16("TV_TOTAL"), f.rows, "the enter ran");
    assert_eq!(
        walker.list.run.blits(),
        blits + 1,
        "one frame for the refresh"
    );
    same_frame("the refresh", &frame, &refit);
    assert_eq!(
        cursor(&walker),
        to,
        "the key after the refresh moved the cursor"
    );
    assert_eq!(since(before), (0, 0, 1), "the refresh's frame is full");
    walker.mirror = None;
    walker.same_position("after the refresh");
    moves_and_keeps(&mut walker, &statement, "after a refresh");
    assert_theorem_walk("the move after a refresh", (2, 0, 2), 10, 8);
}
