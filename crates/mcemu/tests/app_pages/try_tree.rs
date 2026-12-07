//! The Tree view of the proving screen, through the shell: F5 opens it, its rows come in parts, every frame against the
//! model's, and the keys of the view. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::*;
use crate::try_aply::{aply, settled_try};
use crate::try_goals::{opened_with, steps};
use crate::try_pending::live_frame_of;
use crate::try_screen::*;
use crate::try_use::FRAME_GOAL;
use crate::try_views::{nothing_changes, same_cursor};
use mcui::{Key, Standing};

macro_rules! both {
    ($($stub:ident, $real:ident, $body:ident);* $(;)?) => {$(
        #[test]
        fn $stub() { $body(false); }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() { $body(true); }
    )*};
}
pub(crate) use both;

/// The standings of the model's rows.
pub fn standings(w: &Walker) -> Vec<Standing> {
    w.list.ui.tree_rows().into_iter().map(|r| r.1).collect()
}

/// F5, the whole fill, then CLEAR back to the Candidates view: the frames the fill drew.
#[track_caller]
pub fn stage(w: &mut Walker, what: &str) -> Fill {
    let fill = open_tree(w, what);
    let frame = live_frame_of(&mut w.list);
    assert_eq!(
        usize::from(frame[AT]),
        fill.outline.at,
        "{what}: the cursor"
    );
    assert_eq!(
        fill.outline.top,
        Outline::opening_top(fill.outline.at),
        "{what}: the first row is the model's Cursor::to"
    );
    assert_eq!(
        fill.frames.len(),
        fill.outline.shown() + 1,
        "{what}: the key's frame and a frame for each shown row"
    );
    assert_eq!(
        fill.partial(),
        fill.outline.shown(),
        "{what}: partial frames"
    );
    println!(
        "{what}: {} rows, {} partial frames, cursor {} first {}",
        fill.outline.rows.len(),
        fill.partial(),
        fill.outline.at,
        fill.outline.top
    );
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR draws Candidates");
    same_cursor(w, 0, 0, 0);
    fill
}

fn stages_of_a_proof(real: bool) {
    use Standing::{Done, Open, Partial};
    let (mut w, n) = settled_try(real, "tmp");
    let one = stage(&mut w, "one goal");
    assert_eq!(standings(&w), [Open]);
    assert_eq!((one.outline.at, one.outline.top), (0, 0));
    aply(&mut w, n, "ax-mp");
    stage(&mut w, "several open");
    assert_eq!(standings(&w), [Partial, Open, Open]);
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter), "Use closes the goal");
    let some = stage(&mut w, "some done");
    assert_eq!(standings(&w), [Partial, Open, Done]);
    assert_eq!(some.outline.at, 1, "the cursor is on the goal left open");
    aply(&mut w, n, "ax-mp");
    stage(&mut w, "a partly done parent");
    assert_eq!(standings(&w), [Partial, Partial, Open, Open, Done]);
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter));
    assert!(w.key(F2, Key::F2));
    assert!(w.key(ENTER, Key::Enter));
    assert_eq!(live_frame_of(&mut w.list)[FRAME_GOAL], 0xFF, "finished");
    let done = stage(&mut w, "a finished proof");
    assert_eq!(standings(&w), [Done, Done, Done]);
    assert_eq!(
        (done.outline.at, done.outline.top),
        (0, 0),
        "no goal: row 0"
    );
}

/// The chains of single steps make trees deeper than 8 and longer than six rows with the goal on screen on the last row; the
/// goal of 193 bytes is the ellipsis row.
fn long_chains(real: bool) {
    let at_the_limit = steps(&[("r9", 12), ("r6", 3)]);
    for (theorem, chain, what, ellipsis) in [
        ("t0", at_the_limit.clone(), "a goal of 192 bytes", false),
        (
            "t1",
            at_the_limit,
            "a goal of 193 bytes, the ellipsis row",
            true,
        ),
    ] {
        let (mut w, _) = opened_with(real, theorem, &chain);
        let fill = stage(&mut w, what);
        let rows = &fill.outline.rows;
        assert_eq!(rows.len(), chain.len() + 1, "{what}: a row for each step");
        assert!(rows.iter().any(|r| r.0 > 8), "{what}: deeper than 8");
        assert_eq!(fill.outline.at, rows.len() - 1, "{what}: the goal is last");
        assert_eq!(fill.outline.top, rows.len() - 6, "{what}: the window");
        let shapes = w.list.ui.tree_shapes();
        assert_eq!(shapes.len(), rows.len(), "{what}: a shape for each row");
        assert_eq!(
            shapes[rows.len() - 1].0,
            ellipsis,
            "{what}: the goal's row is the ellipsis alone only past 192 bytes"
        );
    }
}

/// The indent stops at depth 8: a window of rows 5 to 10 of a chain holds the depths on both sides of the cap, which the model
/// draws at one x, and the cursor in the middle of a long tree opens the window as the model moved it.
fn the_indent_stops_at_the_eighth_level(real: bool) {
    let (mut w, _) = opened_with(real, "t0", &steps(&[("r9", 12), ("r6", 3)]));
    open_tree(&mut w, "the chain");
    let fill = cursor_on(&mut w, 5, "the cursor up to row 5");
    assert_eq!((fill.outline.at, fill.outline.top), (5, 5));
    let depths: Vec<usize> = fill.outline.rows[5..11].iter().map(|r| r.0).collect();
    assert_eq!(depths, [5, 6, 7, 8, 9, 10], "depths around the cap");
    let fill = cursor_on(&mut w, 9, "the cursor down to row 9");
    assert_eq!((fill.outline.at, fill.outline.top), (9, 5));
}

both!(
    stages_stub, stages_real, stages_of_a_proof;
    chains_stub, chains_real, long_chains;
    depth_stub, depth_real, the_indent_stops_at_the_eighth_level;
);

/// The keys of the view on a proof with two open goals.
fn keys_of_the_view(real: bool) {
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    same_cursor(&mut w, 1, 1, 0);
    open_tree(&mut w, "F5 from the Hyps view");
    for (scan, what) in [(F2, "F2"), (F3, "F3"), (LETTER, "a letter")] {
        nothing_changes(&mut w, scan, &format!("{what} in the Tree view"));
    }
    assert!(w.key(F5, Key::F5), "F5 in the view");
    same_cursor(&mut w, 0, 1, 0);
    assert!(w.key(F2, Key::F2), "the Hyps view again");
    same_cursor(&mut w, 1, 1, 0);
    assert!(w.key(CLEAR, Key::Clear));
    open_tree(&mut w, "F5 from Candidates");
    assert!(w.key(CLEAR, Key::Clear), "CLEAR in the view");
    assert_eq!(live_frame_of(&mut w.list)[VIEW], 0);
    assert_eq!(
        w.list.run.top_kind(),
        KIND_TRY,
        "CLEAR in the view does not pop"
    );
    assert!(w.key(CLEAR, Key::Clear), "CLEAR pops");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
}

fn uncovered_and_woken(real: bool) {
    let (mut w, _) = settled_try(real, "tmp");
    open_tree(&mut w, "before the notice");
    assert!(
        w.key(F4, Key::F4),
        "Undo with nothing to undo pushes a notice"
    );
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    key_to_tree(&mut w, CLEAR, Key::Clear, "uncovered by CLEAR");
    let woken = wake(&mut w, "a wake");
    assert_eq!(woken.partial(), woken.outline.shown());
}

both!(
    keys_stub, keys_real, keys_of_the_view;
    uncover_stub, uncover_real, uncovered_and_woken;
);

/// F5 while the candidate scan of the goal still runs: the rows take the idle calls, so the scan does not move until the last
/// formula is drawn, the title keeps the scan's mark, and the scan then ends as it would have, the list the model's.
fn opened_while_the_scan_runs(real: bool) {
    use crate::try_cursor::{step_scan, try_of};
    use crate::try_pending::scan_state;
    let mut w = try_of(real, "b3");
    let mut now = (0u8, false);
    for _ in 0..3 {
        let (found, done, mark) = step_scan(&mut w, now);
        assert!(!done, "the scan is still going");
        now = (found, mark);
    }
    assert!(now.1, "the scan's mark is up");
    pause(&mut w);
    let before = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(!before.1, "the scan is still going after the pause");
    w.list.ui.set_filling(Some(usize::from(before.0)));
    w.list.ui.set_filling_mark(before.2);
    w.list.ui.press(Key::F5);
    w.list.log.push(Key::F5);
    let want = w.list.shown();
    tap(&mut w.list, F5);
    let fill = follow_fill(&mut w, &want, "F5 during the scan");
    assert_eq!(fill.partial(), fill.outline.shown());
    assert_eq!(
        fill.frames.last().map(|f| f[..12].to_vec()),
        Some(want[..12].to_vec()),
        "the title keeps the scan's mark: the model's with the mark up"
    );
    assert_eq!(
        fill.scan, fill.scan_first,
        "the scan did not move while rows were drawn"
    );
    assert!(fill.scan.is_some_and(|s| !s.1), "the scan was still going");
    let after = scan_state(&mut w.list).expect("a settled Try screen");
    assert!(
        after.0 > before.0 || after.1,
        "the scan went on after the rows"
    );
    assert!(
        w.key(CLEAR, Key::Clear),
        "Candidates, the list as the model's"
    );
    assert_eq!(live_frame_of(&mut w.list)[VIEW], 0);
}

both!(scan_stub, scan_real, opened_while_the_scan_runs);

const SOURCES: [(&str, &str); 6] = [
    (
        "screen_try.inc",
        include_str!("../../../../app/src/screen_try.inc"),
    ),
    (
        "screen_try_key.inc",
        include_str!("../../../../app/src/screen_try_key.inc"),
    ),
    (
        "screen_try_replay.inc",
        include_str!("../../../../app/src/screen_try_replay.inc"),
    ),
    (
        "screen_try_step.inc",
        include_str!("../../../../app/src/screen_try_step.inc"),
    ),
    (
        "screen_try_tree.inc",
        include_str!("../../../../app/src/screen_try_tree.inc"),
    ),
    (
        "screen_try_tree_move.inc",
        include_str!("../../../../app/src/screen_try_tree_move.inc"),
    ),
];

/// The instructions of `file` that read the frame byte `name` (`ld r, (ix + name...`, and the arithmetic, logic, compare and bit
/// forms with it as operand) and the ones that write it (`ld (ix + name...), r` and the read-modify-write forms: res, set, inc, dec,
/// the shifts and rotates), through IX or IY.
fn users(file: &str, name: &str) -> (usize, usize) {
    const READS: [&str; 9] = ["add", "adc", "sub", "sbc", "and", "or", "xor", "cp", "bit"];
    const WRITES: [&str; 11] = [
        "res", "set", "inc", "dec", "rl", "rr", "rlc", "rrc", "sla", "sra", "srl",
    ];
    let text = SOURCES.iter().find(|s| s.0 == file).expect("a source").1;
    let code = text.lines().filter(|l| !l.trim_start().starts_with(';'));
    let (mut reads, mut writes) = (0, 0);
    for line in code {
        let line = line.trim();
        let mnemonic = line.split_whitespace().next().unwrap_or("");
        let at = ["ix", "iy"]
            .iter()
            .any(|r| line.contains(&format!("({r} + {name}")));
        if !at {
            continue;
        }
        if mnemonic == "ld" {
            if line.starts_with("ld (i") {
                writes += 1;
            } else {
                reads += 1;
            }
        } else if WRITES.contains(&mnemonic) {
            writes += 1;
        } else if READS.contains(&mnemonic) {
            reads += 1;
        } else {
            panic!("{file}: an instruction on {name} this count does not know: {line}");
        }
    }
    (reads, writes)
}

/// Byte 10 of the frame is the log's length while an open or a replay is under way, and in the Tree view the rows still to draw.
/// The length is read at the enter (a frame that has not been opened) and when a replay fails; the set only by the Tree view's own
/// code. The key's CLEAR and the landings write 0 to it, so neither meaning is left for the other to read.
#[test]
fn the_frames_byte_10_is_read_only_where_the_header_says() {
    for (file, reads, writes) in [
        ("screen_try.inc", 4, 2),
        ("screen_try_replay.inc", 2, 0),
        ("screen_try_step.inc", 0, 4),
        ("screen_try_key.inc", 0, 0),
        ("screen_try_tree.inc", 0, 0),
        ("screen_try_tree_move.inc", 0, 0),
    ] {
        assert_eq!(users(file, "TYF_LEN"), (reads, writes), "{file}: TYF_LEN");
    }
    for (file, reads, writes) in [
        ("screen_try_tree.inc", 2, 3),
        ("screen_try_tree_move.inc", 2, 1),
        ("screen_try_key.inc", 0, 1),
        ("screen_try.inc", 0, 0),
        ("screen_try_replay.inc", 0, 0),
        ("screen_try_step.inc", 0, 0),
    ] {
        assert_eq!(users(file, "TYF_BITS"), (reads, writes), "{file}: TYF_BITS");
    }
    for (file, reads, writes) in [
        ("screen_try_tree.inc", 0, 1),
        ("screen_try_tree_move.inc", 3, 2),
        ("screen_try_key.inc", 0, 0),
        ("screen_try.inc", 0, 0),
        ("screen_try_replay.inc", 0, 0),
        ("screen_try_step.inc", 0, 0),
    ] {
        assert_eq!(
            users(file, "TYF_SHOWN"),
            (reads, writes),
            "{file}: TYF_SHOWN"
        );
    }
}
