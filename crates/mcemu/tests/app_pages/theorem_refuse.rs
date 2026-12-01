//! A refusal at each far call of a cursor-only draw on the theorem screen, the old cursor's side and
//! the new one's: the draw falls back to the full one, which sends every row and leaves scr_patch 0, and
//! the next move is cursor only again. A refused select in a body-only draw leaves that statement blank.

use crate::app::*;
use crate::checkrig::WAIT;
use crate::frame_rig::Mask;
use crate::sections_watch::region_size;
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_keys::{cursor, scroll};
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;
use mcui::data::Statement;

const ARROWS: [(u8, Key); 4] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
];

const STUBS: [&str; 3] = ["far_fm_select", "far_fm_cursor", "far_fm_pass"];

/// scr_patch values of a cursor-only draw and of a body-only one.
const CURSOR: u8 = 1;

/// The calls of each stub the key makes before the draw: the model's selects of the old and new node.
const KEY_CALLS: [u16; 3] = [2, 0, 0];
const BODY: u8 = 2;

pub fn many() -> (&'static Built, usize, Facts) {
    let built = with_library();
    let (n, f) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    (built, n, f)
}

fn opposite(scan: u8) -> (u8, Key) {
    match scan {
        UP => (DOWN, Key::Down),
        DOWN => (UP, Key::Up),
        LEFT => (RIGHT, Key::Right),
        _ => (LEFT, Key::Left),
    }
}

/// Where `key` takes the cursor inside one statement between two nodes that are not 0, from the tree.
fn inside(statement: &Statement, (s, node): (usize, usize), key: Key) -> Option<usize> {
    let expr = statement.at(s);
    let to = match key {
        Key::Up => expr.parent(node),
        Key::Down => expr.children(node).first().copied(),
        Key::Left => expr.sibling(node, false),
        _ => expr.sibling(node, true),
    };
    to.filter(|&t| t != 0 && node != 0)
}

/// A walker on the conclusion's first child and a key that moves the cursor to another node of the
/// statement, neither 0, keeping the scroll: the key's scan code and model key, the old and the new node.
pub fn ready() -> (Walker, u8, Key, (usize, usize), (usize, usize)) {
    let (built, n, _) = many();
    let statement = lib_of(built).statement(n);
    let mut walker = Walker::at(built, None, 0, n);
    assert!(walker.press(DOWN, Key::Down), "the cursor leaves node 0");
    let old = cursor(&walker);
    assert_ne!(old.1, 0);
    let at = scroll(&walker);
    for (scan, key) in ARROWS {
        if let Some(to) = inside(&statement, old, key)
            && walker.mirror().followed(old.0, to, at) == at
        {
            return (walker, scan, key, old, (old.0, to));
        }
    }
    panic!("no key moves the cursor between two nodes and keeps the scroll");
}

/// What a key drew, read where the draw has ended and the blit has not run.
pub struct Drawn {
    pub frame: Vec<u8>,
    pub patch: u8,
    /// The calls of each stub of `STUBS` when the draw began.
    pub at_draw: [u16; 3],
    pub after: [u16; 3],
    /// The text rows of the frame buffer written from the draw's entry to the blit, bit r for row r.
    pub rows: u8,
}

/// Taps `scan`, runs to the blit under the mask `mask` and lets the rig check the frame there.
pub fn drawn(walker: &mut Walker, scan: u8, key: Key, mask: Mask) -> Drawn {
    let list = &mut walker.list;
    tap(list, scan);
    list.ui.press(key);
    list.log.push(key);
    list.run.shell.expect_mask(mask);
    list.run.run_to("theorem_draw", WAIT);
    let at_draw = [0, 1, 2].map(|slot| list.fail_calls(slot));
    list.run.m().take_writes();
    list.run.m().watch_writes(0x8000, 0x8000);
    list.run.run_to("far_ui_blit", WAIT);
    let writes = list.run.m().take_writes();
    list.run.m().unwatch_writes();
    let (base, size) = {
        let app = &list.run.shell.app;
        (app.label("UI_FRAME"), region_size(app, "UI_FRAME"))
    };
    let rows = writes
        .iter()
        .filter(|w| (base..base + size).contains(&w.addr))
        .fold(0u8, |rows, w| {
            let row = usize::from(w.addr - base) / 96;
            assert!(row < 8, "a write past the frame's last row");
            rows | 1 << row
        });
    let after = [0, 1, 2].map(|slot| list.fail_calls(slot));
    let frame = list.run.frame();
    let patch = list.var("scr_patch");
    if let Err(crate::frame_rig::Found(why)) = list.run.shell.try_check_at_blit("the draw") {
        panic!("{why}");
    }
    list.run.m().resume(1);
    list.run.run(300_000);
    Drawn {
        frame,
        patch,
        at_draw,
        after,
        rows,
    }
}

pub fn arm(walker: &mut Walker, refuse: Option<(usize, u8)>) {
    for (slot, stub) in STUBS.iter().enumerate() {
        match refuse {
            Some((s, call)) if s == slot => {
                walker.list.fail_at(slot, stub, call, 0x70 + slot as u8)
            }
            _ => walker.list.fail_at(slot, stub, 255, 1),
        }
    }
}

pub fn cursor_mask(walker: &mut Walker, from: (usize, usize), to: (usize, usize)) -> Mask {
    let at = scroll(walker);
    let mirror = walker.mirror();
    Mask::Exact(cursor_rows(mirror, from.0, from.1, at) | cursor_rows(mirror, to.0, to.1, at))
}

#[test]
fn an_unrefused_cursor_only_draw_calls_each_stub_once_per_side() {
    reset_kinds();
    let (mut walker, scan, key, old, new) = ready();
    assert_eq!(old.0, new.0, "one statement");
    arm(&mut walker, None);
    let mask = cursor_mask(&mut walker, old, new);
    let Mask::Exact(rows) = mask else {
        unreachable!()
    };
    assert_ne!(rows, 0xFF);
    let drawn = drawn(&mut walker, scan, key, mask);
    let want = walker.list.shown();
    same_frame("the move", &drawn.frame, &want);
    assert_eq!(drawn.patch, CURSOR, "the key stores the cursor-only patch");
    let draw: Vec<u16> = (0..3).map(|i| drawn.after[i] - drawn.at_draw[i]).collect();
    println!(
        "the key's calls before the draw (select, cursor, pass): {:?}, the draw's: {draw:?}",
        drawn.at_draw
    );
    assert_eq!(draw, [2, 2, 2], "the draw's calls of select, cursor, pass");
    assert_eq!(drawn.at_draw, KEY_CALLS, "the key's calls before the draw");
}

#[test]
fn a_refusal_at_each_stub_on_each_side_of_a_cursor_only_draw_sends_the_full_frame_and_the_next_move_is_cursor_only()
 {
    let (mut cases, mut forced) = (0, 0);
    for (slot, stub) in STUBS.iter().enumerate() {
        for side in [1u8, 2] {
            let (mut walker, scan, key, old, new) = ready();
            let at = format!(
                "{stub} on the {} side",
                ["old", "new"][usize::from(side) - 1]
            );
            let call = KEY_CALLS[slot] as u8 + side;
            arm(&mut walker, Some((slot, call)));
            let drawn = drawn(&mut walker, scan, key, Mask::Exact(0xFF));
            let want = walker.list.shown();
            assert_eq!(
                drawn.at_draw[slot], KEY_CALLS[slot],
                "{at}: the key's own calls"
            );
            assert!(
                walker.list.fail_calls(slot) >= u16::from(call),
                "{at}: the refused call ran"
            );
            same_frame(&at, &drawn.frame, &want);
            assert_eq!(drawn.patch, 0, "{at}: scr_patch at the blit");
            walker.list.run.shell.clear_refusals();
            for s in 0..3 {
                walker.list.disarm(s);
            }
            let (back, model) = opposite(scan);
            assert_eq!(cursor(&walker), new, "{at}: the model's cursor");
            reset_kinds();
            assert!(walker.press(back, model), "{at}: the next move draws");
            assert_eq!(cursor(&walker), old);
            let (cursor_only, body, ..) = walk_frames();
            assert_eq!((cursor_only, body), (1, 0), "{at}: the next move's frame");
            assert_eq!(walker.var("scr_patch"), CURSOR, "{at}: cursor only again");
            forced += crate::frame_rig::thread_counts().forced;
            cases += 1;
        }
    }
    assert_eq!(cases, 6);
    assert_eq!(forced, 6, "forced full draws: one next move for each case");
}

/// The text rows of the model's window that statement `s` has a row in.
fn blank_rows(frame: &mut [u8], rows: std::ops::Range<usize>, scroll: usize) {
    for row in rows {
        let text = (row + 1)
            .checked_sub(scroll)
            .filter(|r| (1..=6).contains(r));
        if let Some(text) = text {
            frame[8 * text * 12..8 * (text + 1) * 12].fill(0);
        }
    }
}

/// How many LEFTs from the conclusion's first press move the view, the first one that does being
/// a body-only draw.
pub fn lefts_to_scroll() -> usize {
    let (built, n, _) = many();
    let mut walker = Walker::at(built, None, 0, n);
    for k in 1..=30 {
        let at = scroll(&walker);
        assert!(walker.press(LEFT, Key::Left));
        if scroll(&walker) != at {
            return k;
        }
    }
    panic!("no LEFT scrolls");
}

#[test]
fn a_refused_select_in_a_body_only_draw_leaves_that_statement_blank_and_sends_rows_1_to_6() {
    reset_kinds();
    let (built, n, _) = many();
    let lefts = lefts_to_scroll();
    let prepare = || {
        let mut walker = Walker::at(built, None, 0, n);
        for _ in 1..lefts {
            assert!(walker.press(LEFT, Key::Left));
        }
        walker
    };
    let mut walker = prepare();
    arm(&mut walker, None);
    let counted = drawn(&mut walker, LEFT, Key::Left, Mask::Exact(0x7E));
    assert_eq!(counted.patch, BODY, "the scroll is a body-only draw");
    let total = walker.list.fail_calls(0);
    assert!(total > counted.at_draw[0] + 2, "{total} selects");
    let mut walker = prepare();
    arm(&mut walker, Some((0, total as u8)));
    let before = scroll(&walker);
    let frame = drawn(&mut walker, LEFT, Key::Left, Mask::Exact(0x7E));
    assert_ne!(scroll(&walker), before, "the view moved");
    assert_eq!(
        walker.list.fail_calls(0),
        total,
        "the last select was refused"
    );
    assert_eq!(frame.patch, BODY, "no fallback to the full draw");
    let want = walker.list.shown();
    let (starts, rows) = walker.mirror().starts();
    let at = scroll(&walker);
    let s = (0..starts.len())
        .rev()
        .find(|&s| starts[s] < at + 6)
        .expect("a statement in the window");
    let end = starts.get(s + 1).copied().unwrap_or(rows);
    let mut blank = want.clone();
    blank_rows(&mut blank, starts[s]..end, at);
    assert_ne!(blank, want, "the statement had rows to blank");
    same_frame("select refused in a body-only draw", &frame.frame, &blank);
    assert_eq!(
        crate::frame_rig::thread_counts().forced,
        31,
        "forced full draws"
    );
}
