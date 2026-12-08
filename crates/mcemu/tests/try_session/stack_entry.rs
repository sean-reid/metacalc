//! The stack of each entry and path of the Try screen, interrupts off, called through the entry page's stubs as the shell
//! calls them, on the stub OS and, ignored, on the reference OS 2.43: the bytes below the stack pointer the call is made
//! with, the caller's return address counted, and the chain the stack holds at its deepest write.

use crate::app::Built;
use crate::engine::{SRC, fixture};
use crate::rig::*;
use crate::scan::{CHECKED, FAILED, log_words, table_held};
use crate::screen::*;
use crate::step::{
    after_the_apply, bases, built as step_built, engine, entered, log_of, source as step_source,
};
use crate::table;
use crate::vars_rig::*;

/// One measured call: what it was and what it came back with.
pub struct Entry {
    pub name: String,
    pub back: Back,
}

pub fn narrow(c: &mut Caller) {
    c.watch = (STACK_TOP - STACK_ROOM, STACK_ROOM);
}

pub fn caller(built: &'static Built, real: bool) -> Caller {
    let mut c = caller_on(built, real);
    narrow(&mut c);
    c
}

pub fn keep(out: &mut Vec<Entry>, name: &str, back: Back) {
    out.push(Entry {
        name: name.to_string(),
        back,
    });
}

/// A call of one of the screen's stubs with interrupts off.
pub fn off(c: &mut Caller, label: &str, a: u8, at: u16) -> Back {
    stub(c, label, a, at, false)
}

fn new_proof(real: bool, out: &mut Vec<Entry>) {
    let n = number_of("idi");
    let mut c = caller(fixture(), real);
    let at = put_frame(&mut c, n);
    keep(
        out,
        "enter, a new proof",
        off(&mut c, "try_enter_far", 0xA5, at),
    );
    keep(
        out,
        "draw, Candidates",
        off(&mut c, "try_draw_far", 0xA5, at),
    );
    keep(out, "key, F2", off(&mut c, "try_key_far", KEY_F2, at));
    keep(out, "draw, Hyps", off(&mut c, "try_draw_far", 0xA5, at));
    keep(
        out,
        "key, Down at the last",
        off(&mut c, "try_key_far", KEY_DOWN, at),
    );
    keep(out, "key, F3", off(&mut c, "try_key_far", KEY_F3, at));
    keep(
        out,
        "key, CLEAR in Hyps",
        off(&mut c, "try_key_far", KEY_CLEAR, at),
    );
    keep(out, "key, CLEAR", off(&mut c, "try_key_far", KEY_CLEAR, at));
}

fn partial(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&ten_source(), "ten");
    let mut c = caller(ten_fixture(), real);
    let at = put_frame(&mut c, n);
    off(&mut c, "try_enter_far", 0xA5, at);
    off(&mut c, "try_key_far", KEY_F2, at);
    keep(
        out,
        "draw, Hyps, ten",
        off(&mut c, "try_draw_far", 0xA5, at),
    );
    for (key, want, ..) in MOVES {
        let moved = off(&mut c, "try_key_far", key, at);
        let drawn = off(&mut c, "try_draw_far", 0xA5, at);
        let kind = match want {
            1..=4 => "inside the page",
            5 => "a page",
            _ => "a scroll",
        };
        keep(out, &format!("key, arrow {kind}"), moved);
        keep(out, &format!("draw, {kind}"), drawn);
    }
}

/// A saved proof's steps, the values its status table holds and its name in the stack table.
type Saved = (Vec<u16>, Vec<(u16, u8)>, &'static str);

/// Saved proofs of `idi` entered over a status table: logs of one step and of 96 that the table lets through and logs
/// whose first step applies the theorem `idi` held as failed, which the scan refuses; then a log of 96 steps applying an
/// axiom held as failed, which reads each step's record and opens, and a log of that axiom and then the failed theorem.
fn saved_proofs(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(SRC, "idi");
    let ax = number_in(SRC, "ax-1");
    let crc = table::header_of(fixture().library.as_ref().unwrap()).0;
    let cases: [Saved; 6] = [
        (vec![ax], vec![], "enter, a saved proof of 1 step"),
        (vec![ax; 96], vec![], "enter, a saved proof of 96 steps"),
        (
            vec![n],
            vec![(n, FAILED)],
            "enter, a saved proof refused, 1 step",
        ),
        (
            vec![n; 96],
            vec![(n, FAILED)],
            "enter, a saved proof refused, 96 steps",
        ),
        (
            vec![ax; 96],
            vec![(ax, FAILED)],
            "enter, a saved proof of 96 steps, an axiom held as failed",
        ),
        (
            vec![ax, n],
            vec![(ax, FAILED), (n, FAILED)],
            "enter, a saved proof refused after an axiom held as failed",
        ),
    ];
    for (words, held, name) in cases {
        let mut c = caller(fixture(), real);
        let stat = table_held(&held);
        make(&mut c, table::VAR, stat.len(), 0);
        let at = entry_of(&mut c, table::VAR).3;
        c.m().load_ram(at + 2, &stat);
        let log = log_words(crc, n, &words);
        let var = format!("MP{n:04X}");
        make(&mut c, &var, log.len(), 0);
        let at = entry_of(&mut c, &var).3;
        c.m().load_ram(at + 2, &log);
        let frame = put_frame(&mut c, n);
        let back = off(&mut c, "try_enter_far", 0xA5, frame);
        let refused = name.contains("refused");
        assert_eq!(back.status(), 0, "{name}");
        let at = frame_bytes(&mut c, frame);
        assert_eq!(at[4] == 4 && at[5] == 14, refused, "{name}: the notice");
        assert_eq!(at[4] == 2, !refused, "{name}: the frame replays");
        keep(out, name, back);
    }
}

fn steps(real: bool, out: &mut Vec<Entry>) {
    let one = number_in(&step_source(), "idi");
    let (mut c, at) = entered(real, step_built(), one);
    narrow(&mut c);
    off(&mut c, "try_key_far", KEY_F2, at);
    let used = off(&mut c, "try_key_far", KEY_ENTER, at);
    assert_eq!(frame_bytes(&mut c, at)[5], 0xFF, "Use ends the proof");
    keep(out, "key, Use", used);
    keep(
        out,
        "draw, after Use",
        off(&mut c, "try_draw_far", 0xA5, at),
    );
    keep(
        out,
        "key, Undo by restore",
        off(&mut c, "try_key_far", KEY_F4, at),
    );
    keep(
        out,
        "key, Undo with nothing",
        off(&mut c, "try_key_far", KEY_F4, at),
    );
    let (mut c, at) = after_the_apply(real);
    narrow(&mut c);
    keep(
        out,
        "key, Undo by replay",
        off(&mut c, "try_key_far", KEY_F4, at),
    );
}

/// The Tree view: F5 opens it, the key's frame, one row's patch and its draw, Go, and Undo with the view up.
fn tree_view(real: bool, out: &mut Vec<Entry>) {
    let one = number_in(&step_source(), "idi");
    let (mut c, at) = entered(real, step_built(), one);
    narrow(&mut c);
    keep(
        out,
        "key, F5 opens the Tree",
        off(&mut c, "try_key_far", KEY_F5, at),
    );
    keep(out, "draw, Tree", off(&mut c, "try_draw_far", 0xA5, at));
    keep(out, "idle, Tree row", off(&mut c, "try_idle_far", 0xA5, at));
    keep(out, "draw, Tree row", off(&mut c, "try_draw_far", 0xA5, at));
    keep(out, "key, Go", off(&mut c, "try_key_far", KEY_ENTER, at));
    let (mut c, at) = entered(real, step_built(), one);
    narrow(&mut c);
    off(&mut c, "try_key_far", KEY_F2, at);
    off(&mut c, "try_key_far", KEY_ENTER, at);
    off(&mut c, "try_key_far", KEY_F5, at);
    assert_eq!(frame_bytes(&mut c, at)[6], 2, "F5 opened the Tree view");
    let closes = off(&mut c, "try_key_far", KEY_F5, at);
    assert_eq!(closes.status(), REDRAW, "F5 in the Tree view redraws");
    assert_eq!(frame_bytes(&mut c, at)[6], 0, "F5 goes back to Candidates");
    keep(out, "key, F5 closes the Tree", closes);
    off(&mut c, "try_key_far", KEY_F5, at);
    keep(
        out,
        "key, Undo by restore in the Tree view",
        off(&mut c, "try_key_far", KEY_F4, at),
    );
}

/// The Tree view's arrows on seven rows: three applies of ax-mp to `two`, to goals 0, 2 and 4, leave goals 1, 3, 5 and 6 open and goal
/// 6 on screen, and the view opens with its cursor on row 6 and row 1 first. Up moves inside the window to an open row, then to
/// one that is not open, and Down back, which change the key row; Left scrolls by a row, to row 0, and Right back.
fn tree_arrows(real: bool, out: &mut Vec<Entry>) {
    let source = step_source();
    let (two, ax_mp) = (number_in(&source, "two"), number_in(&source, "ax-mp"));
    let (mut c, at) = entered(real, step_built(), two);
    let (work, log) = bases(&mut c, two);
    let header = c.m().read_ram(log, 16);
    let steps = [(0x80, ax_mp), (0x82, ax_mp), (0x84, ax_mp)];
    let bytes = log_of(&header, two, 6, &steps);
    c.m().load_ram(log, &bytes);
    let len = bytes.len() as u16;
    assert_eq!(engine(&mut c, "eg_open", 0, log, len, 0, work).status(), 0);
    assert_eq!(engine(&mut c, "eg_replay", 0, log, 0, 0, work).status(), 0);
    c.m().load_ram(at + 5, &[6]);
    narrow(&mut c);
    off(&mut c, "try_key_far", KEY_F5, at);
    for (key, draw_name) in [
        (KEY_UP, "draw, a move in the Tree view"),
        (KEY_UP, "draw, a move that changes the key row"),
        (KEY_DOWN, "draw, a move that changes the key row"),
        (KEY_LEFT, "draw, a scroll in the Tree view"),
        (KEY_RIGHT, "draw, a scroll in the Tree view"),
    ] {
        let moved = off(&mut c, "try_key_far", key, at);
        let drawn = off(&mut c, "try_draw_far", 0xA5, at);
        keep(out, "key, arrow in the Tree view", moved);
        keep(out, draw_name, drawn);
    }
    for key in [KEY_UP, KEY_UP] {
        off(&mut c, "try_key_far", key, at);
        off(&mut c, "try_draw_far", 0xA5, at);
    }
    assert_ne!(frame_bytes(&mut c, at)[5], 0xFF, "a goal is on screen");
    let stays = off(&mut c, "try_key_far", KEY_F2, at);
    assert_eq!(stays.status(), 0, "F2 stays in the Tree view");
    assert_eq!(frame_bytes(&mut c, at)[6], 2, "F2 leaves the Tree view up");
    keep(out, "key, F2 in the Tree view", stays);
    let stays = off(&mut c, "try_key_far", KEY_ENTER, at);
    keep(out, "key, Go on a row that is not open", stays);
    assert_eq!(frame_bytes(&mut c, at)[6], 2, "the Tree view is up");
    let leaves = off(&mut c, "try_key_far", KEY_CLEAR, at);
    assert_eq!(leaves.status(), REDRAW, "CLEAR in the Tree view redraws");
    assert_eq!(
        frame_bytes(&mut c, at)[6],
        0,
        "CLEAR goes back to Candidates"
    );
    keep(out, "key, CLEAR in the Tree view", leaves);
}

/// A tree of thirteen rows: ax-mp applied to goals 0, 2, 4, 6, 8 and 10 of `two` leaves goals 1, 3, 5, 7, 9, 11 and 12 open with goal 12
/// on screen, the view opens with its cursor on row 12 and row 7 first, and Left twice moves the window by a row and then by six, a page.
fn tree_page(real: bool, out: &mut Vec<Entry>) {
    let source = step_source();
    let (two, ax_mp) = (number_in(&source, "two"), number_in(&source, "ax-mp"));
    let (mut c, at) = entered(real, step_built(), two);
    let (work, log) = bases(&mut c, two);
    let header = c.m().read_ram(log, 16);
    let steps: Vec<(u8, u16)> = (0..6).map(|i| (0x80 + 2 * i, ax_mp)).collect();
    let bytes = log_of(&header, two, 12, &steps);
    c.m().load_ram(log, &bytes);
    let len = bytes.len() as u16;
    assert_eq!(engine(&mut c, "eg_open", 0, log, len, 0, work).status(), 0);
    assert_eq!(engine(&mut c, "eg_replay", 0, log, 0, 0, work).status(), 0);
    c.m().load_ram(at + 5, &[12]);
    narrow(&mut c);
    off(&mut c, "try_key_far", KEY_F5, at);
    off(&mut c, "try_key_far", KEY_LEFT, at);
    off(&mut c, "try_draw_far", 0xA5, at);
    let moved = off(&mut c, "try_key_far", KEY_LEFT, at);
    let drawn = off(&mut c, "try_draw_far", 0xA5, at);
    keep(out, "key, arrow a page in the Tree view", moved);
    keep(out, "draw, a page in the Tree view", drawn);
}

/// Aply on the goal of `two`: the list scanned by idle calls, the cursor set to ax-mp's row, and the key, then the draw.
fn aply(real: bool, out: &mut Vec<Entry>) {
    let two = number_in(&step_source(), "two");
    let ax_mp = number_in(&step_source(), "ax-mp");
    let (mut c, at) = entered(real, step_built(), two);
    narrow(&mut c);
    for _ in 0..10_000 {
        if !carry(&off(&mut c, "try_idle_far", 0xA5, at)) {
            break;
        }
    }
    keep(
        out,
        "key, arrow in Candidates",
        off(&mut c, "try_key_far", KEY_DOWN, at),
    );
    c.m().load_ram(at + 12, &[0, 0]);
    let (work, _) = bases(&mut c, two);
    let block = c
        .m()
        .read_ram(work + k("EG_SIZE") as u16, k("CB_LIST") + 3 * 255);
    let count = usize::from(block[2]);
    let row = (0..count)
        .find(|&i| {
            u16::from_le_bytes([block[k("CB_LIST") + 3 * i], block[k("CB_LIST") + 3 * i + 1]])
                == ax_mp
        })
        .expect("ax-mp is in the list");
    assert_ne!(row, 0, "ax-mp's row is not the one a landing zeroes to");
    c.m().load_ram(at + 12, &[row as u8]);
    assert_eq!(
        frame_bytes(&mut c, at)[12],
        row as u8,
        "the cursor is on ax-mp's row before the key"
    );
    let back = off(&mut c, "try_key_far", KEY_ENTER, at);
    assert_eq!(back.status(), REDRAW, "Aply lands");
    keep(out, "key, Aply", back);
    c.m().load_ram(k("scr_patch") as u16, &[0]);
    keep(
        out,
        "draw, after Aply",
        off(&mut c, "try_draw_far", 0xA5, at),
    );
    let none = frame_bytes(&mut c, at);
    assert_eq!(none[12..14], [0, 0], "a landing zeroes the cursor");
}

/// The log of `two` as the open of its session writes it, with `steps` after the header.
fn two_log(real: bool, n: u16, steps: &[(u8, u16)]) -> Vec<u8> {
    let (mut c, _) = entered(real, step_built(), n);
    let (_, log) = bases(&mut c, n);
    let header = c.m().read_ram(log, 16);
    log_of(&header, n, 0xFF, steps)
}

/// Saved proofs of `two`, entered, and each idle call after the enter until the replay is done: one of a single step, whose
/// slice lands, and one of two steps, ax-mp and the close of its first hypothesis.
fn idle_slices(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&step_source(), "two");
    let ax_mp = number_in(&step_source(), "ax-mp");
    for (steps, name) in [
        (vec![(0x80, ax_mp)], "idle, a replay of 1 step"),
        (
            vec![(0x80, ax_mp), (0x81, 0x4000)],
            "idle, a replay of 2 steps",
        ),
    ] {
        let bytes = two_log(real, n, &steps);
        let mut c = caller_on(step_built(), real);
        let var = format!("MP{n:04X}");
        make(&mut c, &var, bytes.len(), 0);
        let at = entry_of(&mut c, &var).3;
        c.m().load_ram(at + 2, &bytes);
        narrow(&mut c);
        let frame = put_frame(&mut c, n);
        assert_eq!(off(&mut c, "try_enter_far", 0xA5, frame).status(), 0);
        assert_eq!(frame_bytes(&mut c, frame)[4], 2, "the frame replays");
        for slice in 1..=steps.len() {
            let back = off(&mut c, "try_idle_far", 0xA5, frame);
            assert_eq!(carry(&back), slice < steps.len(), "{name}, slice {slice}");
            keep(out, &format!("{name}, slice {slice}"), back);
        }
        assert_eq!(frame_bytes(&mut c, frame)[4], 1, "the replay is done");
    }
}

/// The Candidates draw of `two` with the scan done and rows in the list, entered over a table that holds every assertion
/// checked, so each row's lookup answers at once, and over no table, where each row reads its record.
fn listed_draws(real: bool, out: &mut Vec<Entry>) {
    let two = number_in(&step_source(), "two");
    let library = step_built().library.as_ref().unwrap();
    let (crc, count) = table::header_of(library);
    let mut cost = Vec::new();
    for (stat, name) in [
        (
            Some(table::bytes(
                crc,
                count,
                0,
                &vec![CHECKED; usize::from(count)],
            )),
            "draw, Candidates with rows, a checked table",
        ),
        (None, "draw, Candidates with rows, no table"),
    ] {
        let mut c = caller_on(step_built(), real);
        if let Some(stat) = &stat {
            make(&mut c, table::VAR, stat.len(), 0);
            let at = entry_of(&mut c, table::VAR).3;
            c.m().load_ram(at + 2, stat);
        }
        let at = put_frame(&mut c, two);
        assert_eq!(off(&mut c, "try_enter_far", 0xA5, at).status(), 0);
        narrow(&mut c);
        for _ in 0..10_000 {
            if !carry(&off(&mut c, "try_idle_far", 0xA5, at)) {
                break;
            }
        }
        let (work, _) = bases(&mut c, two);
        let block = c.m().read_ram(work + k("EG_SIZE") as u16, 8);
        assert!(block[2] >= 1, "{name}: the list has a row");
        c.m().load_ram(k("scr_patch") as u16, &[0]);
        let back = off(&mut c, "try_draw_far", 0xA5, at);
        cost.push(back.tstates);
        keep(out, name, back);
    }
    assert!(
        cost[1] > cost[0],
        "the rows with no table read their records: {} against {} T-states",
        cost[1],
        cost[0]
    );
}

/// Every entry and path, on the stub OS or the reference OS.
pub fn entries(real: bool) -> Vec<Entry> {
    let mut out = Vec::new();
    new_proof(real, &mut out);
    partial(real, &mut out);
    saved_proofs(real, &mut out);
    steps(real, &mut out);
    tree_view(real, &mut out);
    tree_arrows(real, &mut out);
    tree_page(real, &mut out);
    aply(real, &mut out);
    listed_draws(real, &mut out);
    idle_slices(real, &mut out);
    crate::stack_finish::entries(real, &mut out);
    out
}
