//! A finish the engine refuses, on the Try screen: the notice of the model's refusal, titled by the step that closed the last
//! goal, the step taken back and the goal it began on on screen again, whether the key or a reopened proof ran the finish.
//! The library is the model's fixture of crates/mcedit/tests/trial_finish.rs, 21 variables of wff, whose last step leaves two
//! unknowns that nothing fits: the finish passes 400 assigns. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::KERNEL_PAGE;
use crate::built::{Built, around};
use crate::checkrig::WAIT;
use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::{FINISHING, capture};
use crate::try_open::plant;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::{FRAME_GOAL, appvar, log_name, model_bytes, same_log, saved};
use crate::ui_support::same_frame;
use mcui::{Key, SavedProof};
use std::sync::OnceLock;

const TOO_LARGE: &str = "Its proof is too large";
/// The chain of `ru` steps in front of the last two of `tl`, long enough that its replay shows the mark.
const CHAIN: usize = 10;

/// The fixture's source with `variables` wff variables besides ph, ps, ch and th: 16 makes the last step's finish pass 400
/// assigns, 12 leaves it well under the cap, still long enough to run in idle slices.
pub fn statements(variables: usize) -> String {
    let more: String = (0..variables).map(|i| format!(" v{i}")).collect();
    let floats: String = (0..variables)
        .map(|i| format!("wv{i} $f wff v{i} $.\nax{i} $a |- ( v{i} -> v{i} ) $.\n"))
        .collect();
    format!(
        "$v{more} $.\n{floats}axv $a |- ( ph -> ps ) $.\n\
         ${{ $d ps ch $. ax.1 $e |- ( ps -> ch ) $. ax $a |- ( ph -> ph ) $. $}}\n\
         ${{ $d ps ch $. axw.1 $e |- ( ps -> ch ) $. axw.2 $e |- ( ph -> th ) $. axw $a |- ( ph -> ph ) $. $}}\n\
         ${{ ru.1 $e |- ( ph -> ps ) $. ru $a |- ( ph -> ps ) $. $}}\n\
         tn $p |- ( ph -> ph ) $= wph wph axv $.\n\
         tl $p |- ( ph -> ph ) $= wph wph axv $.\n\
         ${{ tc.1 $e |- ( ph -> ps ) $. tc $p |- ( ph -> ph ) $= wph wph axv $. $}}\n"
    )
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-refused", &crate::fixture::custom(&statements(16))))
}

pub fn number(name: &str) -> usize {
    number_in(built(), name)
}

pub fn number_in(built: &Built, name: &str) -> usize {
    let lib = lib_of(built);
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

fn header(built: &Built) -> Vec<u8> {
    let mut h = lib_of(built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    h
}

/// A saved form with no goal on screen, as the calculator saves a proof it left in a finish: each step a goal and a label.
fn log_of_steps(theorem: &str, steps: &[(u8, &str)]) -> Vec<u8> {
    log_of_steps_in(built(), theorem, steps)
}

pub fn log_of_steps_in(built: &Built, theorem: &str, steps: &[(u8, &str)]) -> Vec<u8> {
    let words: Vec<(u8, u16)> = steps
        .iter()
        .map(|&(goal, label)| {
            let word = if label == "tc.1" {
                0x4000
            } else {
                number_in(built, label) as u16
            };
            (0x80 | goal, word)
        })
        .collect();
    saved(&header(built), number_in(built, theorem), 0xFF, &words)
}

pub fn label_of(n: usize) -> String {
    label_in(built(), n)
}

pub fn label_in(built: &Built, n: usize) -> String {
    lib_of(built).label(n).to_string()
}

/// How a step ended the proof: an apply of a row of the Candidates view or a close by a hypothesis of the Hyps view.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    Apply,
    Use,
}

impl Step {
    pub fn title(self) -> &'static str {
        match self {
            Step::Apply => "Apply",
            Step::Use => "Use",
        }
    }
    pub fn theorem(self) -> &'static str {
        match self {
            Step::Apply => "tn",
            Step::Use => "tc",
        }
    }
    pub fn steps(self) -> Vec<(u8, &'static str)> {
        match self {
            Step::Apply => vec![(0, "ax"), (1, "axv")],
            Step::Use => vec![(0, "axw"), (1, "axv"), (2, "tc.1")],
        }
    }
}

/// The settled Try screen of `step`'s theorem with every step but the last taken, and the key that takes the last: the walker and
/// the theorem's number.
pub fn before_the_last(real: bool, step: Step) -> (Walker, usize) {
    before_the_last_in(built(), real, step)
}

pub fn before_the_last_in(built: &'static Built, real: bool, step: Step) -> (Walker, usize) {
    let n = number_in(built, step.theorem());
    let mut w = opened(built, real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    let all = step.steps();
    for &(_, label) in &all[..all.len() - 1] {
        crate::try_aply::aply(&mut w, n, label);
    }
    match step {
        Step::Apply => crate::try_aply::cursor_to(&mut w, "axv"),
        Step::Use => {
            assert!(w.key(F2, Key::F2), "the Hyps view");
        }
    }
    follow_scan(&mut w.list, "before the last step");
    (w, n)
}

/// The blits after a key until the notice is on top, whose frame is `want`: the phases of the frames before it, each the title
/// of the pending frame with the mark.
#[track_caller]
pub fn to_notice(
    list: &mut Lister,
    want: &[u8],
    label: &str,
    what: &str,
    modeled: bool,
) -> Vec<u8> {
    let mut phases: Vec<u8> = Vec::new();
    for _ in 0..40 {
        list.run.reach_blit();
        if list.run.top_kind() == KIND_NOTICE {
            let frame = list.run.pass_blit();
            same_frame(what, &frame, want);
            list.run.run(300_000);
            if modeled {
                assert_eq!(list.run.depth(), list.ui.depth(), "{what}: depth");
            }
            return phases;
        }
        let phase = live_frame_of(list)[PHASE];
        let patch = phase == MARKED || (phase == FINISHING && phases.last() == Some(&REPLAYING));
        if patch {
            list.run.shell.expect_idle_frame();
        }
        let frame = list.run.pass_blit();
        assert!(
            [REPLAYING, MARKED, FINISHING].contains(&phase),
            "{what}: phase {phase} before the notice"
        );
        same_frame(
            &format!("{what}: pending frame, phase {phase}"),
            &frame,
            &pending_titled(label, phase != REPLAYING),
        );
        phases.push(phase);
    }
    panic!("{what}: no notice");
}

/// The notice on top is the text number `number`, of `title`'s refusal.
pub fn the_notice_is(w: &mut Walker, title: &str, number: u8) {
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    let frame = live_frame(w);
    assert_eq!(frame[2], number, "{title}: the notice's text number");
}

/// What the app and the model hold once the refusal's notice is closed: the settled Try screen on the goal the step began on.
/// A refusal in the key's own calls took the step back by the copy, so the one frame drawn is the settled one; a refusal after a
/// replay has no copy, so the step went back by replay and the frames start with the replaying one (`replayed`).
#[track_caller]
pub fn closed_and_back(
    w: &mut Walker,
    goal: u8,
    what: &str,
    modeled: bool,
    hyps: bool,
    replayed: bool,
    label: &str,
) {
    let list = &mut w.list;
    if modeled {
        list.ui.press(Key::Clear);
        list.log.push(Key::Clear);
    }
    if !modeled {
        // The model has no refusal for the work cap, so it stays where the step began; the calculator lands as after Undo.
        if hyps {
            list.ui.press(Key::F2);
        }
        for _ in 0..40 {
            list.ui.press(Key::Up);
        }
    }
    list.ui.set_filling(Some(0));
    list.ui.set_filling_mark(false);
    let want = list.shown();
    tap(list, CLEAR);
    let mut phases = Vec::new();
    for _ in 0..40 {
        list.run.reach_blit();
        let live = live_frame_of(list);
        let phase = live[PHASE];
        if phase == MARKED {
            list.run.shell.expect_idle_frame();
        }
        let frame = list.run.pass_blit();
        phases.push(phase);
        if phase == SETTLED {
            same_frame(&format!("{what}: the notice closed"), &frame, &want);
            break;
        }
        same_frame(
            &format!("{what}: pending frame, phase {phase}"),
            &frame,
            &pending_titled(label, phase == MARKED),
        );
    }
    assert_eq!(phases.last(), Some(&SETTLED), "{what}: settled");
    if replayed {
        assert_eq!(phases[0], REPLAYING, "{what}: the step went back by replay");
    } else {
        assert_eq!(phases, [SETTLED], "{what}: the step went back by the copy");
    }
    let mut scanned = false;
    for _ in 0..400 {
        if matches!(scan_state(list), Some((_, true, _))) {
            scanned = true;
            break;
        }
        list.run.run(100_000);
    }
    assert!(scanned, "{what}: the scan never ended");
    list.run.run(300_000);
    list.ui.set_filling(None);
    let whole = list.shown();
    same_frame(&format!("{what}: the list"), &list.run.frame(), &whole);
    assert_eq!(list.run.depth(), list.ui.depth(), "{what}: depth");
    assert_eq!(w.frame()[FRAME_GOAL], goal, "{what}: the goal is back");
    println!("{what}: frames after the notice {phases:?}");
}

fn the_key_that_ends_the_proof_is_refused_and_taken_back(real: bool, step: Step) {
    let (mut w, n) = before_the_last(real, step);
    let label = label_of(n);
    let before_bytes = model_bytes(&w).expect("the model keeps the proof");
    let goal_before = w.frame()[FRAME_GOAL];
    let list = &mut w.list;
    list.ui.press(Key::Enter);
    list.log.push(Key::Enter);
    let want = list.shown();
    let steps_before = u16::from_le_bytes(before_bytes[12..14].try_into().unwrap());
    tap(list, ENTER);
    let phases = to_notice(list, &want, &label, &format!("{step:?}"), true);
    println!("{step:?}: frames before the notice {phases:?}");
    assert_eq!(phases, [FINISHING], "the finish went pending first");
    the_notice_is(
        &mut w,
        step.title(),
        22 + u8::from(matches!(step, Step::Apply)),
    );
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(
        u16::from_le_bytes([log[12], log[13]]),
        steps_before,
        "the log is cut to the steps before"
    );
    assert_eq!(log[11], goal_before, "the header names the goal again");
    same_log(&mut w, n, "under the notice");
    capture(
        &format!("refused-{}-notice", step.title().to_lowercase()),
        &list_frame(&mut w),
    );
    closed_and_back(
        &mut w,
        goal_before,
        &format!("{step:?}"),
        true,
        matches!(step, Step::Use),
        false,
        &label,
    );
    assert_eq!(
        model_bytes(&w).expect("kept"),
        before_bytes,
        "the model's bytes"
    );
    same_log(&mut w, n, "after the notice");
    capture(
        &format!("refused-{}-back", step.title().to_lowercase()),
        &list_frame(&mut w),
    );
    let phases = undo(&mut w, "Undo after the refusal");
    println!("{step:?}: Undo drew {phases:?}");
    assert!(
        phases.len() >= 2,
        "the copy is spent, so Undo replays: {phases:?}"
    );
    same_log(&mut w, n, "after Undo");
}

fn undo(w: &mut Walker, what: &str) -> Vec<u8> {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    settled_phases_of(w, &want, what, &|k| label_of(k)).1
}

fn list_frame(w: &mut Walker) -> Vec<u8> {
    w.list.run.frame()
}

#[test]
fn apply_search_stub() {
    the_key_that_ends_the_proof_is_refused_and_taken_back(false, Step::Apply);
}

#[test]
fn use_search_stub() {
    the_key_that_ends_the_proof_is_refused_and_taken_back(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn apply_search_real() {
    the_key_that_ends_the_proof_is_refused_and_taken_back(true, Step::Apply);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn use_search_real() {
    the_key_that_ends_the_proof_is_refused_and_taken_back(true, Step::Use);
}

/// CLEAR in a pending finish leaves the proof; its reopen replays, then the finish is refused in an idle slice and the notice is
/// the model's, the proof kept without the last group.
fn a_reopened_proof_whose_finish_is_refused(real: bool, step: Step) {
    let (mut w, n) = before_the_last(real, step);
    let label = label_of(n);
    let list = &mut w.list;
    tap(list, ENTER);
    list.run.reach_blit();
    assert_eq!(
        live_frame_of(list)[PHASE],
        FINISHING,
        "the finish is pending"
    );
    list.run.pass_blit();
    tap(list, CLEAR);
    for _ in 0..400 {
        if w.list.run.top_kind() == KIND_THEOREM {
            break;
        }
        w.list.run.run(50_000);
    }
    w.list.run.run(300_000);
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "CLEAR leaves");
    let cut = log_of_steps(step.theorem(), &step.steps());
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(log[..cut.len()], cut[..], "the log CLEAR left");
    let depth = w.list.ui.depth();
    w.list.ui.press(Key::Clear);
    w.list.log.push(Key::Clear);
    if w.list.ui.depth() == depth {
        w.list.ui.press(Key::Clear);
        w.list.log.push(Key::Clear);
    }
    assert_eq!(w.list.ui.depth(), depth - 1, "the model leaves the proof");
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: cut.clone(),
        })
        .expect("the model takes the proof CLEAR left");
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    let goal = {
        let kept = model_bytes(&w).expect("the cut proof is kept at once");
        kept[11]
    };
    tap(&mut w.list, F4);
    let phases = to_notice(
        &mut w.list,
        &want,
        &label,
        &format!("{step:?}: the reopen"),
        true,
    );
    println!("{step:?}: reopen frames before the notice {phases:?}");
    assert_eq!(phases.last(), Some(&FINISHING), "the finish ran pending");
    same_log(&mut w, n, "the reopen under the notice");
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(
        usize::from(log[12]),
        step.steps().len() - 1,
        "the last group is cut"
    );
    assert_eq!(log[11], goal, "the goal the group began on");
    capture(
        &format!("reopen-{}-notice", step.title().to_lowercase()),
        &w.list.run.frame(),
    );
    closed_and_back(
        &mut w,
        goal,
        &format!("{step:?} reopen"),
        true,
        false,
        true,
        &label,
    );
    same_log(&mut w, n, "the reopen, notice closed");
}

#[test]
fn apply_reopen_stub() {
    a_reopened_proof_whose_finish_is_refused(false, Step::Apply);
}

#[test]
fn use_reopen_stub() {
    a_reopened_proof_whose_finish_is_refused(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn apply_reopen_real() {
    a_reopened_proof_whose_finish_is_refused(true, Step::Apply);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn use_reopen_real() {
    a_reopened_proof_whose_finish_is_refused(true, Step::Use);
}

/// The visit cap of the engine's unification, patched to refuse the first visit of a check once the finish has started.
fn patch_visit_cap(w: &mut Walker, to: u8) {
    let at = w.list.run.shell.app.label("eg_visit") + 15;
    w.list
        .run
        .m()
        .load_flash(KERNEL_PAGE, usize::from(at - 0x4000), &[to]);
}

fn a_finish_past_the_visit_cap_is_refused_and_taken_back(real: bool, step: Step) {
    let (mut w, n) = before_the_last(real, step);
    let label = label_of(n);
    let before_bytes = model_bytes(&w).expect("the model keeps the proof");
    let goal_before = w.frame()[FRAME_GOAL];
    let at = w.list.run.shell.app.label("eg_visit") + 15;
    let cap = w
        .list
        .run
        .m()
        .read_flash(KERNEL_PAGE, usize::from(at - 0x4000), 1)[0];
    assert_eq!(cap, 8, "the cap's high byte is where the patch goes");
    let want = model::notice(step.title(), TOO_LARGE);
    tap(&mut w.list, ENTER);
    w.list.run.run_to_on(KERNEL_PAGE, "eg_finish", WAIT);
    patch_visit_cap(&mut w, 0);
    let phases = to_notice(
        &mut w.list,
        &want,
        &label,
        &format!("{step:?} visit cap"),
        false,
    );
    println!("{step:?}: frames before the notice {phases:?}");
    assert!(
        phases.is_empty(),
        "the key's own refusal draws no pending frame"
    );
    patch_visit_cap(&mut w, cap);
    same_log(&mut w, n, "under the notice");
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(log[11], goal_before, "the header names the goal again");
    closed_and_back(
        &mut w,
        goal_before,
        &format!("{step:?} visit cap"),
        false,
        matches!(step, Step::Use),
        false,
        &label,
    );
    assert_eq!(
        model_bytes(&w).expect("kept"),
        before_bytes,
        "the model's bytes"
    );
    same_log(&mut w, n, "after the notice");
    let phases = undo(&mut w, "Undo after the refusal");
    assert!(
        phases.len() >= 2,
        "the copy is spent, so Undo replays: {phases:?}"
    );
}

#[test]
fn apply_cap_stub() {
    a_finish_past_the_visit_cap_is_refused_and_taken_back(false, Step::Apply);
}

#[test]
fn use_cap_stub() {
    a_finish_past_the_visit_cap_is_refused_and_taken_back(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn apply_cap_real() {
    a_finish_past_the_visit_cap_is_refused_and_taken_back(true, Step::Apply);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn use_cap_real() {
    a_finish_past_the_visit_cap_is_refused_and_taken_back(true, Step::Use);
}

/// A reopened proof of `CHAIN` + 2 steps whose finish is refused: the replay behind the notice is long enough to show the mark,
/// and goes on once the notice is closed.
fn a_long_replay_goes_on_behind_the_refusal(real: bool) {
    let n = number("tl");
    let mut steps: Vec<(u8, &str)> = (0..CHAIN).map(|i| (i as u8, "ru")).collect();
    steps.push((CHAIN as u8, "ax"));
    steps.push((CHAIN as u8 + 1, "axv"));
    let bytes = log_of_steps("tl", &steps);
    let mut w = opened(built(), real, n);
    plant(&mut w, &log_name(n), &bytes);
    w.list
        .ui
        .restore_proof(SavedProof { library: 0, bytes })
        .expect("the model takes the saved proof");
    let label = label_of(n);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    tap(&mut w.list, F4);
    let phases = to_notice(&mut w.list, &want, &label, "the long reopen", true);
    println!("long reopen: frames before the notice {phases:?}");
    assert!(
        phases.contains(&MARKED),
        "the replay showed the mark: {phases:?}"
    );
    same_log(&mut w, n, "under the notice");
    let goal = model_bytes(&w).expect("kept")[11];
    let list = &mut w.list;
    list.ui.press(Key::Clear);
    list.log.push(Key::Clear);
    let want = list.shown();
    tap(list, CLEAR);
    let (_, phases) = settled_phases_of(&mut w, &want, "the replay behind the notice", &|k| {
        label_of(k)
    });
    println!("long reopen: after the notice {phases:?}");
    assert!(
        phases.contains(&MARKED),
        "the replay behind it shows the mark: {phases:?}"
    );
    assert_eq!(w.frame()[FRAME_GOAL], goal);
    same_log(&mut w, n, "after the replay");
}

#[test]
fn long_reopen_stub() {
    a_long_replay_goes_on_behind_the_refusal(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn long_reopen_real() {
    a_long_replay_goes_on_behind_the_refusal(true);
}
