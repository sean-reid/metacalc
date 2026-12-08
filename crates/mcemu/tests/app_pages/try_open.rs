//! Try on a theorem that has a saved proof, through the shell: the open replays the log in idle slices behind a pending
//! frame and ends on the frame the host model draws, the open's refusals leave the variables as they were, a key during
//! the replay is dropped but CLEAR, Undo by replay, the limit of 16 proofs and a goal that holds an unknown. The saved
//! proof is an AppVar written into the app's memory, and for the model a restored proof of the same bytes. Each body
//! runs on the stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use crate::try_views::*;
use crate::ui_support::same_frame;
use mcemu::Reached;
use mcui::{Key, SavedProof};

const OP1: u16 = 0x8478;
const STOP: u16 = 0x7FE0;
const FULL: &str = "Sixteen proofs are kept, delete one to start another";
/// The driver and the stack of an OS call: the 69 bytes of saveSScreen the screens leave free. The app's own driver
/// and stack lie inside the variables' heap, which a call that deletes a variable moves under the stack.
const CALL_DRIVER: u16 = crate::frame_rig::CALL_RAM.0;
const CALL_STACK: u16 = crate::frame_rig::CALL_RAM.0 + crate::frame_rig::CALL_RAM.1;

/// Runs the app's own entry-page routines `labels` in turn with HL = `hl` and OP1 = the AppVar `name`, from the machine
/// where the shell waits for a key, which keeps its registers. Returns DE of the last.
pub fn os_calls(w: &mut Walker, labels: &[&str], name: &str, hl: u16) -> u16 {
    w.list.run.shell.at_rest();
    os_calls_here(w, labels, name, hl)
}

/// `os_calls` from wherever the machine is stopped, with the registers and the bank in port 6 as it found them.
pub fn os_calls_here(w: &mut Walker, labels: &[&str], name: &str, hl: u16) -> u16 {
    os_run(w, labels, name, [0x1234, 0x1234, hl]).de
}

/// The routines `labels` in turn from the registers `[bc, de, hl]`; the registers the last one left.
pub fn os_run(w: &mut Walker, labels: &[&str], name: &str, regs: [u16; 3]) -> mcemu::Regs {
    let app = &mut w.list.run.shell.app;
    let mut code = Vec::new();
    for label in labels {
        let [l, h] = app.label(label).to_le_bytes();
        code.extend([0xCD, l, h]);
    }
    os_run_with(w, &code, name, regs, CALL_STACK)
}

/// The machine code `code` run in the driver with OP1 = the AppVar `name`, from `[bc, de, hl]`, on a stack at `stack`.
pub fn os_run_with(
    w: &mut Walker,
    code: &[u8],
    name: &str,
    [bc, de, hl]: [u16; 3],
    stack: u16,
) -> mcemu::Regs {
    let app = &mut w.list.run.shell.app;
    let mut op1 = vec![0x15u8];
    op1.extend(name.bytes());
    op1.push(0);
    app.poke(OP1, &op1);
    let saved = app.m.regs();
    let bank = app.m.in_port(0x06);
    let driver = CALL_DRIVER;
    let mut code = code.to_vec();
    code.extend([0xC3, STOP as u8, (STOP >> 8) as u8]);
    let m = &mut app.m;
    m.load_ram(driver, &code);
    m.out_port(0x06, crate::realos::BASE);
    m.set_regs(&mcemu::Regs {
        af: 0xFF,
        bc,
        de,
        hl,
        ix: 0x1234,
        iy: 0x89F0,
        sp: stack,
        pc: driver,
        af2: 0x2222,
        bc2: 0x3333,
        de2: 0x4444,
        hl2: 0x5555,
        i: 0xFF,
        iff1: 0,
        iff2: 0,
        im: 1,
    });
    let start = m.clock();
    let mut reached = m.run_to(crate::realos::BASE, STOP, 200_000_000);
    while reached == Reached::Vector38 {
        reached = m.run_to(crate::realos::BASE, STOP, 200_000_000);
    }
    assert_eq!(reached, Reached::Target);
    println!("{} T-states", m.clock().wrapping_sub(start));
    let back = m.regs();
    m.out_port(0x06, bank);
    m.set_regs(&saved);
    back
}

/// The AppVar `name` holding `data`.
pub fn plant(w: &mut Walker, name: &str, data: &[u8]) {
    let de = os_calls(w, &["ts_os_create"], name, data.len() as u16);
    w.list.run.shell.app.m.load_ram(de + 2, data);
}

pub fn header() -> Vec<u8> {
    let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    h
}

/// The theorem screen of `theorem` with the log `bytes` in its AppVar, and the model holding the same proof.
pub fn kept_bytes(real: bool, theorem: &str, bytes: &[u8], model: bool) -> (Walker, usize) {
    let n = number(theorem);
    let mut w = opened(built(), real, n);
    plant(&mut w, &log_name(n), bytes);
    if model {
        w.list
            .ui
            .restore_proof(SavedProof {
                library: 0,
                bytes: bytes.to_vec(),
            })
            .expect("the model takes the saved proof");
    }
    (w, n)
}

pub fn kept(real: bool, theorem: &str, goal: u8, steps: &[(u8, u16)]) -> (Walker, usize, Vec<u8>) {
    let n = number(theorem);
    let bytes = saved(&header(), n, goal, steps);
    let (w, n) = kept_bytes(real, theorem, &bytes, true);
    (w, n, bytes)
}

/// Try for the app and the model, waiting for the replay to settle: the frames the app drew.
#[track_caller]
pub fn try_settled(w: &mut Walker, what: &str) -> Vec<Vec<u8>> {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    settled(w, &want, what)
}

/// The steps that apply `rule` to the newest goal `n` times: each leaves a goal that holds an unknown.
pub fn chain(n: usize) -> Vec<(u8, u16)> {
    (0..n)
        .map(|i| (0x80 | i as u8, number("rule") as u16))
        .collect()
}

/// The most steps of the chain on `nv` that the model takes.
pub fn longest() -> usize {
    let n = number("nv");
    (1..=96)
        .take_while(|&k| {
            let bytes = saved(&header(), n, k as u8, &chain(k));
            model::ui(built(), &[])
                .restore_proof(SavedProof { library: 0, bytes })
                .is_ok()
        })
        .last()
        .expect("one step is taken")
}

/// A theorem's label, the goal on screen and the saved steps.
type Case = (&'static str, u8, Vec<(u8, u16)>);

fn saved_proofs_open_by_replay_and_end_on_the_models_frame(real: bool) {
    let (ax_mp, k) = (number("ax-mp") as u16, longest());
    println!("the longest chain the model takes: {k} steps");
    assert!(k > 20, "a long proof: {k}");
    let cases: Vec<Case> = vec![
        ("one", 0xFE, vec![(0x80, 0x4000)]),
        ("pick", 0xFE, vec![(0x80, 0x4001)]),
        ("two", 2, vec![(0x80, ax_mp)]),
        ("two", 1, vec![(0x80, ax_mp)]),
        ("two", 1, vec![(0x80, ax_mp), (0x82, 0x4001)]),
        (
            "two",
            0xFE,
            vec![(0x80, ax_mp), (0x82, 0x4001), (0x81, 0x4000)],
        ),
        ("nv", k as u8, chain(k)),
    ];
    for (i, (name, goal, steps)) in cases.into_iter().enumerate() {
        let (mut w, n, bytes) = kept(real, name, goal, &steps);
        let before = variables(&mut w);
        let frames = try_settled(&mut w, &format!("Try on {name} with {} steps", steps.len()));
        assert!(frames.len() >= 2, "{name}: the pending frame comes first");
        if i == 0 || i == 6 {
            show("the pending frame", &frames[0]);
            show("the settled frame", frames.last().unwrap());
        }
        assert_eq!(w.frame()[PHASE], 1, "{name}: the screen is settled");
        if name == "two" && steps.len() == 1 {
            assert_eq!(
                w.frame()[FRAME_GOAL],
                goal,
                "the saved goal is open and is where the replay lands"
            );
        }
        let (_, held) = appvar(&mut w, &log_name(n)).expect("the log");
        assert_eq!(
            held[..bytes.len()],
            bytes[..],
            "{name}: the open leaves the log's bytes"
        );
        same_log(&mut w, n, name);
        assert!(w.key(CLEAR, Key::Clear), "{name}: CLEAR leaves");
        same_vars(name, &variables(&mut w), &before);
    }
}

#[test]
fn open_saved_stub() {
    saved_proofs_open_by_replay_and_end_on_the_models_frame(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn open_saved_real() {
    saved_proofs_open_by_replay_and_end_on_the_models_frame(true);
}

/// A refusal: `bytes` is the log of `theorem`'s AppVar, the notice is the model's own for `text`.
fn refused(real: bool, theorem: &str, bytes: &[u8], text: &str, number: Option<u8>) {
    let (w, n) = kept_bytes(real, theorem, bytes, false);
    refused_in(w, n, bytes, text, number);
}

/// `refused` on the theorem screen of `n` in `w`, whose AppVar already holds `bytes`.
pub fn refused_in(mut w: Walker, n: usize, bytes: &[u8], text: &str, number: Option<u8>) {
    println!("refusal: {text}");
    let before = variables(&mut w);
    w.tap(F4);
    let want = model::notice("Prove", text);
    let mut frames = Vec::new();
    for _ in 0..200 {
        let frame = crate::try_pending::next_try_blit(&mut w.list);
        let done = frame == want;
        frames.push(frame);
        if done {
            break;
        }
    }
    same_frame(text, frames.last().unwrap(), &want);
    if let Some(number) = number {
        assert_eq!(live_frame(&mut w)[5], number, "{text}: the notice's number");
    }
    w.list.run.run(300_000);
    same_vars(text, &variables(&mut w), &before);
    assert!(appvar(&mut w, "MCWORK").is_none(), "{text}: no workspace");
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the proof is kept");
    assert_eq!(log, bytes, "{text}: the log's bytes");
    w.tap(CLEAR);
    w.list.run.run(600_000);
    assert_eq!(
        w.list.run.top_kind(),
        KIND_THEOREM,
        "{text}: CLEAR goes back"
    );
    same_vars(text, &variables(&mut w), &before);
}

fn the_open_refuses_what_the_model_refuses_and_changes_nothing(real: bool) {
    let h = header();
    let good = saved(&h, number("one"), 0xFF, &[(0x80, 0x4000)]);
    let damaged = "the saved proof is damaged";
    let mut sum = good.clone();
    sum[14] ^= 1;
    refused(real, "one", &sum, damaged, None);
    let mut count = good.clone();
    count[12] = 2;
    refused(real, "one", &count, damaged, None);
    let mut over = good.clone();
    over[12] = 97;
    refused(real, "one", &over, damaged, None);
    let mut library = good.clone();
    library[5] ^= 1;
    refused(real, "one", &library, "the library has changed", Some(11));
    let other = saved(&h, number("two"), 0xFF, &[]);
    refused(
        real,
        "one",
        &other,
        "the saved proof is for another theorem",
        Some(13),
    );
    let step = saved(&h, number("one"), 0xFF, &[(0x80, 0x4005)]);
    refused(real, "one", &step, damaged, None);
    let no_match = saved(&h, number("pick"), 0xFF, &[(0x80, 0x4000)]);
    refused(real, "pick", &no_match, damaged, None);
}

#[test]
fn open_refused_stub() {
    the_open_refuses_what_the_model_refuses_and_changes_nothing(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn open_refused_real() {
    the_open_refuses_what_the_model_refuses_and_changes_nothing(true);
}

fn a_key_during_the_replay_is_dropped_and_clear_leaves_with_the_log_as_it_was(real: bool) {
    let k = longest();
    let (mut w, n, bytes) = kept(real, "nv", k as u8, &chain(k));
    let before = variables(&mut w);
    w.tap(F4);
    let pending = crate::try_pending::next_try_blit(&mut w.list);
    assert_eq!(live_frame(&mut w)[PHASE], REPLAYING);
    same_frame("pending", &pending, &pending_frame(n, false));
    let first = crate::try_pending::next_try_blit(&mut w.list);
    let lf = live_frame(&mut w);
    show("the busy mark", &first);
    assert_eq!(lf[PHASE], MARKED, "replaying with the mark: {lf:?}");
    same_frame("the mark", &first, &pending_frame(n, true));
    for (scan, name) in [
        (ENTER, "Enter"),
        (F4, "Undo"),
        (F1, "F1"),
        (DOWN, "Down"),
        (F5, "Tree"),
    ] {
        w.tap(scan);
        let now = live_frame(&mut w);
        assert!(
            now[PHASE] == MARKED,
            "{name} came during the replay, which is still going"
        );
        assert_eq!(now[..4], live_frame(&mut w)[..4]);
    }
    assert!(w.list.run.blits() >= 1);
    drop(first);
    w.tap(CLEAR);
    w.list.run.run(600_000);
    assert_eq!(
        w.list.run.top_kind(),
        KIND_THEOREM,
        "CLEAR left during the replay"
    );
    same_vars("CLEAR during the replay", &variables(&mut w), &before);
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(log, bytes, "the log is as it was");
    same_frame("the theorem screen", &w.list.run.frame(), &w.list.shown());
    let frames = try_settled(&mut w, "Try again");
    assert!(frames.len() >= 2);
}

#[test]
fn replay_keys_stub() {
    a_key_during_the_replay_is_dropped_and_clear_leaves_with_the_log_as_it_was(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn replay_keys_real() {
    a_key_during_the_replay_is_dropped_and_clear_leaves_with_the_log_as_it_was(true);
}

fn undo_by_replay_takes_a_reopened_proof_down_and_use_and_undo_follow_the_model(real: bool) {
    let ax_mp = number("ax-mp") as u16;
    let (mut w, n, _) = kept(real, "two", 1, &[(0x80, ax_mp), (0x82, 0x4001)]);
    try_settled(&mut w, "the open");
    same_log(&mut w, n, "after the open");
    assert!(undo_settled(&mut w, "the first Undo") > 1, "replays");
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    same_log(&mut w, n, "after the first Undo");
    use_hyp(&mut w, 1, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    same_log(&mut w, n, "Use after Undo");
    assert_eq!(undo_settled(&mut w, "Undo by restore"), 1, "no replay");
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    same_log(&mut w, n, "Undo by restore");
    assert!(undo_settled(&mut w, "Undo by replay") > 1);
    assert_eq!(w.frame()[FRAME_GOAL], 0);
    same_log(&mut w, n, "after the last step");
    notice_and_back(&mut w, F4, Key::F4, "nothing to undo");
    assert!(w.key(CLEAR, Key::Clear));
    assert!(appvar(&mut w, &log_name(n)).is_none(), "no step, no AppVar");
}

#[test]
fn undo_replay_stub() {
    undo_by_replay_takes_a_reopened_proof_down_and_use_and_undo_follow_the_model(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn undo_replay_real() {
    undo_by_replay_takes_a_reopened_proof_down_and_use_and_undo_follow_the_model(true);
}

fn the_seventeenth_proof_is_refused_and_a_kept_one_opens_whatever_the_count(real: bool) {
    let h = header();
    let log = |k: usize| saved(&h, number(&format!("k{k}")), 0xFE, &[(0x80, 0x4000)]);
    for (kept_proofs, opens) in [(16usize, 16usize), (15, 16), (16, 3)] {
        let mut w = opened(built(), real, number(&format!("k{opens}")));
        for k in 0..kept_proofs {
            let bytes = log(k);
            plant(&mut w, &log_name(number(&format!("k{k}"))), &bytes);
            w.list
                .ui
                .restore_proof(SavedProof { library: 0, bytes })
                .expect("the model holds it");
        }
        let before = variables(&mut w);
        match (kept_proofs, opens) {
            (16, 16) => {
                assert!(w.key(F4, Key::F4), "the notice is drawn");
                assert_eq!(w.list.run.top_kind(), KIND_TRY, "the screen's own notice");
                assert_eq!(w.frame()[PHASE], 4);
                assert_eq!(live_frame(&mut w)[5], 12, "the notice's number");
                same_frame(
                    "the 17th proof",
                    &w.list.run.frame(),
                    &model::notice("Prove", FULL),
                );
                same_vars("the 17th proof", &variables(&mut w), &before);
                assert!(w.key(CLEAR, Key::Clear));
                same_vars("back", &variables(&mut w), &before);
            }
            (15, _) => {
                let frames = try_settled(&mut w, "the 16th proof opens");
                assert_eq!(frames.len(), 1, "a new proof has no replay");
                assert!(w.key(CLEAR, Key::Clear));
            }
            _ => {
                let frames = try_settled(&mut w, "a kept proof opens at the limit");
                assert!(frames.len() >= 2, "it replays: the pending frame first");
                assert_eq!(w.frame()[PHASE], 1, "the screen is settled");
                assert!(w.key(CLEAR, Key::Clear));
                same_vars("closed", &variables(&mut w), &before);
            }
        }
    }
}

#[test]
fn limit_stub() {
    the_seventeenth_proof_is_refused_and_a_kept_one_opens_whatever_the_count(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn limit_real() {
    the_seventeenth_proof_is_refused_and_a_kept_one_opens_whatever_the_count(true);
}

fn a_goal_that_holds_an_unknown_takes_use_undo_and_leaving(real: bool) {
    let steps = [(0x80, number("rule") as u16)];
    let (mut w, n, bytes) = kept(real, "unk", 1, &steps);
    try_settled(&mut w, "the open");
    show("the goal with an unknown", &w.list.run.frame());
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    use_hyp(&mut w, 0, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    same_log(&mut w, n, "after Use");
    assert_eq!(undo_settled(&mut w, "Undo by restore"), 1);
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    same_log(&mut w, n, "after Undo");
    assert!(w.key(CLEAR, Key::Clear));
    let (_, kept) = appvar(&mut w, &log_name(n)).expect("the log stays");
    assert_eq!(kept, bytes, "leaving keeps the saved proof");
    assert_eq!(Some(kept), model_bytes(&w));
}

#[test]
fn unknown_goal_stub() {
    a_goal_that_holds_an_unknown_takes_use_undo_and_leaving(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn unknown_goal_real() {
    a_goal_that_holds_an_unknown_takes_use_undo_and_leaving(true);
}
