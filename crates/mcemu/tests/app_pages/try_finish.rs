//! The Try screen's finish: a short one is the key's own frame, a long one is the title with the busy mark until it ends and
//! then the model's frame, CLEAR leaves a saved proof that finishes when it is opened again, and what the finish leaves
//! unbound is drawn as not valid. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::TRY_PAGE;
use crate::checkrig::WAIT;
use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_open::{header, kept};
use crate::try_pending::*;
use crate::try_proofs::*;
use crate::try_screen::*;
use crate::try_sweeps::plant_prefix;
use crate::try_use::*;
use crate::ui_support::same_frame;
use mcui::{Key, SavedProof};

/// The phase byte of the frame while a finish runs in idle slices.
pub const FINISHING: u8 = 5;
pub const V_FSTATE: usize = 23;
const V_SPENT: usize = 48;
const V_FASSIGN: usize = 51;
const V_STATE: usize = 16;
const EG_LIVE: u8 = 0xA5;
pub const FS_RECHECK: u8 = 3;

/// Follows the blits of the top Try frame to the settled one: each frame before it is the title with the mark, and the
/// phases only go up. Returns the phases of the frames drawn, the last SETTLED, whose frame is `want`.
#[track_caller]
pub fn to_settled(list: &mut Lister, want: &[u8], label: &str, what: &str) -> Vec<u8> {
    let mut phases: Vec<u8> = Vec::new();
    for _ in 0..40 {
        list.run.reach_blit();
        let phase = live_frame_of(list)[PHASE];
        let mark = phase != REPLAYING;
        let patch = phase == MARKED || (phase == FINISHING && phases.last() == Some(&REPLAYING));
        if patch {
            list.run.shell.expect_idle_frame();
        }
        let frame = list.run.pass_blit();
        if phase == SETTLED {
            same_frame(what, &frame, want);
        } else {
            assert!(
                [REPLAYING, MARKED, FINISHING].contains(&phase),
                "{what}: phase {phase}"
            );
            same_frame(
                &format!("{what}: pending frame, phase {phase}"),
                &frame,
                &pending_titled(label, mark),
            );
        }
        assert!(
            phases
                .last()
                .is_none_or(|&last| last < phase || phase == SETTLED),
            "{what}: phases {phases:?} then {phase}"
        );
        phases.push(phase);
        if phase == SETTLED {
            list.run.run(300_000);
            assert_eq!(list.run.depth(), list.ui.depth(), "{what}: depth");
            return phases;
        }
    }
    panic!("{what}: never settled");
}

/// Taps `scan` for the app and presses `key` for the model, then follows the frames to the settled one.
#[track_caller]
pub fn finish_key(w: &mut Walker, scan: u8, key: Key, label: &str, what: &str) -> Vec<u8> {
    let list = &mut w.list;
    follow_scan(list, what);
    list.ui.press(key);
    list.log.push(key);
    let want = list.shown();
    tap(list, scan);
    to_settled(list, &want, label, what)
}

/// The Hyps view's row `hyp` used, as `use_hyp` does, the frames of the finish the last step may start followed to the settled one.
#[track_caller]
pub fn use_hyp_to_end(w: &mut Walker, hyp: usize, label: &str, what: &str) -> Vec<u8> {
    assert!(w.key(F2, Key::F2), "the Hyps view");
    for _ in 0..hyp {
        assert!(w.key(DOWN, Key::Down));
    }
    finish_key(w, ENTER, Key::Enter, label, what)
}

/// Writes `frame` as OUTDIR/`name`.png when MC_SHOTS_DIR names OUTDIR, with the encoder of mcemu-shots, 4 pixels to the LCD
/// pixel.
pub fn capture(name: &str, frame: &[u8]) {
    let Some(dir) = std::env::var_os("MC_SHOTS_DIR") else {
        return;
    };
    let mut bitmap = mcglyph::Bitmap::new(96, 64);
    for y in 0..64 {
        for x in 0..96 {
            bitmap.set(x, y, frame[y * 12 + x / 8] & (0x80 >> (x % 8)) != 0);
        }
    }
    let path = std::path::Path::new(&dir).join(format!("{name}.png"));
    std::fs::write(path, mcglyph::png::encode(&bitmap, 4)).expect("the capture is written");
}

fn log_of(w: &mut Walker, n: usize) -> Vec<u8> {
    appvar(w, &log_name(n)).expect("the log").1
}

pub fn work_byte(w: &mut Walker, at: usize) -> u8 {
    appvar(w, "MCWORK").expect("the workspace").1[at]
}

/// The finish's visits spent and assigns made so far, V_SPENT and V_FASSIGN of the workspace.
pub fn finish_progress(w: &mut Walker) -> (u16, u16) {
    let work = appvar(w, "MCWORK").expect("the workspace").1;
    let word = |at: usize| u16::from_le_bytes([work[at], work[at + 1]]);
    (word(V_SPENT), word(V_FASSIGN))
}

/// The finish made progress between `before` and `after`: it is cut in the middle of its search, not at its start.
#[track_caller]
pub fn grew(before: (u16, u16), after: (u16, u16), what: &str) {
    assert!(
        after.0 > before.0,
        "{what}: visits spent {before:?} then {after:?}"
    );
    assert!(
        after.1 > before.1,
        "{what}: assigns {before:?} then {after:?}"
    );
}

/// The ring theorem `name`'s screen with the saved proof up to its last step planted and the cursor on that step's row, one
/// tap from the end: the walker, the plan and the label.
pub fn at_last(real: bool, name: &str) -> (Walker, Plan, String) {
    let sweep = Sweep::shipped("ring");
    let plan = plans(&sweep, 0..sweep.len())
        .into_iter()
        .find(|p| p.label == name)
        .unwrap_or_else(|| panic!("ring has {name}"));
    let (w, label) = at_last_of(real, &sweep, &plan);
    (w, plan, label)
}

/// `at_last` for a plan of `sweep` already in hand.
pub fn at_last_of(real: bool, sweep: &Sweep, plan: &Plan) -> (Walker, String) {
    let name = plan.label.as_str();
    let last = plan.moves.len() - 1;
    let prefix = plan.moves[last - 1].after.clone();
    assert_eq!(
        prefix[11], plan.moves[last].goal,
        "{name}: the goal the last step closes"
    );
    let mut w = crate::try_marked::opened_checked(sweep.built, real, sweep.stage(), plan.number);
    plant_prefix(
        &mut w,
        &Close {
            theorem: plan.number,
            step: last,
            hyp: 0,
            prefix,
            after: Vec::new(),
            leading: false,
        },
    );
    let lib = lib_of(sweep.built);
    let label = lib.label(plan.number).to_string();
    w.list.run.shell.at_rest();
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    settled_phases_of(&mut w, &want, &format!("{name}: Try on the prefix"), &|k| {
        lib.label(k).to_string()
    });
    match &plan.moves[last].what {
        Do::Use(hyp) => {
            assert!(w.key(F2, Key::F2), "the Hyps view");
            for _ in 0..*hyp {
                assert!(w.key(DOWN, Key::Down));
            }
        }
        Do::Aply(row) => crate::try_aply::cursor_to(&mut w, row),
    }
    (w, label)
}

/// One idle call of the app's Try screen, run to its end.
fn idle_call(w: &mut Walker) {
    w.list.run.run_to("try_idle_far", WAIT);
    w.list.run.m().resume(1);
}

/// Enter on the last step for the model, a tap for the app, and the first blit passed: the title with the mark.
fn start_finish(w: &mut Walker, label: &str) -> Vec<u8> {
    let list = &mut w.list;
    follow_scan(list, "before the last step");
    list.ui.press(Key::Enter);
    list.log.push(Key::Enter);
    let want = list.shown();
    tap(list, ENTER);
    list.run.reach_blit();
    assert_eq!(
        live_frame_of(list)[PHASE],
        FINISHING,
        "the finish is pending"
    );
    let frame = list.run.pass_blit();
    same_frame("the pending frame", &frame, &pending_titled(label, true));
    capture("finish-pending-mark", &frame);
    want
}

fn long_finish_shows_the_mark_and_ends_on_the_models_frame(real: bool, name: &str) {
    let (mut w, plan, label) = at_last(real, name);
    let n = plan.number;
    let phases = finish_key(&mut w, ENTER, Key::Enter, &label, name);
    assert_eq!(
        phases,
        [FINISHING, SETTLED],
        "{name}: the mark, then the model's frame"
    );
    let log = log_of(&mut w, n);
    let after = &plan.moves.last().expect("a step").after;
    assert_eq!(after[11], 0xFE, "the model finished");
    assert_eq!(
        log[..after.len()],
        after[..],
        "{name}: the saved bytes are the model's"
    );
    same_log(&mut w, n, name);
    for undo in ["first", "second"] {
        let what = format!("{name}: the {undo} Undo of the finished proof");
        w.list.ui.press(Key::F4);
        w.list.log.push(Key::F4);
        let want = w.list.shown();
        w.tap(F4);
        let (_, phases) = settled_phases_of(&mut w, &want, &what, &|_| label.clone());
        println!("{what}: frames {phases:?}");
        if undo == "first" {
            assert_eq!(phases, [SETTLED], "{what}: the copy restores at once");
        } else {
            assert_eq!(
                phases[0], REPLAYING,
                "{what}: the copy is spent, so it replays"
            );
        }
        assert_eq!(phases.last(), Some(&SETTLED), "{what}");
        assert_ne!(w.frame()[FRAME_GOAL], 0xFF, "{what}: a goal is open again");
        same_log(&mut w, n, &what);
        assert_eq!(
            log_of(&mut w, n)[11],
            w.frame()[FRAME_GOAL],
            "{what}: the header"
        );
    }
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn long_grpinva_stub() {
    long_finish_shows_the_mark_and_ends_on_the_models_frame(false, "grpinva");
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn long_grpinva_real() {
    long_finish_shows_the_mark_and_ends_on_the_models_frame(true, "grpinva");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn long_solin_stub() {
    long_finish_shows_the_mark_and_ends_on_the_models_frame(false, "solin");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn long_sbth_stub() {
    long_finish_shows_the_mark_and_ends_on_the_models_frame(false, "sbth");
}

fn only_clear_acts_while_the_finish_runs(real: bool, name: &str) {
    let (mut w, plan, label) = at_last(real, name);
    let n = plan.number;
    let want = start_finish(&mut w, &label);
    idle_call(&mut w);
    let held = log_of(&mut w, n);
    assert_eq!(held[11], 0xFF, "the header says unfinished");
    let pressed = crate::try_keys_pending::keys_change_nothing(&mut w, n, name);
    assert!(
        pressed >= 5,
        "{name}: the finish outlasted only {pressed} keys"
    );
    assert_eq!(log_of(&mut w, n)[..16], held[..16], "{name}: the header");
    to_settled(&mut w.list, &want, &label, name);
    same_log(&mut w, n, name);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn keys_wait_stub() {
    only_clear_acts_while_the_finish_runs(false, "grpinva");
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn keys_wait_real() {
    only_clear_acts_while_the_finish_runs(true, "grpinva");
}

#[derive(Clone, Copy, Debug)]
enum Moment {
    First,
    Middle,
    Recheck,
}

fn clear_leaves_a_proof_whose_reopen_finishes(real: bool, moment: Moment) {
    let name = "grpinva";
    let (mut w, plan, label) = at_last(real, name);
    let n = plan.number;
    start_finish(&mut w, &label);
    match moment {
        Moment::First => {}
        Moment::Middle => {
            let started = finish_progress(&mut w);
            for _ in 0..3 {
                idle_call(&mut w);
            }
            let s = work_byte(&mut w, V_FSTATE);
            assert!(s == 1 || s == 2, "{moment:?}: in the search, V_FSTATE {s}");
            grew(started, finish_progress(&mut w), "after 3 idle slices");
        }
        Moment::Recheck => {
            let mut calls = 0;
            while work_byte(&mut w, V_FSTATE) != FS_RECHECK {
                calls += 1;
                assert!(calls < 60, "the finish never reached its recheck");
                idle_call(&mut w);
            }
        }
    }
    assert_eq!(
        live_frame_of(&mut w.list)[PHASE],
        FINISHING,
        "{moment:?}: still finishing"
    );
    tap(&mut w.list, CLEAR);
    for _ in 0..400 {
        if w.list.run.top_kind() == KIND_THEOREM {
            break;
        }
        w.list.run.run(50_000);
    }
    w.list.run.run(300_000);
    assert_eq!(
        w.list.run.top_kind(),
        KIND_THEOREM,
        "{moment:?}: CLEAR leaves"
    );
    assert!(appvar(&mut w, "MCWORK").is_none(), "the workspace is gone");
    let after = &plan.moves.last().expect("a step").after;
    let mut cut = after.clone();
    cut[11] = 0xFF;
    let sum = u16::from_le_bytes([cut[14], cut[15]]).wrapping_add(1);
    cut[14..16].copy_from_slice(&sum.to_le_bytes());
    assert_eq!(log_of(&mut w, n), cut, "{moment:?}: the log left by CLEAR");
    w.list.ui.press(Key::Clear);
    w.list.log.push(Key::Clear);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: cut,
        })
        .expect("the model takes the proof CLEAR left");
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    tap(&mut w.list, F4);
    let what = format!("{moment:?}: the reopen");
    let list = &mut w.list;
    let mut seen = Vec::new();
    while seen.last() != Some(&MARKED) {
        assert!(seen.len() < 4, "{what}: no mark");
        list.run.reach_blit();
        let phase = live_frame_of(list)[PHASE];
        if phase == MARKED {
            list.run.shell.expect_idle_frame();
        }
        let frame = list.run.pass_blit();
        same_frame(&what, &frame, &pending_titled(&label, phase == MARKED));
        seen.push(phase);
    }
    list.run.run_to_on(TRY_PAGE, "ti_finish", WAIT);
    assert_eq!(
        live_frame_of(list)[PHASE],
        FINISHING,
        "{what}: the replay's end runs the finish in idle slices"
    );
    let rest = to_settled(list, &want, &label, &what);
    assert_eq!(
        rest,
        [SETTLED],
        "{what}: nothing is drawn between the mark and the end"
    );
    let log = log_of(&mut w, n);
    assert_eq!(
        log[..after.len()],
        after[..],
        "{moment:?}: the reopen saves what the model does"
    );
    same_log(&mut w, n, "the reopen");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn clear_first_stub() {
    clear_leaves_a_proof_whose_reopen_finishes(false, Moment::First);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn clear_middle_stub() {
    clear_leaves_a_proof_whose_reopen_finishes(false, Moment::Middle);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn clear_recheck_stub() {
    clear_leaves_a_proof_whose_reopen_finishes(false, Moment::Recheck);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn clear_first_real() {
    clear_leaves_a_proof_whose_reopen_finishes(true, Moment::First);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn clear_middle_real() {
    clear_leaves_a_proof_whose_reopen_finishes(true, Moment::Middle);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn clear_recheck_real() {
    clear_leaves_a_proof_whose_reopen_finishes(true, Moment::Recheck);
}

/// What an auto power down does to the app's RAM: the LCD's pixels land over saveSScreen.
pub fn power_wipe(w: &mut Walker) {
    let shell = &mut w.list.run.shell;
    shell.finish_frame();
    let pixels = shell.lcd_bytes();
    shell.expect_refresh();
    shell.app.poke(SAVE_SCREEN, &pixels);
}

fn a_power_down_while_the_finish_runs_ends_where_it_would_have(real: bool, moment: Moment) {
    let name = "grpinva";
    let (mut w, plan, label) = at_last(real, name);
    let n = plan.number;
    let want = start_finish(&mut w, &label);
    match moment {
        Moment::Recheck => {
            let mut calls = 0;
            while work_byte(&mut w, V_FSTATE) != FS_RECHECK {
                calls += 1;
                assert!(calls < 60, "the finish never reached its recheck");
                idle_call(&mut w);
            }
        }
        _ => {
            for _ in 0..3 {
                idle_call(&mut w);
            }
        }
    }
    w.list.run.run_to("try_idle_far", WAIT);
    assert_eq!(
        work_byte(&mut w, V_FSTATE) == FS_RECHECK,
        matches!(moment, Moment::Recheck),
        "{moment:?}: the finish is at its recheck or not"
    );
    assert_eq!(live_frame_of(&mut w.list)[PHASE], FINISHING);
    power_wipe(&mut w);
    w.tap(LETTER);
    let phases = to_settled(&mut w.list, &want, &label, "after the power down");
    assert_eq!(
        phases,
        [FINISHING, SETTLED],
        "the wake redraws the title with the mark and the finish goes on"
    );
    let after = &plan.moves.last().expect("a step").after;
    assert_eq!(
        log_of(&mut w, n)[..after.len()],
        after[..],
        "the saved bytes are the model's"
    );
    same_log(&mut w, n, "after the wake");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn wake_stub() {
    a_power_down_while_the_finish_runs_ends_where_it_would_have(false, Moment::Middle);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn wake_recheck_stub() {
    a_power_down_while_the_finish_runs_ends_where_it_would_have(false, Moment::Recheck);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn wake_real() {
    a_power_down_while_the_finish_runs_ends_where_it_would_have(true, Moment::Middle);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries"]
fn wake_recheck_real() {
    a_power_down_while_the_finish_runs_ends_where_it_would_have(true, Moment::Recheck);
}

/// `ts` of eg's STUCK source, after the fixture's header: the finish leaves both unknowns unbound.
const STUCK: &str = "
axv $a |- ( ph -> ps ) $.
${
  $d ph ps $.
  $d ps ch $.
  $d ph ch $.
  mk.1 $e |- ( ps -> ch ) $.
  mk $a |- ( ph -> ph ) $.
$}
${
  axy.1 $e |- ( ps -> th ) $.
  axy $a |- ( ph -> ph ) $.
$}
${
  $d ph ps $.
  $d ph th $.
  ts $p |- ( ph -> ph ) $= wph wps wth wps wth axv axy $.
$}
";

fn stuck_built() -> &'static crate::built::Built {
    static BUILT: std::sync::OnceLock<&'static crate::built::Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| crate::built::around("try-finish", &crate::fixture::custom(STUCK)))
}

fn stuck_number() -> usize {
    let lib = lib_of(stuck_built());
    (0..lib.len()).find(|&i| lib.label(i) == "ts").expect("ts")
}

/// The stuck proof's screen after its last step: the frame, with the model's "Not valid yet".
pub fn stuck_not_valid(real: bool) -> (Walker, Vec<u8>) {
    let n = stuck_number();
    let mut w = opened(stuck_built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "mk");
    crate::try_aply::cursor_to(&mut w, "axv");
    let label = lib_of(stuck_built()).label(n).to_string();
    let phases = finish_key(
        &mut w,
        ENTER,
        Key::Enter,
        &label,
        "the finish that leaves unknowns",
    );
    assert_eq!(phases, [SETTLED], "a short finish draws one frame");
    let frame = w.list.run.frame();
    (w, frame)
}

fn a_finish_that_leaves_unknowns_is_not_valid_yet_and_undo_works(real: bool) {
    let n = stuck_number();
    let (mut w, frame) = stuck_not_valid(real);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "no goal");
    show("No open goals / Not valid yet", &frame);
    capture("not-valid-yet", &frame);
    assert_eq!(log_of(&mut w, n)[11], 0xFF, "the header says unfinished");
    same_log(&mut w, n, "not valid yet");
    assert_eq!(
        undo_settled(&mut w, "Undo by the copy"),
        1,
        "a restore draws one frame"
    );
    assert_eq!(w.frame()[FRAME_GOAL], 1, "goal 1 is open again");
    same_log(&mut w, n, "after Undo");
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
fn stuck_stub() {
    a_finish_that_leaves_unknowns_is_not_valid_yet_and_undo_works(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn stuck_real() {
    a_finish_that_leaves_unknowns_is_not_valid_yet_and_undo_works(true);
}

fn a_short_finish_is_the_keys_own_frame(real: bool) {
    let n = number("nv");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::cursor_to(&mut w, "ax-id2");
    let label = lib_of(built()).label(n).to_string();
    let phases = finish_key(&mut w, ENTER, Key::Enter, &label, "the short finish");
    assert_eq!(
        phases,
        [SETTLED],
        "no pending frame between the key and the finished frame"
    );
    assert_eq!(log_of(&mut w, n)[11], 0xFE);
    same_log(&mut w, n, "the short finish");
}

#[test]
fn short_stub() {
    a_short_finish_is_the_keys_own_frame(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn short_real() {
    a_short_finish_is_the_keys_own_frame(true);
}

fn a_saved_ff_opens_finished_and_a_fe_on_open_goals_opens_as_the_log(real: bool) {
    let n = number("nv");
    let steps = [
        (0x80, number("rule") as u16),
        (0x81, number("ax-id2") as u16),
    ];
    let bytes = saved(&header(), n, 0xFF, &steps);
    let (mut w, _) = crate::try_open::kept_bytes(real, "nv", &bytes, true);
    let before = variables(&mut w);
    let label = lib_of(built()).label(n).to_string();
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    tap(&mut w.list, F4);
    let phases = to_settled(&mut w.list, &want, &label, "FFh with no goal opens");
    assert!(phases.len() >= 2, "a replay: {phases:?}");
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    assert_eq!(log_of(&mut w, n)[11], 0xFE, "the finish saved FEh");
    same_log(&mut w, n, "the opened proof");
    assert!(w.key(CLEAR, Key::Clear));
    assert_eq!(
        Some(log_of(&mut w, n)),
        model_bytes(&w),
        "the kept log is the model's"
    );
    assert_eq!(
        variables(&mut w).0.len(),
        before.0.len(),
        "the same variables are there"
    );

    let ax_mp = number("ax-mp") as u16;
    let (mut w, n, bytes) = kept(real, "two", 0xFE, &[(0x80, ax_mp)]);
    let label = lib_of(built()).label(n).to_string();
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    tap(&mut w.list, F4);
    to_settled(&mut w.list, &want, &label, "FEh on open goals");
    assert_ne!(w.frame()[FRAME_GOAL], 0xFF, "a goal is open");
    let log = log_of(&mut w, n);
    assert_eq!(
        log[16..bytes.len()],
        bytes[16..],
        "the steps are as they were"
    );
    assert_eq!(
        log[11],
        w.frame()[FRAME_GOAL],
        "the header names the goal the screen opened on"
    );
    same_log(&mut w, n, "FEh on open goals");
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
fn saved_stub() {
    a_saved_ff_opens_finished_and_a_fe_on_open_goals_opens_as_the_log(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn saved_real() {
    a_saved_ff_opens_finished_and_a_fe_on_open_goals_opens_as_the_log(true);
}

fn the_tree_of_a_finished_proof_with_a_bound_unknown_is_the_models(real: bool) {
    let n = number("nv");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::aply(&mut w, n, "ax-id2");
    assert_eq!(log_of(&mut w, n)[11], 0xFE);
    capture("finished-unknown-candidates", &w.list.run.frame());
    crate::tree_rig::open_tree(&mut w, "the finished proof's Tree view");
    show("Tree of the finished proof", &w.list.run.frame());
    capture("finished-unknown-tree", &w.list.run.frame());
    let (pending, _) =
        crate::try_tree_go::undo_in_the_view(&mut w, "Undo by the copy from the Tree");
    assert_eq!(pending, 0, "a restore has no pending frame");
    assert_eq!(
        live_frame_of(&mut w.list)[FRAME_VIEW],
        crate::tree_rig::TREE,
        "the view stays"
    );
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    same_log(&mut w, n, "after the copy's Undo");
    let (pending, _) = crate::try_tree_go::undo_in_the_view(&mut w, "Undo by replay from the Tree");
    assert!(pending > 0, "a replay draws its pending frame");
    same_log(&mut w, n, "after the replay's Undo");
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
fn tree_stub() {
    the_tree_of_a_finished_proof_with_a_bound_unknown_is_the_models(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn tree_real() {
    the_tree_of_a_finished_proof_with_a_bound_unknown_is_the_models(true);
}

/// A session whose state byte is poked to 0 draws the Not valid yet body. This does not show that try_facts needs its status
/// test on eg_unbound: a refused far call leaves B as the refused calls before it left it, 1 on both OSes (BC = 0100 at
/// tf_bound), so TY_UNBOUND is nonzero with the test taken out too. No state reached through the keys leaves B = 0 there.
fn a_session_the_engine_refuses_is_drawn_as_not_valid(real: bool) {
    let (_stuck, not_valid) = stuck_not_valid(real);
    let n = number("nv");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::aply(&mut w, n, "ax-id2");
    let finished = w.list.run.frame();
    let (at, work) = appvar(&mut w, "MCWORK").expect("the workspace");
    assert_eq!(work[V_STATE], EG_LIVE, "the session is live");
    w.list.run.shell.at_rest();
    w.list.run.shell.app.poke(at + 2 + V_STATE as u16, &[0]);
    power_wipe(&mut w);
    w.tap(LETTER);
    w.list.run.reach_blit();
    let frame = w.list.run.pass_blit();
    w.list.run.run(300_000);
    let title = 12 * 8;
    assert_ne!(frame[title..], finished[title..], "not the finished frame");
    same_frame(
        "the body of Not valid yet",
        &frame[title..],
        &not_valid[title..],
    );
}

#[test]
fn refused_session_stub() {
    a_session_the_engine_refuses_is_drawn_as_not_valid(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn refused_session_real() {
    a_session_the_engine_refuses_is_drawn_as_not_valid(true);
}
