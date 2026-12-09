//! The Try screen with MCWORK high in user RAM, through the shell. MCWORK is made above whatever variables the calculator
//! holds, so its engine tables and the candidate block can lie below, across or above C000h, where the spare page that
//! the reader and fm map in bank C hides them. A filler AppVar made before Try puts the workspace's base where the test
//! says; each body runs a fresh Try to the settled list, the cursor, Use, Undo by restore, Aply twice, Undo by restore and by
//! replay, the Tree view (open, the cursor, a scroll, a page, Go, Undo in the view) and the saved proof's replay, every frame and
//! the log's bytes against the host model. Each runs on the stub OS
//! and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_aply::cursor_to;
use crate::try_cands::{built, held, model_rows, number, prepared};
use crate::try_open::plant;
use crate::try_pending::*;
use crate::try_sweeps::delete;
use crate::try_use::{appvar, log_name, ram_pages, same_log, use_hyp};
use crate::try_views::same_cursor;
use mcui::Key;

const FILLER: &str = "FILLER";
const PROBE: &str = "PROBE";
const BANK_C: usize = 0xC000;
/// The log's AppVar once a session has grown it.
const LOG_MAX: usize = 304;
/// What eg_start, the scan and the log need free before ts_open makes anything: TS_WSIZE + EG_LOG_MAX + 2 x 15 + 1.
const OPEN_NEEDS: usize = 8_869;
/// The symbol table entry of the filler: 7 bytes and its name.
const FILLER_VAT: usize = 7 + FILLER.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Below,
    Across,
    Above,
}

fn classify(start: usize, len: usize) -> Where {
    if start + len <= BANK_C {
        Where::Below
    } else if start >= BANK_C {
        Where::Above
    } else {
        Where::Across
    }
}

fn word(w: &mut Walker, at: u16) -> usize {
    let b = ram_pages(w.list.run.m(), at, 2);
    usize::from(u16::from_le_bytes([b[0], b[1]]))
}

/// Where the OS puts the data of the next variable, found by making a variable and reading its address, and the free RAM
/// its own pointers (FPS and OPS) report.
fn heap(w: &mut Walker) -> (usize, usize) {
    w.list.run.shell.at_rest();
    let (fps, ops) = (word(w, 0x9824), word(w, 0x9828));
    plant(w, PROBE, &[]);
    let next = usize::from(appvar(w, PROBE).expect("the probe").0);
    delete(w, PROBE);
    w.list.run.shell.at_rest();
    assert_eq!(word(w, 0x9824), fps, "the probe leaves the heap as it was");
    (next, ops + 1 - fps)
}

/// Replaces the filler so that MCWORK's base is `base` once Try opens it: the log `log` bytes long, if one is kept, grows to
/// its full length below the filler first, so the base is at least what the log and the filler's headers leave. Returns the
/// base the workspace will have.
pub fn place(w: &mut Walker, base: usize, log: Option<usize>) -> usize {
    if appvar(w, FILLER).is_some() {
        delete(w, FILLER);
    }
    let (fps, _) = heap(w);
    let grown = log.map_or(0, |l| LOG_MAX - l);
    let base = base.max(fps + 4 + grown);
    plant(w, FILLER, &vec![0xA5; base - fps - 4 - grown]);
    base
}

/// MCWORK's base is `base` and its tables lie where `table` and `block` say, from the label file and ts_find's answer.
#[track_caller]
pub fn assert_placed(w: &mut Walker, base: usize, table: Where, block: Where) {
    let (data, work) = appvar(w, "MCWORK").expect("the workspace");
    assert_eq!(usize::from(data) + 2, base, "the workspace's base");
    let app = &mut w.list.run.shell.app;
    let at = |name: &str| usize::from(app.label(name));
    let size = |name: &str| usize::from(app.label(name));
    let (arity, eg, cb) = (at("EG_ARITY"), at("EG_SIZE"), at("CB_SIZE"));
    assert_eq!(work.len(), eg + cb, "the workspace's length");
    assert_eq!(
        classify(base + arity, size("EG_ARITY_SIZE")),
        table,
        "the arity table [{:04X}, {:04X})",
        base + arity,
        base + arity + size("EG_ARITY_SIZE")
    );
    assert_eq!(
        classify(base + eg, cb),
        block,
        "the candidate block [{:04X}, {:04X})",
        base + eg,
        base + eg + cb
    );
}

fn try_on(w: &mut Walker, what: &str) {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    settled_phases_of(w, &want, what, &|n| lib.label(n).to_string());
}

#[track_caller]
fn undo(w: &mut Walker, what: &str) -> usize {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    settled_phases_of(w, &want, what, &|n| lib.label(n).to_string())
        .1
        .len()
}

#[track_caller]
fn aply(w: &mut Walker, n: usize, label: &str) {
    cursor_to(w, label);
    assert!(w.key(ENTER, Key::Enter), "Aply {label} draws");
    same_cursor(w, 0, 0, 0);
    same_log(w, n, label);
}

/// The scan ended with the list the model has, which holds `names` first.
#[track_caller]
fn listed_whole(w: &mut Walker, names: &[&str], what: &str) {
    let (rows, done, mark) = held(w);
    assert!(done && !mark, "{what}: the scan ended, the mark is down");
    assert_eq!(rows, model_rows(w), "{what}: the list is the model's");
    let labels: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(&labels[..names.len()], names, "{what}: the first rows");
}

/// The Tree view over the workspace where it lies: two steps taken to make a tree of nine rows, the view opened, the cursor
/// moved inside the window, by a scroll and by a page, Go to another open goal, the view opened again and Undo in it, then
/// Undo again from Candidates, which leaves the proof as it was. Every frame is the model's and the log is the model's saved form.
fn tree_leg(w: &mut Walker, n: usize, base: usize, table: Where, block: Where) {
    use crate::tree_arrows::walk;
    use crate::tree_rig::open_tree;
    use crate::try_tree_go::{go, undo_in_the_view};
    use mcui::Standing;
    let what = format!("the Tree view with the workspace at {base:04X}");
    aply(w, n, "g5");
    aply(w, n, "g2");
    assert_placed(w, base, table, block);
    let fill = open_tree(w, &what);
    assert_eq!(fill.outline.rows.len(), 9, "{what}: the tree");
    assert_eq!(
        fill.outline.at, 3,
        "{what}: the cursor opens on the goal on screen"
    );
    walk(
        w,
        &[
            Key::Up,
            Key::Left,
            Key::Right,
            Key::Down,
            Key::Right,
            Key::Left,
        ],
        &what,
    );
    let live = live_frame(w);
    let rows = w.list.ui.tree_rows();
    let at = usize::from(live[crate::tree_rig::AT]);
    let other = (0..rows.len())
        .find(|&r| r != at && rows[r].1 == Standing::Open)
        .expect("another open goal");
    crate::tree_sweep::walk_to(w, at, other, &mut Default::default(), &what);
    go(w, n, &what);
    same_log(w, n, &format!("{what}: Go"));
    let fill = open_tree(w, &format!("{what}, on the goal Go chose"));
    assert_eq!(fill.outline.at, other, "{what}: the view opens on it");
    let (_, fill) = undo_in_the_view(w, &format!("{what}: Undo in the view"));
    assert_eq!(fill.outline.rows.len(), 7, "{what}: g2 is undone");
    same_log(w, n, &format!("{what}: Undo"));
    assert_eq!(live_frame(w)[crate::tree_rig::VIEW], crate::tree_rig::TREE);
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR back to Candidates");
    assert!(
        undo(w, &format!("{what}: Undo from Candidates")) > 1,
        "the copy is spent: the second Undo replays"
    );
    same_log(w, n, &format!("{what}: Undo again"));
    assert_placed(w, base, table, block);
}

/// The whole journey with MCWORK's base at `base`; the saved proof's replay opens the log first, which lifts the base
/// until the block lies `again`.
fn journey(real: bool, base: usize, table: Where, block: Where, again: Where) {
    let n = number("kl");
    let mut w = prepared(real, "kl", &[], (&[], &[]));
    place(&mut w, base, None);
    try_on(&mut w, "a fresh Try");
    assert_placed(&mut w, base, table, block);
    let g = ["five", "six", "sym", "g0", "g1", "g2"];
    listed_whole(&mut w, &g, "a fresh Try");
    for _ in 0..2 {
        assert!(w.key(DOWN, Key::Down), "the cursor moves");
    }
    assert_eq!(live_frame(&mut w)[12], 2, "the Candidates cursor");
    use_hyp(&mut w, 0, ENTER, Key::Enter);
    same_log(&mut w, n, "Use");
    assert_placed(&mut w, base, table, block);
    assert_eq!(undo(&mut w, "Undo by restore after Use"), 1, "restore");
    same_log(&mut w, n, "Undo after Use");
    listed_whole(&mut w, &g, "after Undo");
    aply(&mut w, n, "g1");
    aply(&mut w, n, "g0");
    assert_placed(&mut w, base, table, block);
    assert_eq!(undo(&mut w, "Undo by restore"), 1, "restore");
    same_log(&mut w, n, "Undo by restore");
    assert!(
        undo(&mut w, "Undo by replay") > 1,
        "the second Undo has no copy and replays"
    );
    same_log(&mut w, n, "Undo by replay");
    assert_placed(&mut w, base, table, block);
    aply(&mut w, n, "g1");
    tree_leg(&mut w, n, base, table, block);
    assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
    assert!(appvar(&mut w, "MCWORK").is_none(), "the workspace is gone");
    let kept = appvar(&mut w, &log_name(n)).expect("the proof is kept").1;
    let base = place(&mut w, base, Some(kept.len()));
    try_on(&mut w, "the saved proof's replay");
    assert_placed(&mut w, base, table, again);
    listed_whole(&mut w, &["five", "six", "sym"], "the saved proof");
    same_log(&mut w, n, "the saved proof's replay");
    assert!(w.key(CLEAR, Key::Clear));
}

/// MCWORK's base for a table at `at`, and for the block at `at`.
pub fn base_of_table(w: &mut Walker, at: usize) -> usize {
    at - usize::from(w.list.run.shell.app.label("EG_ARITY"))
}

pub fn base_of_block(w: &mut Walker, at: usize) -> usize {
    at - usize::from(w.list.run.shell.app.label("EG_SIZE"))
}

fn at_table(real: bool, start: usize, table: Where, block: Where, again: Where) {
    let mut w = prepared(real, "kl", &[], (&[], &[]));
    let base = base_of_table(&mut w, start);
    drop(w);
    journey(real, base, table, block, again);
}

fn at_block(real: bool, start: usize, table: Where, block: Where, again: Where) {
    let mut w = prepared(real, "kl", &[], (&[], &[]));
    let base = base_of_block(&mut w, start);
    drop(w);
    journey(real, base, table, block, again);
}

fn low(real: bool) {
    at_table(
        real,
        0x9E20 + 3345,
        Where::Below,
        Where::Below,
        Where::Across,
    );
}

fn table_ends_at_c000(real: bool) {
    at_table(real, BANK_C - 128, Where::Below, Where::Above, Where::Above);
}

fn table_one_byte_across(real: bool) {
    at_table(
        real,
        BANK_C - 127,
        Where::Across,
        Where::Above,
        Where::Above,
    );
}

fn table_across(real: bool) {
    at_table(real, BANK_C - 64, Where::Across, Where::Above, Where::Above);
}

fn table_one_byte_below(real: bool) {
    at_table(real, BANK_C - 1, Where::Across, Where::Above, Where::Above);
}

fn table_starts_at_c000(real: bool) {
    at_table(real, BANK_C, Where::Above, Where::Above, Where::Above);
}

fn block_across(real: bool) {
    at_block(
        real,
        BANK_C - 432,
        Where::Below,
        Where::Across,
        Where::Across,
    );
}

fn block_one_byte_across(real: bool) {
    at_block(
        real,
        BANK_C - 863,
        Where::Below,
        Where::Across,
        Where::Across,
    );
}

fn workspace_above(real: bool) {
    journey(real, BANK_C, Where::Above, Where::Above, Where::Above);
}

/// The highest base MCWORK can have: the filler leaves exactly what a new session needs free.
fn highest(real: bool) {
    let mut w = prepared(real, "kl", &[], (&[], &[]));
    let (fps, free) = heap(&mut w);
    let size = free - FILLER_VAT - 2 - OPEN_NEEDS;
    let base = fps + 2 + size + 2;
    println!(
        "{} OS: {free} bytes of RAM free, the next variable's data at {fps:04X}: the highest base is {base:04X} ({base}), the workspace ends at {:04X}",
        if real { "reference" } else { "stub" },
        base + 8_534
    );
    assert_eq!(place(&mut w, base, None), base);
    assert_eq!(
        heap(&mut w).1,
        OPEN_NEEDS,
        "the filler leaves what a new session needs"
    );
    assert!(base + 8_534 <= 0xFFFF, "the workspace does not wrap");
    drop(w);
    journey(real, base, Where::Above, Where::Above, Where::Above);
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
    low_stub, low_real, low;
    ends_stub, ends_real, table_ends_at_c000;
    one_across_stub, one_across_real, table_one_byte_across;
    across_stub, across_real, table_across;
    one_below_stub, one_below_real, table_one_byte_below;
    starts_stub, starts_real, table_starts_at_c000;
    block_stub, block_real, block_across;
    block_one_stub, block_one_real, block_one_byte_across;
    above_stub, above_real, workspace_above;
    highest_stub, highest_real, highest;
}
