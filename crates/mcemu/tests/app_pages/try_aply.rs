//! Aply on the Try screen, through the shell: Enter or F1 in the Candidates view applies the row under the cursor, every
//! frame against the host model, the log in the AppVar against the model's saved form after each accepted step, and
//! what a refusal changes, which is nothing but the engine's copy. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_interrupt::block;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::{FRAME_GOAL, appvar, log_name, same_log};
use crate::try_views::{notice_and_back, same_cursor};
use mcui::Key;
use std::sync::OnceLock;

/// A rule `name` of the hypotheses `hyps` and the conclusion `concl`.
fn rule(name: &str, hyps: &[&str], concl: &str, extra: &str) -> String {
    let mut out = format!("${{ {extra}\n");
    for (i, h) in hyps.iter().enumerate() {
        out += &format!("{name}.{i} $e |- {h} $.\n");
    }
    out + &format!("{name} $a |- {concl} $. $}}\n")
}

/// The library of these tests: `ax-mp`, `ax-id` and `ax-id2`, the rule `g1` with one hypothesis, `sym` whose
/// hypothesis is its conclusion, `ax-dv` with a distinct variable rule and `m32` with 32 hypotheses, the theorems
/// they are applied to, and `unk`, whose goal is a bare unknown once `g1` is applied to it.
fn statements() -> String {
    let mut src = String::new();
    src += &rule("ax-mp", &["ph", "( ph -> ps )"], "ps", "");
    src += "ax-id $a |- ( ph -> ph ) $.\n";
    src += "ax-id2 $a |- ( ph -> ( ps -> ps ) ) $.\n";
    src += &rule("g1", &["( ph -> ps )"], "ps", "");
    src += &rule("sym", &["( ph -> ph )"], "( ph -> ph )", "");
    src += &rule("ax-dv", &[], "( ph -> ps )", "$d ph ps $.");
    src += &rule("m32", &vec!["( ph -> ps )"; 32], "( ph -> ps )", "");
    src += "tid $p |- ( ch -> ch ) $= wch ax-id $.\n";
    src += "${ tmp.1 $e |- ph $. tmp.2 $e |- ( ph -> ps ) $. tmp $p |- ps $= wph wps tmp.1 tmp.2 ax-mp $. $}\n";
    src += "tnv $p |- ( ch -> ch ) $= wch wch ax-id2 $.\n";
    src += "${ tsym.1 $e |- ( ch -> ch ) $. tsym $p |- ( ch -> ch ) $= tsym.1 $. $}\n";
    src += "${ tcap.1 $e |- ( ps -> ph ) $. tcap $p |- ( ph -> ps ) $= wph $. $}\n";
    src
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-aply", &crate::fixture::custom(&statements())))
}

pub fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// Try on `name` with its candidate list settled.
pub fn settled_try(real: bool, name: &str) -> (Walker, usize) {
    let n = number(name);
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    follow_scan(&mut w.list, "the list fills");
    (w, n)
}

/// The labels of the rows the model lists for the goal on screen.
pub fn listed(w: &Walker) -> Vec<String> {
    w.list
        .ui
        .candidates()
        .into_iter()
        .map(|(label, _, _)| label)
        .collect()
}

/// Moves the cursor of the Candidates view to the row labelled `label`.
#[track_caller]
pub fn cursor_to(w: &mut Walker, label: &str) {
    let at = listed(w)
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("{label} is listed: {:?}", listed(w)));
    while usize::from(live_frame(w)[12]) < at {
        assert!(w.key(DOWN, Key::Down));
    }
    while usize::from(live_frame(w)[12]) > at {
        assert!(w.key(UP, Key::Up));
    }
    assert_eq!(usize::from(live_frame(w)[12]), at);
}

/// What a refused or accepted key can change, by the label file: the session below the tops of its tables and its
/// variables, the engine's copy and the variable that says whether it is valid, and the log.
pub struct Snap {
    pub session: Vec<u8>,
    head: Vec<u8>,
    pub copy: Vec<u8>,
    pub state: u8,
    pub log: Option<(u16, Vec<u8>)>,
}

pub fn snap(w: &mut Walker, n: usize) -> Snap {
    let (_, work) = appvar(w, "MCWORK").expect("the workspace");
    let app = &mut w.list.run.shell.app;
    let at = |name: &str| usize::from(app.label(name));
    let word = |name: &str| usize::from(work[at(name)]) | usize::from(work[at(name) + 1]) << 8;
    let mut session = Vec::new();
    for (name, len) in [
        ("V_NGOAL", 1),
        ("V_NUNK", 1),
        ("V_HEAP", 2),
        ("V_NCOND", 1),
        ("V_NHYP", 1),
        ("V_NPAIR", 1),
        ("V_THEOREM", 2),
        ("V_NSYN", 1),
        ("V_NCONST", 1),
        ("V_NOPEN", 1),
        ("V_STATE", 1),
        ("V_PROV", 1),
    ] {
        session.extend(&work[at(name)..at(name) + len]);
    }
    for (table, count, size) in [
        ("EG_GOALS", usize::from(work[at("V_NGOAL")]), 7),
        ("EG_UNK", usize::from(work[at("V_NUNK")]), 3),
        ("EG_HEAP", word("V_HEAP") - at("EG_HEAP"), 1),
        ("EG_COND", usize::from(work[at("V_NCOND")]), 2),
        ("EG_HYPS", usize::from(work[at("V_NHYP")]), 2),
        ("EG_PAIRS", usize::from(work[at("V_NPAIR")]), 2),
    ] {
        assert!(count > 0 || table != "EG_GOALS", "a session holds a goal");
        session.extend(&work[at(table)..at(table) + count * size]);
    }
    let done = &work[at("EG_DONE")..at("EG_ARITY")];
    session.extend((0..usize::from(work[at("V_NCOND")])).map(|i| done[i / 8] >> (i % 8) & 1));
    session.extend(&work[at("EG_ARITY")..at("EG_HYPS")]);
    let copy = work[at("EG_SNAP")..at("EG_SNAP") + at("EG_SNAP_SIZE")].to_vec();
    Snap {
        session,
        head: work[..at("EG_SNAP_SIZE")].to_vec(),
        copy,
        state: work[at("V_SNAP")],
        log: appvar(w, &log_name(n)),
    }
}

/// `a` equals `b`, or the offsets where they differ are named.
#[track_caller]
fn same_bytes(a: &[u8], b: &[u8], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: length");
    let at: Vec<(usize, u8, u8)> = (0..a.len())
        .filter(|&i| a[i] != b[i])
        .map(|i| (i, a[i], b[i]))
        .collect();
    assert!(at.is_empty(), "{what}: differs at {at:?}");
}

/// Aply on the row under the cursor, which is none or one the status table bars: before the engine runs, so the notice is
/// the model's and the session, the copy, the log and the variables are as they were once CLEAR has brought the screen back.
#[track_caller]
pub fn barred_here(w: &mut Walker, n: usize, what: &str) {
    let (was, frame, scan) = (snap(w, n), live_frame(w), block(w));
    notice_and_back(w, ENTER, Key::Enter, what);
    assert_eq!(block(w), scan, "{what}: the scan's block");
    let now = snap(w, n);
    assert_eq!(now.session, was.session, "{what}: the session");
    assert_eq!(
        (now.state, now.copy),
        (was.state, was.copy),
        "{what}: the copy"
    );
    assert_eq!(now.log, was.log, "{what}: the log");
    assert_eq!(live_frame(w), frame, "{what}: the frame");
    same_log(w, n, what);
}

/// Aply on the row `label` that the engine refuses: the notice is the model's and the session and the log are as they were,
/// the engine's copy of the session saved, which makes the next Undo a replay.
#[track_caller]
pub fn refused(w: &mut Walker, n: usize, label: &str, what: &str) {
    cursor_to(w, label);
    let (was, frame, scan) = (snap(w, n), live_frame(w), block(w));
    assert!(w.key(ENTER, Key::Enter), "{what}: the notice is drawn");
    assert_eq!(block(w), scan, "{what}: the scan's block under the notice");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE, "{what}");
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR draws the screen");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: back");
    let now = snap(w, n);
    same_bytes(&now.session, &was.session, &format!("{what}: the session"));
    assert_eq!(now.log, was.log, "{what}: the log");
    assert_eq!(block(w), scan, "{what}: the scan's block");
    assert_eq!(now.state, 1, "{what}: the copy is saved, not valid");
    assert_eq!(
        now.copy,
        was.head[..now.copy.len()],
        "{what}: the copy is the session as it was"
    );
    assert_eq!(live_frame(w), frame, "{what}: the frame");
    same_log(w, n, what);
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
pub(crate) use both;

/// Aply on `label`, which the model does as the app does, and the log is the model's saved form.
#[track_caller]
pub fn aply(w: &mut Walker, n: usize, label: &str) {
    cursor_to(w, label);
    assert!(w.key(ENTER, Key::Enter), "Aply {label} draws");
    same_cursor(w, 0, 0, 0);
    assert_eq!(usize::from(live_frame(w)[13]), 0);
    same_log(w, n, label);
}

/// Undo for the app and the model, which waits for the replay to settle in this library. Returns the frames the app drew.
#[track_caller]
fn undo_by(w: &mut Walker, what: &str) -> usize {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    settled_phases_of(w, &want, what, &|n| lib.label(n).to_string())
        .1
        .len()
}

/// The first slice of a goal whose first assertion fits finds a row inside the window and puts the mark up: one patch
/// that draws the title and then that row, and the blit sends exactly those two text rows.
fn the_mark_and_a_row_in_one_slice(real: bool) {
    let n = number("tid");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    let (found, done, mark, patch) = crate::try_cursor::step_scan_patch(&mut w, (0, false));
    assert_eq!(
        (found, done, mark),
        (1, false, true),
        "the first slice finds ax-mp"
    );
    assert_eq!(patch, 10, "the title and the row");
    let (found, done, mark, patch) = crate::try_cursor::step_scan_patch(&mut w, (found, mark));
    assert_eq!((done, mark, patch), (false, true, 9), "the next row alone");
    assert_eq!(found, 2);
    follow_scan(&mut w.list, "the list ends");
}

fn finished_by_aply(real: bool) {
    let (mut w, n) = settled_try(real, "tid");
    assert_eq!(listed(&w).len(), 6);
    aply(&mut w, n, "ax-id");
    assert_eq!(live_frame(&mut w)[FRAME_GOAL], 0xFF, "no goal is open");
    assert_eq!(live_frame(&mut w)[12..14], [0, 0]);
}

fn finished_by_aply_and_use(real: bool) {
    let (mut w, n) = settled_try(real, "tmp");
    aply(&mut w, n, "ax-mp");
    assert_ne!(live_frame(&mut w)[FRAME_GOAL], 0xFF);
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter), "Use closes the goal");
    same_log(&mut w, n, "Use");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(ENTER, Key::Enter), "Use closes the other");
    assert_eq!(live_frame(&mut w)[FRAME_GOAL], 0xFF, "no goal is open");
    same_log(&mut w, n, "the last Use");
}

fn not_valid_yet(real: bool) {
    let (mut w, n) = settled_try(real, "tnv");
    aply(&mut w, n, "g1");
    aply(&mut w, n, "ax-id2");
    assert_eq!(live_frame(&mut w)[FRAME_GOAL], 0xFF, "no goal is open");
}

fn bare_unknown(real: bool) {
    let (mut w, n) = settled_try(real, "tid");
    aply(&mut w, n, "ax-mp");
    aply(&mut w, n, "ax-id2");
    assert_ne!(
        live_frame(&mut w)[FRAME_GOAL],
        0xFF,
        "the unknown is the goal"
    );
    barred_here(&mut w, n, "a bare unknown");
}

fn k_lowered_by_a_hypothesis(real: bool) {
    let (mut w, n) = settled_try(real, "tsym");
    let rows = w.list.ui.candidates();
    let sym = rows.iter().find(|r| r.0 == "sym").expect("sym is listed");
    assert_eq!(sym.1, 0, "its hypothesis is the theorem's own");
    aply(&mut w, n, "sym");
    assert_eq!(
        live_frame(&mut w)[FRAME_GOAL],
        0xFF,
        "nothing is left to prove"
    );
}

fn distinct_variable_rule(real: bool) {
    let (mut w, n) = settled_try(real, "tid");
    refused(&mut w, n, "ax-dv", "a distinct variable rule");
    aply(&mut w, n, "ax-id");
}

fn at_the_goal_cap_and_undo_by_replay(real: bool) {
    let (mut w, n) = settled_try(real, "tcap");
    aply(&mut w, n, "m32");
    aply(&mut w, n, "m32");
    let rows = w.list.ui.candidates();
    assert!(
        rows.iter().any(|r| r.0 == "m32" && r.1 == 32),
        "listed by its shape: {rows:?}"
    );
    refused(&mut w, n, "m32", "over the goals cap");
    assert!(
        undo_by(&mut w, "Undo by replay") > 1,
        "a replay draws its pending frame"
    );
    assert_eq!(
        live_frame(&mut w)[FRAME_GOAL],
        1,
        "the goal the undone group began on"
    );
    same_log(&mut w, n, "after Undo");
}

fn undo_by_restore_and_try_again(real: bool) {
    let (mut w, n) = settled_try(real, "tnv");
    aply(&mut w, n, "g1");
    let shown = live_frame(&mut w);
    aply(&mut w, n, "ax-id2");
    assert_eq!(undo_by(&mut w, "Undo by restore"), 1);
    assert_eq!(live_frame(&mut w), shown, "the goal the group began on");
    same_log(&mut w, n, "after Undo");
    assert!(w.key(CLEAR, Key::Clear));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    settled_phases_of(&mut w, &want, "Try again", &|n| lib.label(n).to_string());
    assert_eq!(live_frame(&mut w)[..4], shown[..4]);
    assert_eq!(
        live_frame(&mut w)[5..],
        shown[5..],
        "the saved proof replays to the same frame"
    );
}

fn marked_rows(real: bool) {
    use crate::try_cands::{built as cands, number as cnumber, prepared};
    let mut w = prepared(real, "kl", &[], (&["five"], &["six"]));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let landing = w.list.shown();
    w.tap(F4);
    let lib = lib_of(cands());
    settled_phases_of(&mut w, &landing, "kl", &|k| lib.label(k).to_string());
    let n = cnumber("kl");
    cursor_to(&mut w, "five");
    barred_here(&mut w, n, "unchecked");
    cursor_to(&mut w, "six");
    barred_here(&mut w, n, "failed");
    aply(&mut w, n, "sym");
    assert_eq!(
        live_frame(&mut w)[FRAME_GOAL],
        0xFF,
        "a checked row applies"
    );
}

/// Aply with nothing to apply: the list ended with no row, and the list still empty while it fills.
fn no_candidate(real: bool) {
    use crate::try_cursor::{key_while_filling, step_scan, try_of};
    let mut w = try_of(real, "nil");
    follow_scan(&mut w.list, "the list ends");
    let n = crate::try_cursor::number("nil");
    barred_here(&mut w, n, "no candidates");
    let mut w = try_of(real, "b3");
    let mut now = (0u8, false);
    while !now.1 {
        let (f, done, mark) = step_scan(&mut w, now);
        assert!(!done);
        now = (f, mark);
    }
    assert_eq!(now.0, 0, "no row yet");
    let n = crate::try_cursor::number("b3");
    let (drew, found, _) = key_while_filling(&mut w, &mut now, ENTER, Key::Enter);
    assert!(drew, "the notice is drawn");
    assert_eq!(found, 0, "the list is still empty");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    let under = block(&mut w);
    assert_eq!((under.count, under.done), (0, 0), "the scan is not done");
    w.list.run.run(300_000);
    assert_eq!(block(&mut w), under, "the notice leaves the scan's block");
    assert!(w.key(CLEAR, Key::Clear));
    follow_scan(&mut w.list, "the scan goes on");
    let _ = n;
}

/// Aply on a row the scan found while it fills: the old scan leaves nothing behind and the new one starts from the new goal.
fn aply_while_filling(real: bool) {
    use crate::try_cursor::{key_while_filling, step_scan, try_of};
    let mut w = try_of(real, "b3");
    let mut now = (0u8, false);
    while now.0 < 3 {
        let (f, done, mark) = step_scan(&mut w, now);
        assert!(!done);
        now = (f, mark);
    }
    key_while_filling(&mut w, &mut now, DOWN, Key::Down);
    let (drew, found, at) = key_while_filling(&mut w, &mut now, ENTER, Key::Enter);
    assert!(drew && found < 6 && at == 1, "{found} rows, cursor {at}");
    assert_eq!(live_frame(&mut w)[13], 0);
    let n = crate::try_cursor::number("b3");
    follow_scan(&mut w.list, "the new goal's list");
    same_log(&mut w, n, "after Aply");
    let rows: Vec<String> = listed(&w);
    assert!(!rows.is_empty(), "the new goal has candidates");
    let (_, work) = appvar(&mut w, "MCWORK").unwrap();
    let block = w.list.run.shell.app.label("EG_SIZE") as usize;
    assert_eq!(
        usize::from(work[block + 2]),
        rows.len().min(200),
        "the list is the new goal's alone"
    );
}

/// The log's 96th step is taken and the next is refused before the engine runs.
fn at_96_steps(real: bool) {
    let (mut w, n) = settled_try(real, "tid");
    let (log, was) = appvar(&mut w, &log_name(n)).expect("the log");
    let pattern = |steps: usize| {
        let all: Vec<(u8, u16)> = (0..steps)
            .map(|i| (0x80, 0x4000 | (i as u16 & 0xFF)))
            .collect();
        crate::try_use::saved(&was, n, 0, &all)
    };
    let (full, under) = (pattern(96), pattern(95));
    assert_eq!((full.len(), under.len()), (304, 301), "the boundary");
    cursor_to(&mut w, "ax-id");
    w.list.run.shell.app.poke(log + 2, &under);
    w.tap(ENTER);
    let drawn = next_try_blit(&mut w.list);
    w.list.run.run(2_000);
    assert_ne!(live_frame(&mut w)[FRAME_GOAL], 0, "the 96th step is taken");
    let mut steps: Vec<(u8, u16)> = (0..95)
        .map(|i| (0x80, 0x4000 | (i as u16 & 0xFF)))
        .collect();
    steps.push((0x80, number("ax-id") as u16));
    let (_, got) = appvar(&mut w, &log_name(n)).unwrap();
    assert_eq!(
        got,
        crate::try_use::saved(&was, n, 0xFE, &steps),
        "the log of 96 steps"
    );
    let _ = drawn;
    let (mut w, n) = settled_try(real, "tid");
    let (log, _) = appvar(&mut w, &log_name(n)).unwrap();
    cursor_to(&mut w, "ax-id");
    w.list.run.shell.app.poke(log + 2, &full);
    let (vars, snapshot) = (crate::try_screen::variables(&mut w), snap(&mut w, n));
    w.tap(ENTER);
    let drawn = next_try_blit(&mut w.list);
    w.list.run.run(2_000);
    crate::ui_support::same_frame(
        "the 97th step",
        &drawn,
        &model::notice("Apply", "Its proof is too large"),
    );
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    crate::try_screen::same_vars(
        "the 97th step",
        &crate::try_screen::variables(&mut w),
        &vars,
    );
    let now = snap(&mut w, n);
    assert_eq!((now.state, now.copy), (snapshot.state, snapshot.copy));
    assert_eq!(now.session, snapshot.session);
    assert_eq!(now.log, snapshot.log, "the 97th step: the log");
}

both! {
    marked_stub, marked_real, marked_rows;
    empty_stub, empty_real, no_candidate;
    filling_stub, filling_real, aply_while_filling;
    full_stub, full_real, at_96_steps;
    mark_stub, mark_real, the_mark_and_a_row_in_one_slice;
    finished_stub, finished_real, finished_by_aply;
    finished_use_stub, finished_use_real, finished_by_aply_and_use;
    invalid_stub, invalid_real, not_valid_yet;
    unknown_stub, unknown_real, bare_unknown;
    lowered_stub, lowered_real, k_lowered_by_a_hypothesis;
    distinct_stub, distinct_real, distinct_variable_rule;
    cap_stub, cap_real, at_the_goal_cap_and_undo_by_replay;
    restore_stub, restore_real, undo_by_restore_and_try_again;
}
