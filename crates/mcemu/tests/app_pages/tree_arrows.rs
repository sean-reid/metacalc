//! The arrows of the Tree view through the shell: each is taken by the model and the app, and every frame the app draws, the
//! key's and then one for each formula still to come, is the model's settled frame with the formulas not yet drawn cleared
//! (`composed_mask`), after the rows a mirror of the header's rules says are kept, new or waiting.

use crate::frame_rig::{Mask, set_forced_draw};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::*;
use crate::try_pending::live_frame_of;
use crate::try_screen::KIND_TRY;
use crate::try_tree::both;
use crate::ui_support::same_frame;
use mcui::{Key, Standing, State};

/// The frame byte that is 1 while the key row shows Go.
pub const GO: usize = 11;
/// The patches of a move inside the window (plus the old cursor's row, and 8 when the key row changes) and of a scroll (plus the
/// rows, and 8 when they move down): values the idle patches ($10 to $15, $30 to $35), the other views' (1 to 10) and the scroll
/// form (80h) never hold.
pub const PATCH_MOVE: u8 = 0x40;
pub const PATCH_KEYS: u8 = 8;
pub const PATCH_SCROLL: u8 = 0x50;

/// What one arrow did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The cursor did not move: nothing is drawn.
    Stayed,
    /// The cursor moved inside the window.
    Inside,
    /// The first row shown moved by this many rows, up (positive: the rows move up) or down, less than the window.
    Scrolled(i32),
    /// The first row shown moved by the window or more: the key's frame.
    Page,
}

/// The arrow's outcome and what the app did after the key's frame: the formulas its idle calls drew.
#[derive(Debug)]
pub struct Moved {
    pub kind: Kind,
    pub formulas: usize,
    /// The rows of the window waiting for a formula when the key arrived (the app draws on while the OS sees the key), and how
    /// many of them stay in the window.
    pub waiting_before: usize,
    pub waiting_kept: usize,
    pub go_changed: bool,
    pub from: (usize, usize),
    pub to: (usize, usize),
}

fn window_bits(shown: usize) -> u8 {
    ((1u16 << shown) - 1) as u8
}

fn open(outline: &Outline, at: usize) -> bool {
    outline.rows[at].1 == Standing::Open
}

/// The rows of the new window with a formula drawn when the first row shown moved by `shift`: the old rows' that stay in it
/// (a kept row is not drawn again) and none of the rows that came in.
fn kept(drawn: u8, shift: i32) -> u8 {
    match shift {
        0 => drawn,
        s if s >= WINDOW as i32 || -s >= WINDOW as i32 => 0,
        s if s > 0 => drawn >> s,
        s => (drawn << -s) & window_bits(WINDOW),
    }
}

/// `scan`, the model's `key`: the key's frame and each idle frame after it against the composed ones, the frame bytes after
/// each, the patches, and the rows each blit sent.
#[track_caller]
pub fn arrow(w: &mut Walker, scan: u8, key: Key, what: &str) -> Moved {
    let _plain = set_forced_draw(false);
    let before = live_frame_of(&mut w.list);
    assert_eq!(
        (before[0], before[VIEW]),
        (KIND_TRY, TREE),
        "{what}: the Tree view"
    );
    let (at0, top0) = (usize::from(before[AT]), usize::from(before[TOP]));
    let was = Outline::of(&w.list.ui, top0);
    assert_eq!(
        before[GO],
        u8::from(open(&was, at0)),
        "{what}: the key row shows Go on an open row only, before the key"
    );
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    let State::Proving { selected: at1, .. } = w.list.ui.state() else {
        panic!("{what}: the proving screen");
    };
    let top1 = reveal(top0, at1);
    let now = Outline::of(&w.list.ui, top1);
    pause(w);
    if at1 == at0 {
        let blits = w.list.run.blits();
        tap(&mut w.list, scan);
        w.list.run.run(300_000);
        assert_eq!(
            w.list.run.blits(),
            blits,
            "{what}: the cursor stays and nothing is drawn"
        );
        assert_eq!(
            live_frame_of(&mut w.list),
            before,
            "{what}: the frame is as it was"
        );
        return Moved {
            kind: Kind::Stayed,
            formulas: 0,
            waiting_before: 0,
            waiting_kept: 0,
            go_changed: false,
            from: (at0, top0),
            to: (at1, top1),
        };
    }
    let shift = top1 as i32 - top0 as i32;
    let go_changed = open(&was, at0) != open(&now, at1);
    let (kind, patch, mask) = match shift {
        0 => (
            Kind::Inside,
            PATCH_MOVE + (at0 - top0) as u8 + if go_changed { PATCH_KEYS } else { 0 },
            Mask::Exact(1 << (at0 - top0 + 1) | 1 << (at1 - top1 + 1) | u8::from(go_changed) << 7),
        ),
        s if s.unsigned_abs() as usize >= WINDOW => (Kind::Page, 0, Mask::Full),
        s => (
            Kind::Scrolled(s),
            PATCH_SCROLL + s.unsigned_abs() as u8 + if s < 0 { 8 } else { 0 },
            Mask::Exact(0x7F | u8::from(go_changed) << 7),
        ),
    };
    let label = label_of(w);
    let patch_at = w.list.run.shell.app.label("scr_patch");
    tap(&mut w.list, scan);
    let at_the_key = live_frame_of(&mut w.list);
    assert_eq!(
        (at_the_key[AT], at_the_key[TOP]),
        (at0 as u8, top0 as u8),
        "{what}: nothing moved the cursor before the key"
    );
    let waiting0 = at_the_key[BITS] & window_bits(was.shown());
    let waiting_before = waiting0.count_ones() as usize;
    let waiting_kept = (kept(waiting0, shift) & window_bits(now.shown())).count_ones() as usize;
    let drawn0 = !waiting0 & window_bits(was.shown());
    let drawn1 = kept(drawn0, shift) & window_bits(now.shown());
    w.list.run.reach_blit();
    let live = live_frame_of(&mut w.list);
    assert_eq!(
        (live[AT], live[TOP], live[GO]),
        (at1 as u8, top1 as u8, u8::from(open(&now, at1))),
        "{what}: the cursor, the first row shown and Go after the key"
    );
    assert_eq!(
        live[BITS],
        !drawn1 & window_bits(now.shown()),
        "{what}: the rows waiting after the key"
    );
    assert_eq!(
        w.list.run.peek(patch_at, 1)[0],
        patch,
        "{what}: the key's patch"
    );
    w.list.run.shell.expect_mask(mask);
    let frame = w.list.run.pass_blit();
    same_frame(
        &format!("{what}: the key's frame"),
        &frame,
        &composed_mask(&label, &now, &want, drawn1),
    );
    let waiting: Vec<usize> = (0..now.shown()).filter(|i| drawn1 >> i & 1 == 0).collect();
    let mut drawn = drawn1;
    for (n, &row) in waiting.iter().enumerate() {
        let last = n + 1 == waiting.len();
        w.list.run.reach_blit();
        drawn |= 1 << row;
        let live = live_frame_of(&mut w.list);
        assert_eq!(
            live[BITS],
            !drawn & window_bits(now.shown()),
            "{what}: the rows waiting after formula {n}"
        );
        let patch = PATCH + row as u8 + if last { PATCH_TITLE } else { 0 };
        assert_eq!(
            w.list.run.peek(patch_at, 1)[0],
            patch,
            "{what}: the patch of formula {n}"
        );
        w.list
            .run
            .shell
            .expect_mask(Mask::Exact(1 << (row + 1) | u8::from(last)));
        let frame = w.list.run.pass_blit();
        same_frame(
            &format!("{what}: formula {n}, row {row}"),
            &frame,
            &composed_mask(&label, &now, &want, drawn),
        );
    }
    w.list.run.run(300_000);
    tree_scan(&mut w.list, what);
    let (got, settled) = (w.list.run.frame(), w.list.shown());
    same_frame(&format!("{what}: settled"), &got, &settled);
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}");
    assert_eq!(
        waiting.len(),
        now.shown() - (drawn1.count_ones() as usize),
        "{what}: a formula for each row that waits after the key"
    );
    Moved {
        kind,
        formulas: waiting.len(),
        waiting_before,
        waiting_kept,
        go_changed,
        from: (at0, top0),
        to: (at1, top1),
    }
}

/// F5 on the app and the model, left after the key's frame and `formulas` of the fill, the rest still waiting.
#[track_caller]
pub fn open_partway(w: &mut Walker, what: &str, formulas: usize) -> Fill {
    crate::try_pending::follow_scan(&mut w.list, what);
    w.list.ui.press(Key::F5);
    w.list.log.push(Key::F5);
    let want = w.list.shown();
    pause(w);
    tap(&mut w.list, F5);
    follow_fill_part(w, &want, what, false, formulas)
}

/// The key's code on the app for the model's arrow.
pub fn scan_of(key: Key) -> u8 {
    match key {
        Key::Up => UP,
        Key::Down => DOWN,
        Key::Left => LEFT,
        Key::Right => RIGHT,
        other => panic!("{other:?} is not an arrow"),
    }
}

/// Presses each of `keys` and returns what each did.
#[track_caller]
pub fn walk(w: &mut Walker, keys: &[Key], what: &str) -> Vec<Moved> {
    keys.iter()
        .enumerate()
        .map(|(i, &key)| {
            let moved = arrow(w, scan_of(key), key, &format!("{what}: {key:?} {}", i + 1));
            println!(
                "{what}: {key:?} {:?} to {:?}, {} formulas",
                moved.from, moved.to, moved.formulas
            );
            moved
        })
        .collect()
}

fn kinds(moves: &[Moved]) -> Vec<Kind> {
    moves.iter().map(|m| m.kind).collect()
}

fn count(moves: &[Moved], what: impl Fn(&Kind) -> bool) -> usize {
    kinds(moves).iter().filter(|k| what(k)).count()
}

/// The path over 16 rows, each arrow at the top, in the middle and at the bottom: the cursor and first row shown before each
/// key are in the comment.
fn arrows_over_a_long_tree(real: bool) {
    use Key::{Down, Left, Right, Up};
    let (mut w, _) =
        crate::try_goals::opened_with(real, "t0", &crate::try_goals::steps(&[("r6", 15)]));
    let fill = open_tree(&mut w, "the chain");
    assert_eq!(
        (fill.outline.rows.len(), fill.outline.at, fill.outline.top),
        (16, 15, 10)
    );
    let keys = [
        Down, Right, Up, Up, Right, Left, Right, Left, Left, Right, Up, Right, Left, Down, Left,
        Up, Up, Up, Up, Left, Down, Left, Right, Right, Right, Down, Up, Left,
    ];
    let moves = walk(&mut w, &keys, "long tree");
    let stays: Vec<(Key, (usize, usize))> = keys
        .iter()
        .zip(&moves)
        .filter(|(_, m)| m.kind == Kind::Stayed)
        .map(|(&k, m)| (k, m.from))
        .collect();
    assert_eq!(
        stays,
        [
            (Down, (15, 10)),
            (Right, (15, 10)),
            (Up, (0, 0)),
            (Left, (0, 0)),
            (Down, (15, 10))
        ],
        "every arrow stays at the end it cannot leave"
    );
    for key in [Up, Down, Left, Right] {
        let inside = keys
            .iter()
            .zip(&moves)
            .filter(|(k, m)| **k == key && m.kind == Kind::Inside)
            .count();
        assert!(
            inside >= 1,
            "{key:?} moves inside the window at least once, the capped Left and Right included"
        );
    }
    for shift in [1, 3, 5, -1, -2, -5] {
        assert!(
            moves.iter().any(|m| m.kind == Kind::Scrolled(shift)),
            "a scroll by {shift} rows"
        );
    }
    assert_eq!(count(&moves, |k| *k == Kind::Page), 2, "a page each way");
    for m in &moves {
        let kept = match m.kind {
            Kind::Scrolled(s) => WINDOW - s.unsigned_abs() as usize,
            _ => 0,
        };
        let drawn = match m.kind {
            Kind::Stayed => 0,
            Kind::Inside => 0,
            Kind::Scrolled(s) => s.unsigned_abs() as usize,
            Kind::Page => WINDOW,
        };
        assert_eq!(
            m.formulas, drawn,
            "{m:?}: the idle calls drew the {drawn} rows that came in and no kept row again ({kept} kept)"
        );
    }
}

/// A move with rows still waiting: before the first formula and between two (after the last is the walk above). The app draws on
/// while the reference OS takes in the key, so there the rows waiting when the key arrived are counted, not assumed.
fn moves_while_rows_wait(real: bool) {
    use Key::{Left, Up};
    let chain =
        || crate::try_goals::opened_with(real, "t0", &crate::try_goals::steps(&[("r6", 15)])).0;
    let mut w = chain();
    open_partway(&mut w, "before the first formula", 0);
    assert_eq!(
        live_frame_of(&mut w.list)[BITS],
        0b11_1111,
        "all six rows wait"
    );
    let up = arrow(&mut w, UP, Up, "Up before the first formula");
    assert_eq!(up.kind, Kind::Inside);
    assert_eq!(
        up.formulas, up.waiting_before,
        "a move draws no formula: each row that waited gets its own idle call"
    );
    assert!(up.waiting_before >= 1 && (real || up.waiting_before == 6));
    let mut w = chain();
    open_partway(&mut w, "before the first formula", 0);
    let left = arrow(&mut w, LEFT, Left, "Left before the first formula");
    assert_eq!(left.kind, Kind::Scrolled(-1));
    assert_eq!(
        left.formulas,
        left.waiting_kept + 1,
        "the rows kept that waited, and the one that came in"
    );
    assert!(
        real || (left.waiting_before, left.formulas) == (6, 6),
        "five rows wait still and one came in"
    );
    let mut w = chain();
    let part = open_partway(&mut w, "between two formulas", 2);
    assert_eq!(part.partial(), 2);
    let left = arrow(&mut w, LEFT, Left, "Left between two formulas");
    assert_eq!(left.kind, Kind::Scrolled(-1));
    assert_eq!(left.formulas, left.waiting_kept + 1);
    assert!(left.waiting_before <= 4 && left.waiting_kept < left.waiting_before + 1);
    assert!(
        real || (left.waiting_before, left.waiting_kept, left.formulas) == (4, 3, 4),
        "rows 0 and 1 are drawn and kept, three of the four waiting stay and one came in: four formulas, not six"
    );
    let mut w = chain();
    open_partway(&mut w, "between two formulas", 4);
    let up = arrow(&mut w, UP, Up, "Up between two formulas");
    assert_eq!(up.kind, Kind::Inside);
    assert_eq!(up.formulas, up.waiting_before);
    assert!(
        real || up.waiting_before == 2,
        "two rows still wait and no move draws a formula"
    );
}

/// A tree of exactly six rows holds the window whole, one of seven scrolls at its boundary rows.
fn trees_of_six_and_seven_rows(real: bool) {
    use Key::{Down, Left, Right, Up};
    let (mut w, _) =
        crate::try_goals::opened_with(real, "t0", &crate::try_goals::steps(&[("r6", 5)]));
    let fill = open_tree(&mut w, "six rows");
    assert_eq!(
        (fill.outline.rows.len(), fill.outline.at, fill.outline.top),
        (6, 5, 0)
    );
    let keys = [
        Down, Right, Up, Left, Up, Left, Down, Right, Down, Up, Right,
    ];
    let six = walk(&mut w, &keys, "six rows");
    assert!(
        six.iter()
            .all(|m| matches!(m.kind, Kind::Stayed | Kind::Inside)),
        "a window that holds the tree never scrolls: {:?}",
        kinds(&six)
    );
    assert_eq!(count(&six, |k| *k == Kind::Inside), 6);
    assert_eq!(count(&six, |k| *k == Kind::Stayed), 5);
    let (mut w, _) =
        crate::try_goals::opened_with(real, "t0", &crate::try_goals::steps(&[("r6", 6)]));
    let fill = open_tree(&mut w, "seven rows");
    assert_eq!(
        (fill.outline.rows.len(), fill.outline.at, fill.outline.top),
        (7, 6, 1)
    );
    let up_to_the_top = [Up, Up, Up, Up, Up, Up];
    let seven = walk(&mut w, &up_to_the_top, "seven rows up");
    assert_eq!(
        kinds(&seven),
        [
            Kind::Inside,
            Kind::Inside,
            Kind::Inside,
            Kind::Inside,
            Kind::Inside,
            Kind::Scrolled(-1)
        ],
        "row 1 is the window's first: the move to row 0 scrolls"
    );
    let down = walk(&mut w, &[Down, Down, Down, Down, Down], "seven rows down");
    assert!(
        down.iter().all(|m| m.kind == Kind::Inside),
        "rows 0 to 5 are the window"
    );
    let live = live_frame_of(&mut w.list);
    assert_eq!(
        (live[AT], live[TOP]),
        (5, 0),
        "the cursor on the window's last row, row 5, the tree's row 6 below it"
    );
    let across = walk(&mut w, &[Down], "row 5 to row 6");
    assert_eq!(across[0].kind, Kind::Scrolled(1));
    assert_eq!((across[0].to), (6, 1));
    let back = walk(&mut w, &[Left, Right], "seven rows by a page");
    assert_eq!(kinds(&back), [Kind::Scrolled(-1), Kind::Scrolled(1)]);
}

/// Go's label follows the cursor over rows that are open, done and partly done: a tree of seven rows, every arrow's frame the
/// model's, and the key row sent exactly when the label changes.
fn go_follows_the_cursor(real: bool) {
    use Key::{Down, Up};
    use Standing::{Done, Open, Partial};
    let (mut w, n) = crate::try_aply::settled_try(real, "tmp");
    crate::try_aply::aply(&mut w, n, "ax-mp");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter), "Use closes a goal");
    crate::try_aply::aply(&mut w, n, "ax-mp");
    crate::try_aply::aply(&mut w, n, "ax-mp");
    open_tree(&mut w, "seven rows");
    let rows: Vec<Standing> = crate::try_tree::standings(&w);
    assert_eq!(rows.len(), 7, "{rows:?}");
    for standing in [Open, Done, Partial] {
        assert!(rows.contains(&standing), "a {standing:?} row: {rows:?}");
    }
    let mut keys = vec![Up; rows.len()];
    keys.extend(vec![Down; rows.len()]);
    keys.extend(vec![Up; rows.len()]);
    let moves = walk(&mut w, &keys, "Go");
    let open_at = |row: usize| rows[row] == Open;
    let (mut went_dark, mut lit_up, mut kept) = (0, 0, 0);
    for m in moves.iter().filter(|m| m.kind != Kind::Stayed) {
        match (open_at(m.from.0), open_at(m.to.0)) {
            (true, false) => went_dark += 1,
            (false, true) => lit_up += 1,
            _ => kept += 1,
        }
        assert_eq!(m.go_changed, open_at(m.from.0) != open_at(m.to.0), "{m:?}");
    }
    assert!(
        went_dark >= 2 && lit_up >= 2 && kept >= 2,
        "{went_dark} {lit_up} {kept}"
    );
    assert!(
        moves.iter().any(|m| matches!(m.kind, Kind::Scrolled(_))),
        "the window scrolled on seven rows"
    );
    assert!(
        moves.iter().any(|m| rows[m.to.0] == Done) && moves.iter().any(|m| rows[m.from.0] == Done),
        "the cursor entered and left a done row"
    );
}

both!(
    long_stub, long_real, arrows_over_a_long_tree;
    waiting_stub, waiting_real, moves_while_rows_wait;
    small_stub, small_real, trees_of_six_and_seven_rows;
    go_stub, go_real, go_follows_the_cursor;
);

/// Every value the Try screen stores in scr_patch, written from the headers' rules (screen_try_part.inc, screen_try_tree.inc and
/// screen_try_tree_move.inc) and not read from the Z80: the Tree view's must not meet another's, and must lie between the scan's
/// (to 10) and the scroll form (80h and up), which is where try_part sends them.
#[test]
fn the_tree_views_patches_meet_no_other_value() {
    let old: Vec<u8> = (1..=10u8)
        .chain((1..=3u8).flat_map(|n| {
            (0..=4u8).flat_map(move |row| [0x80 | n << 4 | row, 0xC0 | n << 4 | row])
        }))
        .collect();
    let idle: Vec<u8> = (0..6u8)
        .flat_map(|row| [PATCH + row, PATCH + PATCH_TITLE + row])
        .collect();
    let moves: Vec<u8> = (0..6u8)
        .flat_map(|row| [PATCH_MOVE + row, PATCH_MOVE + PATCH_KEYS + row])
        .collect();
    let scrolls: Vec<u8> = (1..=5u8)
        .flat_map(|n| [PATCH_SCROLL + n, PATCH_SCROLL + 8 + n])
        .collect();
    let tree: Vec<u8> = [idle, moves, scrolls].concat();
    assert_eq!(
        (old.len(), tree.len()),
        (10 + 3 * 5 * 2, 12 + 12 + 10),
        "the values counted"
    );
    for v in &tree {
        assert!(!old.contains(v), "{v:#04x} is another view's patch");
        assert!(
            (0x10..0x80).contains(v),
            "{v:#04x} is not between the scan's patches (to 10) and the scroll form (80h)"
        );
    }
    let mut all = tree.clone();
    all.sort_unstable();
    all.dedup();
    assert_eq!(
        all.len(),
        tree.len(),
        "no two of the Tree view's values are one"
    );
}
