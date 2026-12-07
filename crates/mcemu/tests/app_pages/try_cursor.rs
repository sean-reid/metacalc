//! The cursor of the Try screen's candidate list, through the shell: every arrow from the top, the middle, the last row
//! found and the 200th, settled and while the list fills, each frame the model's with its list cut to the rows found
//! and the blit sending exactly the rows the partial draw wrote (app/src/screen_try_part.inc). A thousand rules that the bytes of `b3`'s goal refuse
//! stand in front of it, so its first row comes in the fourth slice, and the library holds goals of one and two rows.
//! Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_part::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::ui_support::same_frame;
use mcui::Key;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const WIDE: &str = "( ( ( ph -> ps ) -> ( ps -> ph ) ) -> ( ( ps -> ph ) -> ( ph -> ps ) ) )";
const CAP: usize = 200;
const PADS: usize = 1000;
const ARROWS: [(u8, Key); 4] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
];

/// `nil` has no candidate. `n001` to `n200` fit no goal of the others. `g0` to `g5` are rules whose conclusion is a
/// variable, so they fit every goal. `s1` and `s2` have six candidates, a one row and a two row goal, two hypotheses
/// each; `b1` and `b2` come after 205 more rules and have the 200 the list holds. `b3` has the same list but its root
/// has 1000 rules in front that its bytes refuse, so its first three slices, 256 units each, find no row.
fn statements() -> String {
    let mut out = String::from("nil $p |- ( ph <-> ps ) $= wph $.\n");
    for i in 1..=200 {
        out += &format!("n{i:03} $p |- ( ph <-> ps ) $= wph $.\n");
    }
    out += "g0 $a |- ps $.\n\
         ${ g1.1 $e |- ( ph -> ps ) $. g1 $a |- ps $. $}\n\
         ${ g2.1 $e |- ( ph -> ps ) $. g2.2 $e |- ( ps -> ph ) $. g2 $a |- ps $. $}\n\
         ${ g3.1 $e |- ( ph -> ps ) $. g3.2 $e |- ( ps -> ph ) $. g3.3 $e |- ( ph -> ph ) $. g3 $a |- ps $. $}\n\
         ${ g4.1 $e |- ( ph -> ps ) $. g4.2 $e |- ( ps -> ph ) $. g4.3 $e |- ( ph -> ph ) $. g4.4 $e |- ( ps -> ps ) $.\n\
            g4 $a |- ps $. $}\n\
         ${ g5.1 $e |- ( ph -> ps ) $. g5.2 $e |- ( ps -> ph ) $. g5.3 $e |- ( ph -> ph ) $. g5.4 $e |- ( ps -> ps ) $.\n\
            g5.5 $e |- ( ph -> ( ps -> ph ) ) $. g5 $a |- ps $. $}\n";
    let two = |name: &str, goal: &str| {
        format!(
            "${{ {name}.1 $e |- ( ph -> ps ) $. {name}.2 $e |- ( ps -> ph ) $. {name} $p |- {goal} $= wph $. $}}\n"
        )
    };
    out += &two("s1", "( ch -> ch )");
    out += &two("s2", WIDE);
    for i in 1..=205 {
        out += &format!("m{i:03} $a |- ps $.\n");
    }
    out += &two("b1", "( ch -> ch )");
    out += &two("b2", WIDE);
    for i in 1..=PADS {
        out += &format!("w{i:03} $a |- ( ( ph -> ps ) /\\ ps ) $.\n");
    }
    out += &two("b3", "( ch /\\ ch )");
    out
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-cursor", &crate::fixture::custom(&statements())))
}

pub fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// Try on `name`, at the landing frame: no row found yet and the scan not begun.
pub fn try_of(real: bool, name: &str) -> Walker {
    let mut w = opened(built(), real, number(name));
    assert!(w.key(F4, Key::F4), "Try draws");
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    w
}

/// The Candidates view's cursor and first shown in the app's frame.
pub fn cursor(w: &mut Walker) -> (usize, usize) {
    let f = live_frame(w);
    (usize::from(f[12]), usize::from(f[13]))
}

/// One slice of the scan that draws: the model told how far it is, the frame compared with its and the rows the blit
/// sends the ones the header's rules give. Returns the rows found and whether the scan ended.
#[track_caller]
pub fn step_scan(w: &mut Walker, was: (u8, bool)) -> (u8, bool, bool) {
    let (found, done, mark, _) = step_scan_patch(w, was);
    (found, done, mark)
}

/// `step_scan`, and the patch the slice stored for its frame.
#[track_caller]
pub fn step_scan_patch(w: &mut Walker, was: (u8, bool)) -> (u8, bool, bool, u8) {
    let list = &mut w.list;
    let before = list.shown();
    list.run.reach_blit();
    let patch = list.run.peek(list.run.shell.app.label("scr_patch"), 1)[0];
    let (found, done, mark) = scan_state(list).expect("a settled Try screen");
    let place = place(list).expect("a goal");
    list.ui
        .set_filling(if done { None } else { Some(usize::from(found)) });
    list.ui.set_filling_mark(mark);
    let want = list.shown();
    let mut rows = 0u8;
    if mark != was.1 {
        rows |= 1;
    }
    if found > was.0 {
        let at = usize::from(found) - 1;
        if at >= place.top && at - place.top < place.page() {
            rows |= 1 << place.row_of(at, place.top);
        }
    }
    if done && found == 0 {
        rows |= list_rows(place.rows);
    }
    assert_ne!(rows, 0, "a frame with nothing to draw");
    list.run.shell.expect_model(before, want.clone());
    list.run.shell.expect_mask(Mask::Exact(rows));
    let frame = list.run.pass_blit();
    same_frame(
        &format!("scan frame at {found} rows, mark {mark}"),
        &frame,
        &want,
    );
    (found, done, mark, patch)
}

/// An arrow while the scan runs, pressed where the scan stands after the blit `now` describes. The key may reach scr_key
/// after a slice that drew another row, so the model is told the rows found when it did, which the scan state says.
/// Returns whether it drew, the rows found and the cursor at the key.
#[track_caller]
pub fn key_while_filling(
    w: &mut Walker,
    now: &mut (u8, bool),
    scan: u8,
    key: Key,
) -> (bool, u8, usize) {
    let list = &mut w.list;
    let place = place(list);
    crate::theorem_rig::tap(list, scan);
    let (found, done, mark) = scan_state(list).expect("a settled Try screen");
    assert!(!done && found >= now.0, "the scan goes on");
    list.ui.set_filling(Some(usize::from(found)));
    list.ui.set_filling_mark(mark);
    let before = list.shown();
    let at = place.map_or(0, |p| p.at);
    list.ui.press(key);
    list.log.push(key);
    if let Some(mask) = mask(place, scan, &list.ui.state()) {
        list.run.shell.expect_mask(mask);
    }
    *now = (found, mark);
    let want = list.shown();
    if want == before {
        let patch = list.run.peek(list.run.shell.app.label("scr_patch"), 1)[0];
        assert_eq!(patch, 0, "a key that moves nothing stores no patch");
        return (false, found, at);
    }
    list.run.shell.expect_model(before, want.clone());
    let frame = list.run.next_blit();
    same_frame(&format!("after {scan:02X} at {found} rows"), &frame, &want);
    (true, found, at)
}

fn rows_of(name: &str) -> usize {
    shape(&lib_of(built()), number(name)).0
}

fn settled_moves(real: bool) -> BTreeMap<(usize, Move), usize> {
    let mut tally = BTreeMap::new();
    for name in ["s1", "s2"] {
        assert_eq!(rows_of(name), if name == "s1" { 1 } else { 2 });
        for (scan, key) in ARROWS {
            for start in 0..6 {
                let mut w = try_of(real, name);
                follow_scan(&mut w.list, "the list fills");
                for _ in 0..start {
                    assert!(w.key(DOWN, Key::Down));
                }
                let (at, _) = cursor(&mut w);
                assert_eq!(at, start);
                crate::try_part_frames::step(&mut w, scan, key, &mut tally);
            }
        }
    }
    tally
}

/// The 200 rows of `name` walked: each arrow at the top where it moves nothing, the middle, and the last row, then back.
fn long_walk(real: bool, name: &str) -> BTreeMap<(usize, Move), usize> {
    let mut tally = BTreeMap::new();
    let mut w = try_of(real, name);
    follow_scan(&mut w.list, "the list fills");
    let at = |w: &mut Walker| cursor(w).0;
    let mut go = |w: &mut Walker, scan, key| crate::try_part_frames::step(w, scan, key, &mut tally);
    assert!(
        !go(&mut w, UP, Key::Up) && !go(&mut w, LEFT, Key::Left),
        "the top"
    );
    for _ in 0..3 {
        assert!(go(&mut w, DOWN, Key::Down));
    }
    for (scan, key) in [
        (RIGHT, Key::Right),
        (LEFT, Key::Left),
        (UP, Key::Up),
        (DOWN, Key::Down),
    ] {
        assert!(go(&mut w, scan, key), "the first rows");
    }
    while at(&mut w) < CAP / 2 {
        assert!(go(&mut w, RIGHT, Key::Right));
    }
    for (scan, key) in ARROWS.into_iter().chain(ARROWS.into_iter().rev()) {
        assert!(go(&mut w, scan, key), "the middle");
    }
    while at(&mut w) < CAP - 1 {
        assert!(go(&mut w, RIGHT, Key::Right));
    }
    assert_eq!(cursor(&mut w).0, CAP - 1, "the 200th row");
    assert!(
        !go(&mut w, DOWN, Key::Down) && !go(&mut w, RIGHT, Key::Right),
        "the last"
    );
    for (scan, key) in [
        (UP, Key::Up),
        (DOWN, Key::Down),
        (LEFT, Key::Left),
        (RIGHT, Key::Right),
    ] {
        assert!(go(&mut w, scan, key), "the last rows");
    }
    assert_eq!(cursor(&mut w).0, CAP - 1);
    while at(&mut w) > 0 {
        assert!(go(&mut w, LEFT, Key::Left));
    }
    assert_eq!(cursor(&mut w), (0, 0));
    tally
}

fn walks(real: bool) -> [BTreeMap<(usize, Move), usize>; 2] {
    [long_walk(real, "b1"), long_walk(real, "b2")]
}

/// F2 to the Hyps view and back keeps the candidate cursor, and the Hyps cursor is its own.
fn the_views_keep_their_own_cursors(real: bool) {
    let mut w = try_of(real, "s1");
    follow_scan(&mut w.list, "the list fills");
    let at = |w: &mut Walker| {
        let f = live_frame(w);
        (f[6], (f[7], f[8]), (f[12], f[13]))
    };
    for _ in 0..4 {
        assert!(w.key(DOWN, Key::Down));
    }
    assert_eq!(
        at(&mut w),
        (0, (0, 0), (4, 1)),
        "four rows down, the page scrolled once"
    );
    assert!(w.key(F2, Key::F2));
    assert_eq!(
        at(&mut w),
        (1, (0, 0), (4, 1)),
        "the Hyps cursor starts at the first"
    );
    assert!(w.key(DOWN, Key::Down));
    assert_eq!(
        at(&mut w),
        (1, (1, 0), (4, 1)),
        "a Hyps move leaves the candidates alone"
    );
    assert!(w.key(F2, Key::F2));
    assert_eq!(
        at(&mut w),
        (0, (1, 0), (4, 1)),
        "back, with both as they were"
    );
    assert!(w.key(UP, Key::Up));
    assert_eq!(
        at(&mut w),
        (0, (1, 0), (3, 1)),
        "a candidate move leaves the hypotheses alone"
    );
    assert!(w.key(F2, Key::F2));
    assert_eq!(at(&mut w), (1, (1, 0), (3, 1)));
}

macro_rules! both {
    ($($stub:ident, $real:ident, $body:ident);* $(;)?) => {$(
        #[test]
        fn $stub() { $body(false); }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() { $body(true); }
    )*};
}

both! {
    views_stub, views_real, the_views_keep_their_own_cursors;
}

type Tally = BTreeMap<(usize, Move), usize>;

fn up(rows: usize) -> Move {
    Move::Scroll { rows, down: false }
}

fn down(rows: usize) -> Move {
    Move::Scroll { rows, down: true }
}

/// Every arrow from every place of the six rows of `s1` and `s2`, settled: the goals' two heights, each kind of move.
fn every_move_of_the_short_lists(real: bool) {
    let tally = settled_moves(real);
    println!("moves by goal rows and kind: {tally:?}");
    let want: Tally = BTreeMap::from([
        ((1, Move::Inside), 11),
        ((1, up(1)), 4),
        ((1, down(1)), 2),
        ((1, up(2)), 3),
        ((2, Move::Inside), 9),
        ((2, up(1)), 5),
        ((2, down(1)), 3),
        ((2, up(2)), 2),
        ((2, Move::List), 1),
    ]);
    assert_eq!(tally, want, "moves by goal rows and kind");
}

/// The 200 rows walked: the top where Up and Left stay, the middle, the 200th where Down and Right stay.
fn the_walks_of_the_long_lists(real: bool) {
    let [one, two] = walks(real);
    println!("walks: {one:?} {two:?}");
    let want_one: Tally = BTreeMap::from([
        ((1, Move::Inside), 10),
        ((1, up(1)), 3),
        ((1, down(1)), 6),
        ((1, up(2)), 1),
        ((1, down(3)), 1),
        ((1, Move::List), 97),
    ]);
    let want_two: Tally = BTreeMap::from([
        ((2, Move::Inside), 9),
        ((2, up(1)), 5),
        ((2, down(1)), 7),
        ((2, up(2)), 1),
        ((2, Move::List), 130),
    ]);
    assert_eq!((one, two), (want_one, want_two));
}

both! {
    moves_stub, moves_real, every_move_of_the_short_lists;
    walks_stub, walks_real, the_walks_of_the_long_lists;
}

/// The scan advanced until it holds `rows`, the cursor following the newest row when `chase` says, then `scan, key` pressed with
/// the scan running. A hit outside the window draws nothing, so the rows past the page are waited for by running the machine.
/// A slice that draws lands one row, so the counts to four are exact; past four the machine runs in steps of 3,000 T-states,
/// several slices each, and the count the key meets is the OS's timing: 5, 6 and 7 on both OSes. The rig's status table, one more
/// entry in the OS's symbol table, makes a slice and a row cost enough more for the reference OS to meet 5 too.
/// Returns the rows found and the cursor when the key came, and whether it drew; the frames after it are the model's.
fn filling_key(real: bool, rows: u8, chase: bool, scan: u8, key: Key) -> (u8, usize, bool) {
    let mut w = try_of(real, "b3");
    let mut now = (0u8, false);
    while now.0 < rows.min(4) || (rows == 0 && !now.1) {
        let (f, done, mark) = step_scan(&mut w, now);
        assert!(
            f <= now.0 + 1,
            "a slice that draws lands one row: {f} after {}",
            now.0
        );
        assert!(
            !done,
            "b3 does not end here: {f} rows, mark {mark}, target {rows}"
        );
        now = (f, mark);
        if chase && f >= 2 && f <= rows {
            key_while_filling(&mut w, &mut now, DOWN, Key::Down);
        }
    }
    for _ in 0..1_000 {
        match scan_state(&mut w.list) {
            Some((f, false, _)) if f < rows => w.list.run.run(3_000),
            _ => break,
        }
    }
    let (drew, found, at) = key_while_filling(&mut w, &mut now, scan, key);
    follow_scan(&mut w.list, "after the key");
    (found, at, drew)
}

fn filling_sweep(real: bool) -> BTreeMap<(u8, usize, u8), bool> {
    let mut seen = BTreeMap::new();
    for chase in [false, true] {
        for rows in [0u8, 1, 2, 3, 4, 6] {
            for (scan, key) in ARROWS {
                let (found, at, drew) = filling_key(real, rows, chase, scan, key);
                seen.insert((found, at, scan), drew);
            }
        }
    }
    seen
}

/// Whether the arrow `scan` moves the cursor `at` of a list of `found` rows.
fn moves(scan: u8, at: usize, found: u8) -> bool {
    match scan {
        UP | LEFT => at > 0,
        _ => at + 1 < usize::from(found),
    }
}

fn the_arrows_while_the_list_fills(real: bool) {
    let seen = filling_sweep(real);
    println!("filling: {seen:?}");
    for (&(found, at, scan), &drew) in &seen {
        assert_eq!(
            drew,
            moves(scan, at, found),
            "{found} rows, cursor {at}, key {scan:02X}"
        );
    }
    let found: Vec<u8> = seen
        .keys()
        .map(|k| k.0)
        .collect::<std::collections::BTreeSet<u8>>()
        .into_iter()
        .collect();
    assert_eq!(
        found,
        [0, 1, 2, 3, 4, 5, 6, 7],
        "the counts a key meets while the list fills"
    );
    assert!(
        seen.keys()
            .any(|&(found, at, _)| found > 0 && at + 1 == usize::from(found)),
        "the cursor on the last row found"
    );
}

both! {
    filling_stub, filling_real, the_arrows_while_the_list_fills;
}
