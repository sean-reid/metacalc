//! The stack of each entry and path of the Try screen, interrupts off, against the headers' figures, and the chain each
//! holds at its deepest write: the routines that wrote the lowest byte and the far calls open when they did, on the stub OS
//! and, ignored, on the reference OS 2.43.

use crate::engine::fixture;
use crate::page_labels::tables_of;
use crate::screen::depth;
use crate::stack_chain::*;
use crate::stack_entry::entries;
use crate::vars_rig::os_name;
use std::collections::BTreeMap;

/// What each entry or path is measured as: its name, how many times the scenarios call it, then for the stub OS and the
/// reference OS the bytes below the stack pointer and the routines that wrote the lowest byte, each with the far calls
/// open then. A routine that is no page of the app is "os".
type Row = (&'static str, usize, [(u16, &'static str); 2]);
pub const TABLE: &[Row] = &[
    (
        "key, F5 opens the Tree",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, Tree",
        1,
        [
            (30, "os[entry>try,try>entry]"),
            (44, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, Tree row",
        1,
        [
            (8, "try:try_idle[entry>try]"),
            (8, "try:try_idle[entry>try]"),
        ],
    ),
    (
        "draw, Tree row",
        1,
        [
            (30, "os[entry>try,try>entry]"),
            (44, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Go",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Undo by restore in the Tree view",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, arrow in the Tree view",
        5,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, a move in the Tree view",
        1,
        [
            (20, "draw:ut_go[entry>try,try>draw]"),
            (20, "draw:ut_go[entry>try,try>draw]"),
        ],
    ),
    (
        "draw, a move that changes the key row",
        2,
        [
            (20, "draw:ut_go[entry>try,try>draw]"),
            (20, "draw:ut_go[entry>try,try>draw]"),
        ],
    ),
    (
        "draw, a scroll in the Tree view",
        2,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a new proof",
        1,
        [
            (
                28,
                "os[entry>try,try>entry]+reader:lr_overlap[entry>try,try>kernel,kernel>reader]",
            ),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, Candidates",
        1,
        [
            (30, "draw:tf_run_text[entry>try,try>draw]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, F2",
        1,
        [(8, "try:try_key[entry>try]"), (8, "try:try_key[entry>try]")],
    ),
    (
        "draw, Hyps",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Down at the last",
        1,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, F3",
        1,
        [(8, "try:try_key[entry>try]"), (8, "try:try_key[entry>try]")],
    ),
    (
        "key, CLEAR in Hyps",
        1,
        [(8, "try:try_key[entry>try]"), (8, "try:try_key[entry>try]")],
    ),
    (
        "key, CLEAR",
        1,
        [
            (24, "os[entry>try,try>entry]"),
            (38, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, Hyps, ten",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, arrow inside the page",
        6,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, inside the page",
        6,
        [
            (16, "draw:ui_invert_row[entry>try,try>draw]"),
            (16, "draw:ui_invert_row[entry>try,try>draw]"),
        ],
    ),
    (
        "key, arrow a scroll",
        4,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, a scroll",
        4,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, arrow a page",
        1,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, a page",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a saved proof of 1 step",
        1,
        [
            (
                32,
                "reader:lr_overlap[entry>try,try>kernel,kernel>reader]+os[entry>try,try>entry]",
            ),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a saved proof of 96 steps",
        1,
        [
            (
                32,
                "reader:lr_overlap[entry>try,try>kernel,kernel>reader]+os[entry>try,try>entry]",
            ),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a saved proof refused, 1 step",
        1,
        [
            (
                32,
                "reader:lr_overlap[entry>try,try>kernel,kernel>reader]+os[entry>try,try>entry]",
            ),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a saved proof refused, 96 steps",
        1,
        [
            (
                32,
                "reader:lr_overlap[entry>try,try>kernel,kernel>reader]+os[entry>try,try>entry]",
            ),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a saved proof of 96 steps, an axiom held as failed",
        1,
        [
            (
                32,
                "reader:lr_overlap[entry>try,try>kernel,kernel>reader]+os[entry>try,try>entry]",
            ),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "enter, a saved proof refused after an axiom held as failed",
        1,
        [
            (
                32,
                "reader:lr_overlap[entry>try,try>kernel,kernel>reader]+os[entry>try,try>entry]",
            ),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Use",
        1,
        [
            (
                26,
                "os[entry>try,try>entry]+reader:lr_overlap[entry>try,try>kernel,kernel>reader]",
            ),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, after Use",
        1,
        [
            (30, "draw:tf_run_text[entry>try,try>draw]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Undo by restore",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Undo with nothing",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Undo by replay",
        1,
        [
            (32, "reader:lr_overlap[entry>try,try>kernel,kernel>reader]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, arrow in Candidates",
        1,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Aply",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Aply ending a proof, nothing to bind",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Aply ending a proof, an unknown to bind",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a replay's last slice into the finish",
        1,
        [
            (34, "reader:lr_overlap[entry>try,try>kernel,kernel>reader]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a slice of a pending finish",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Aply, the finish refused",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Use, the finish refused",
        1,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a slice of a pending finish, refused",
        1,
        [
            (34, "reader:lr_overlap[entry>try,try>kernel,kernel>reader]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a replay's last slice, the finish refused",
        1,
        [
            (34, "reader:lr_overlap[entry>try,try>kernel,kernel>reader]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, Aply refused as unchecked",
        1,
        [
            (32, "os[entry>try,try>entry]"),
            (46, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, after Aply",
        1,
        [
            (30, "draw:tf_run_text[entry>try,try>draw]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, Candidates with rows, a checked table",
        1,
        [
            (34, "os[entry>try,try>entry]"),
            (48, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, Candidates with rows, no table",
        1,
        [
            (34, "os[entry>try,try>entry]"),
            (48, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a replay of 1 step, slice 1",
        1,
        [
            (34, "reader:lr_overlap[entry>try,try>kernel,kernel>reader]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a replay of 2 steps, slice 1",
        1,
        [
            (34, "reader:lr_overlap[entry>try,try>kernel,kernel>reader]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "idle, a replay of 2 steps, slice 2",
        1,
        [
            (
                26,
                "os[entry>try,try>entry]+kernel:eg_bind_of[entry>try,try>kernel]+kernel:ew_leave[entry>try,try>kernel]",
            ),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, F2 in the Tree view",
        1,
        [(8, "try:try_key[entry>try]"), (8, "try:try_key[entry>try]")],
    ),
    (
        "key, F5 closes the Tree",
        1,
        [(8, "try:try_key[entry>try]"), (8, "try:try_key[entry>try]")],
    ),
    (
        "key, Go on a row that is not open",
        1,
        [
            (26, "os[entry>try,try>entry]"),
            (40, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "key, CLEAR in the Tree view",
        1,
        [(8, "try:try_key[entry>try]"), (8, "try:try_key[entry>try]")],
    ),
    (
        "key, arrow a page in the Tree view",
        1,
        [
            (28, "os[entry>try,try>entry]"),
            (42, "os[entry>try,try>entry]"),
        ],
    ),
    (
        "draw, a page in the Tree view",
        1,
        [
            (30, "os[entry>try,try>entry]"),
            (44, "os[entry>try,try>entry]"),
        ],
    ),
];

/// The bytes the table gives `name` on the stub OS or the reference OS.
pub fn bytes_of(name: &str, real: bool) -> u16 {
    let row = TABLE.iter().find(|r| r.0 == name).expect("a row");
    row.2[usize::from(real)].0
}

fn measure(real: bool) {
    let built = fixture();
    let tables = tables_of(built);
    let pages = Pages::of(built);
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for e in entries(real)
        .into_iter()
        .chain(crate::stack_marks::refused(real))
    {
        let all = chains(&e.back, &tables, &pages);
        let ways: Vec<String> = all.iter().map(Chain::way).collect();
        let ways = ways.join("+");
        println!(
            "WAYS {} {}: {} {ways}",
            os_name(real),
            e.name,
            depth(&e.back)
        );
        let want = match TABLE.iter().find(|r| r.0 == e.name) {
            Some(row) => row.2[usize::from(real)],
            None => panic!("{}: a row for the entry", e.name),
        };
        assert_eq!(depth(&e.back), want.0, "{}: bytes", e.name);
        assert_eq!(
            ways, want.1,
            "{}: the routines at the deepest write",
            e.name
        );
        *seen.entry(e.name.clone()).or_default() += 1;
        for chain in &all {
            assert_eq!(chain.bytes, want.0, "{}", e.name);
            println!("STACK {} {}: {}", os_name(real), e.name, chain.line());
            let crossings = chain.crossings();
            let engine =
                chain.deepest.starts_with("kernel:") || chain.deepest.starts_with("reader:");
            let held = crossings.contains(&"try>kernel");
            assert_eq!(
                held, engine,
                "{}: the engine's crossing is on the chain exactly where the deepest point is in the engine",
                e.name
            );
            if chain.deepest.starts_with("reader:") {
                assert!(
                    crossings.contains(&"kernel>reader"),
                    "{}: the reader's crossing under the engine's",
                    e.name
                );
            }
        }
        if e.name == "draw, Hyps" {
            let calls: BTreeMap<String, Chain> = deepest_in_calls(&e.back, &tables, &pages)
                .into_iter()
                .collect();
            for (stub, bytes) in [
                ("tyf_eg_resolve", 28),
                ("tyf_eg_hyp", 20),
                ("tyf_eg_goal", 16),
            ] {
                let c = &calls[stub];
                println!("CALLS {} {stub}: {}", os_name(real), c.line());
                assert_eq!(c.bytes, bytes, "{stub} in the Hyps view's draw");
                assert_eq!(c.crossings(), ["entry>try", "try>kernel"], "{stub}");
            }
        }
    }
    let counts: Vec<(&str, usize)> = TABLE.iter().map(|r| (r.0, r.1)).collect();
    let got: Vec<(&str, usize)> = counts
        .iter()
        .map(|(n, _)| (*n, seen.get(*n).copied().unwrap_or(0)))
        .collect();
    assert_eq!(
        got, counts,
        "every row of the table is measured as often as it says"
    );
}

#[test]
fn the_stack_of_each_entry_by_the_chain_it_holds_stub() {
    measure(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_stack_of_each_entry_by_the_chain_it_holds_real() {
    measure(true);
}

const SCREEN: &str = include_str!("../../../../app/src/screen_try.inc");
const DRAW: &str = include_str!("../../../../app/src/screen_try_draw.inc");
const PART: &str = include_str!("../../../../app/src/screen_try_part.inc");
const STEP: &str = include_str!("../../../../app/src/screen_try_step.inc");
const REPLAY: &str = include_str!("../../../../app/src/screen_try_replay.inc");
const APPLY: &str = include_str!("../../../../app/src/screen_try_apply.inc");
const FINISH: &str = include_str!("../../../../app/src/screen_try_finish.inc");
const TREE: &str = include_str!("../../../../app/src/screen_try_tree.inc");
const MOVE: &str = include_str!("../../../../app/src/screen_try_tree_move.inc");

/// A header with its comment marks and line breaks taken out.
fn flat(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim_start_matches(';').trim())
        .collect();
    lines.join(" ")
}

#[test]
fn the_headers_state_the_stack_the_table_measures() {
    let b = |name: &str| (bytes_of(name, false), bytes_of(name, true));
    let (new, saved, f2, clear_hyps, clear) = (
        b("enter, a new proof"),
        b("enter, a saved proof of 1 step"),
        b("key, F2"),
        b("key, CLEAR in Hyps"),
        b("key, CLEAR"),
    );
    assert_eq!(f2, clear_hyps, "F2 and CLEAR in the Hyps view");
    for refused in [
        "enter, a saved proof refused, 1 step",
        "enter, a saved proof refused, 96 steps",
        "enter, a saved proof of 96 steps",
        "enter, a saved proof of 96 steps, an axiom held as failed",
        "enter, a saved proof refused after an axiom held as failed",
    ] {
        assert_eq!(b(refused), saved, "{refused}");
    }
    let screen = flat(SCREEN);
    for want in [
        format!(
            "the enter of a new proof {} bytes on the stub OS and {} on the reference OS, of a saved proof {} and {} whether the scan refuses it or not, F2 or CLEAR in the Hyps view {}, CLEAR {} and {};",
            new.0, new.1, saved.0, saved.1, f2.0, clear.0, clear.1
        ),
        format!(
            "An arrow reaches {} bytes of stack on the stub OS and {} on the reference OS.",
            b("key, arrow a scroll").0,
            b("key, arrow a scroll").1
        ),
        "eg_resolve in the Hyps view is the deepest at 28 bytes on both OSes, its crossing's 4 among them; eg_hyp is 20.".to_string(),
    ] {
        assert!(screen.contains(&want), "screen_try.inc lacks: {want}");
    }
    let (cand, hyps) = (b("draw, Candidates"), b("draw, Hyps"));
    let rows = b("draw, Candidates with rows, a checked table");
    assert_eq!(
        b("draw, Candidates with rows, no table"),
        rows,
        "a row that reads its record is no deeper than the one that finds a value"
    );
    assert!(
        rows.0 > cand.0 && rows.1 > cand.1,
        "a row's lookup is deeper"
    );
    assert_eq!(
        b("draw, after Use"),
        (cand.0, 40),
        "the draw after Use: as the Candidates draw on the stub OS, and on the reference OS without the list's rows"
    );
    let want = format!(
        "{} bytes on the stub OS and {} on the reference OS in the Candidates view with no row in its list, {} and {} with a row, and {} and {} in the Hyps view;",
        cand.0, cand.1, rows.0, rows.1, hyps.0, hyps.1
    );
    assert!(
        flat(DRAW).contains(&want),
        "screen_try_draw.inc lacks: {want}"
    );
    let inside = b("draw, inside the page");
    for scroll in ["draw, a scroll", "draw, a page", "draw, Hyps, ten"] {
        assert_eq!(b(scroll), hyps, "{scroll}");
    }
    let want = format!(
        "{} bytes for the first case on both OSes, and the Hyps view's full draw, {} on the stub OS and {} on the reference OS, for the others",
        inside.0, hyps.0, hyps.1
    );
    assert_eq!(inside.0, inside.1);
    assert!(
        flat(PART).contains(&want),
        "screen_try_part.inc lacks: {want}"
    );
    let (use_, undo) = (b("key, Use"), b("key, Undo by replay"));
    for same in ["key, Undo by restore", "key, Undo with nothing"] {
        assert_eq!(b(same), use_, "{same}");
    }
    let want = format!(
        "{} bytes on the stub OS ({} for Undo by replay) and {} on the reference OS",
        use_.0, undo.0, use_.1
    );
    assert!(
        flat(STEP).contains(&want),
        "screen_try_step.inc lacks: {want}"
    );
    assert_eq!(
        b("key, arrow in Candidates"),
        b("key, arrow a scroll"),
        "an arrow in either view"
    );
    let (open, full, patch, go, undo_tree) = (
        b("key, F5 opens the Tree"),
        b("draw, Tree"),
        b("draw, Tree row"),
        b("key, Go"),
        b("key, Undo by restore in the Tree view"),
    );
    assert_eq!(
        b("idle, Tree row"),
        (8, 8),
        "the idle call stores a patch and nothing else"
    );
    let want = format!(
        "F5 {} bytes on the stub OS and {} on the reference OS, the full draw {} and {}, a row's patch {} and {}, Go {} and {}, Undo in the view {} and {}",
        open.0, open.1, full.0, full.1, patch.0, patch.1, go.0, go.1, undo_tree.0, undo_tree.1
    );
    assert!(
        flat(TREE).contains(&want),
        "screen_try_tree.inc lacks: {want}"
    );
    let (key, moved, keyed, scroll) = (
        b("key, arrow in the Tree view"),
        b("draw, a move in the Tree view"),
        b("draw, a move that changes the key row"),
        b("draw, a scroll in the Tree view"),
    );
    assert_eq!(moved, keyed, "a move that changes the key row is no deeper");
    let want = format!(
        "the key {} bytes on the stub OS and {} on the reference OS, a move inside the window {} and {}, a scroll {} and {}",
        key.0, key.1, moved.0, moved.1, scroll.0, scroll.1
    );
    assert!(
        flat(MOVE).contains(&want),
        "screen_try_tree_move.inc lacks: {want}"
    );
    let aply = b("key, Aply");
    assert_eq!(
        b("key, Aply refused as unchecked"),
        aply,
        "the refusal is as deep as the apply the header states"
    );
    let want = format!(
        "{} bytes on the stub OS and {} on the reference OS at the deepest instruction",
        aply.0, aply.1
    );
    assert!(
        flat(APPLY).contains(&want),
        "screen_try_apply.inc lacks: {want}"
    );
    assert_eq!(
        b("draw, after Aply"),
        cand,
        "the draw after Aply is the Candidates draw"
    );
    let (applies, lands) = (
        b("idle, a replay of 1 step, slice 1"),
        b("idle, a replay of 2 steps, slice 2"),
    );
    assert_eq!(b("idle, a replay of 2 steps, slice 1"), applies);
    let want = format!(
        "a slice that applies a step, a last one landing included, {} bytes on the stub OS and {} on the reference OS; one that closes by a hypothesis and lands {} and {}.",
        applies.0, applies.1, lands.0, lands.1
    );
    assert!(
        flat(REPLAY).contains(&want),
        "screen_try_replay.inc lacks: {want}"
    );
    assert_eq!(
        b("idle, a replay's last slice into the finish"),
        applies,
        "the last slice of a replay that finishes"
    );
    for ends in [
        "key, Aply ending a proof, nothing to bind",
        "key, Aply ending a proof, an unknown to bind",
    ] {
        assert_eq!(b(ends), aply, "{ends}");
    }
    let slice = b("idle, a slice of a pending finish");
    let want = format!(
        "ti_finish's slice that lands {} bytes on the stub OS and {} on the reference OS",
        slice.0, slice.1
    );
    assert!(
        flat(FINISH).contains(&want),
        "screen_try_finish.inc lacks: {want}"
    );
    let (aply_no, use_no, idle_no, reopen_no) = (
        b("key, Aply, the finish refused"),
        b("key, Use, the finish refused"),
        b("idle, a slice of a pending finish, refused"),
        b("idle, a replay's last slice, the finish refused"),
    );
    assert_eq!(aply_no, aply, "a refused Aply is as deep as Aply");
    assert_eq!(idle_no, reopen_no, "a refused slice and a refused reopen");
    let want = format!(
        "Aply's key {} and {}, Use's key {} and {}, ti_finish's slice {} and {} and a replay's last slice {} and {}.",
        aply_no.0, aply_no.1, use_no.0, use_no.1, idle_no.0, idle_no.1, reopen_no.0, reopen_no.1
    );
    assert!(
        flat(FINISH).contains(&want),
        "screen_try_finish.inc lacks: {want}"
    );
    let want = format!(
        "one whose finish is refused is {} bytes on the stub OS and {} on the reference OS",
        use_no.0, use_no.1
    );
    assert!(
        flat(STEP).contains(&want),
        "screen_try_step.inc lacks: {want}"
    );
    let want = format!(
        "one whose finish is refused {} and {} (screen_try_finish.inc)",
        reopen_no.0, reopen_no.1
    );
    assert!(
        flat(REPLAY).contains(&want),
        "screen_try_replay.inc lacks: {want}"
    );
}
