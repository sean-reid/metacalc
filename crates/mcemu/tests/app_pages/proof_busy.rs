//! The proof screen's busy mark on the stub OS: the account the idle routine keeps in PVW_COST decides, before each
//! call, whether the title gets the mark. The account is built by hand at each side of the line, the frame the mark
//! draws is the model's busy frame, and the frames after it are whole.

use crate::frame_counts::rows_differing;
use crate::proof_depth::{close_fm, held};
use crate::proof_refusals::fan31;
use crate::proof_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::KIND_THEOREM;
use crate::ui_support::same_frame;
use mcui::Key;

pub fn var(p: &mut Prover, name: &str) -> u16 {
    let at = p.w.list.run.shell.app.label(name);
    p.w.list
        .run
        .peek(at, 2)
        .iter()
        .rev()
        .fold(0u16, |v, &b| v << 8 | u16::from(b))
}

pub fn equate(p: &Prover, name: &str) -> u16 {
    p.w.list.run.shell.app.label(name)
}

pub fn cost(p: &mut Prover) -> u16 {
    var(p, "PVW_COST")
}

pub fn set_cost(p: &mut Prover, to: u16) {
    let at = equate(p, "PVW_COST");
    p.w.list.run.shell.app.poke(at, &to.to_le_bytes());
}

pub fn flags(p: &mut Prover) -> u8 {
    p.w.list.run.byte("PVW_FLAGS")
}

pub fn sent(p: &mut Prover) -> u8 {
    p.w.list.run.shell.finish_frame();
    let at = equate(p, "ui_sent");
    p.w.list.run.peek(at, 1)[0]
}

/// A goal over 31 subgoals, pending with the pending frame shown and no phase run: the account is the slow
/// line less one call's estimate and one, and the idle call that carried it over drew the frame.
fn pending() -> Prover {
    let (built, n) = fan31();
    let mut p = held(built, n);
    p.gate_loud();
    slow_up(&mut p);
    p
}

/// From a quiet start: the account just over the slow line before the first call, which that call answers by
/// drawing the pending frame, and the model told the frame is up.
pub fn slow_up(p: &mut Prover) {
    let (line, fm) = (equate(p, "PVW_SLOW_LINE"), equate(p, "PVW_C_FM"));
    assert_eq!((cost(p), flags(p) & 4), (0, 0), "a quiet start");
    let phase = p.w.list.run.byte("PVW_PHASE");
    set_cost(p, line - fm + 1);
    call(p);
    assert_eq!(cost(p), line - fm + 1, "the account");
    assert_eq!(flags(p) & 4, 4, "the pending frame is shown");
    assert_eq!(
        p.w.list.run.byte("PVW_PHASE"),
        phase,
        "the call has not run"
    );
    p.w.list.ui.set_slow(true);
}

/// One idle call, run and let finish.
pub fn call(p: &mut Prover) {
    p.allow(1);
    p.w.list.run.shell.finish_frame();
}

#[test]
fn the_slow_line_is_a_hundred_milliseconds_at_6_mhz_and_the_busy_line_twice_it() {
    let p = held(fan31().0, fan31().1);
    let (slow, busy, unit) = (
        u64::from(equate(&p, "PVW_SLOW_LINE")),
        u64::from(equate(&p, "PVW_BUSY_LINE")),
        u64::from(equate(&p, "PVW_UNIT")),
    );
    assert!(
        (600_000..600_000 + unit).contains(&(slow * unit)),
        "{} T-states",
        slow * unit
    );
    assert_eq!(busy + u64::from(equate(&p, "PVW_START")), 2 * slow);
}

#[test]
fn the_line_is_two_hundred_milliseconds_at_6_mhz_in_units_of_256_t_states() {
    let p = pending();
    let (line, unit) = (
        u64::from(equate(&p, "PVW_BUSY_LINE") + equate(&p, "PVW_START")),
        u64::from(equate(&p, "PVW_UNIT")),
    );
    assert_eq!(unit, 256);
    assert!(
        (1_200_000..1_200_000 + unit).contains(&(line * unit)),
        "{} T-states",
        line * unit
    );
}

#[test]
fn an_account_that_ends_on_the_line_shows_no_mark_and_one_over_it_shows_it_once_before_the_call() {
    let line = equate(&pending(), "PVW_BUSY_LINE");
    for over in [false, true] {
        let mut p = pending();
        let fm = equate(&p, "PVW_C_FM");
        p.w.list.run.shell.finish_frame();
        p.w.list.run.run(200_000);
        let blits = p.w.list.run.blits();
        let was = p.w.list.shown();
        set_cost(&mut p, line - fm + u16::from(over));
        let phase = p.w.list.run.byte("PVW_PHASE");
        call(&mut p);
        assert_eq!(cost(&mut p), line + u16::from(over), "the account");
        assert_eq!(flags(&mut p) & 2, 2 * u8::from(over), "the mark is shown");
        if !over {
            assert_eq!(p.w.list.run.blits(), blits, "no frame under the line");
            assert_ne!(p.w.list.run.byte("PVW_PHASE"), phase, "the call ran");
            continue;
        }
        assert_eq!(
            p.w.list.run.byte("PVW_PHASE"),
            phase,
            "the mark came before the call"
        );
        assert_eq!(p.w.list.run.blits(), blits + 1, "one frame");
        assert_eq!(sent(&mut p), 0x01, "the title row alone");
        let list = &mut p.w.list;
        list.ui.set_busy(true);
        let want = list.shown();
        assert_ne!(
            want, was,
            "the model's busy frame differs from its pending one"
        );
        same_frame("busy", &list.run.frame(), &want);
        list.run
            .shell
            .assert_lcd_holds_the_idle_frame("the busy frame");
        list.ui.set_busy(false);
        call(&mut p);
        assert_eq!(p.w.list.run.blits(), blits + 1, "the mark is drawn once");
        assert_eq!(cost(&mut p), line + 1, "the account stays");
        assert!(p.settle(), "the settled frame is drawn");
        assert_eq!(flags(&mut p) & 2, 0, "the mark is gone with the open");
        assert_eq!(sent(&mut p), 0xFF, "the settled frame is whole");
    }
}

#[test]
fn a_cold_fm_open_carries_the_account_over_the_line_before_it_runs_and_ending_on_the_line_it_runs()
{
    for over in [false, true] {
        let mut p = pending();
        close_fm(&mut p);
        let (line, fm, open) = (
            equate(&p, "PVW_BUSY_LINE"),
            equate(&p, "PVW_C_FM"),
            equate(&p, "PVW_C_OPEN"),
        );
        set_cost(&mut p, line - fm - open + u16::from(over));
        call(&mut p);
        assert_eq!(p.w.list.run.byte("PVW_PHASE"), 2, "fm_drop found fm closed");
        assert_eq!(flags(&mut p) & 2, 0, "no mark yet");
        assert_eq!(cost(&mut p), line - open + u16::from(over));
        call(&mut p);
        assert_eq!(
            cost(&mut p),
            line + u16::from(over),
            "the account with the open"
        );
        assert_eq!(flags(&mut p) & 2, 2 * u8::from(over), "the mark");
        if over {
            assert_eq!(p.w.list.run.byte("PVW_PHASE"), 2, "fm_open has not run");
            assert_eq!(sent(&mut p), 0x01);
        } else {
            assert_eq!(p.w.list.run.byte("PVW_PHASE"), 3, "fm_open ran");
        }
    }
}

#[test]
fn clear_after_the_mark_pops_to_the_theorem_screen_whole() {
    let mut p = pending();
    let line = equate(&p, "PVW_BUSY_LINE");
    set_cost(&mut p, line);
    call(&mut p);
    assert_eq!(flags(&mut p) & 2, 2);
    p.w.list.ui.set_busy(true);
    p.press(CLEAR, Key::Clear);
    p.w.list.ui.set_busy(false);
    assert_eq!(p.w.list.run.top_kind(), KIND_THEOREM);
}

/// The model's busy frame of fan31's theorem: its pending open with the pending frame and the mark shown.
fn model_busy_frame(built: &'static crate::built::Built, n: usize) -> Vec<u8> {
    let mut q = Prover::at(built, n);
    let ui = &mut q.w.list.ui;
    ui.press(Key::Enter);
    ui.set_slow(true);
    ui.set_busy(true);
    q.w.list.shown()
}

/// F1 on the settled fan with the account seeded at 1,000 and `tokens` in PVW_TOK when given: the key resets the
/// account, never shows a pending frame, and the frame the mark draws is the model's busy frame over the old rows.
fn f1_with_the_mark(tokens: Option<u16>) {
    let (built, n) = fan31();
    let mut p = Prover::at(built, n);
    p.gate_loud();
    let before = p.w.list.run.frame();
    let busy = model_busy_frame(built, n);
    if let Some(t) = tokens {
        let at = equate(&p, "PVW_TOK");
        p.w.list.run.shell.app.poke(at, &t.to_le_bytes());
    }
    set_cost(&mut p, 1_000);
    p.w.list.run.shell.app.poke(GATE_COUNT, &[0]);
    let seen = p.tap_key(F1);
    assert_eq!(seen, 0, "F1 reached the settled screen");
    p.w.list.run.run(200_000);
    assert_eq!(p.w.list.run.byte("PVW_PHASE"), 9, "F1 started the refit");
    assert_eq!(cost(&mut p), 0, "F1 starts the account over");
    assert_eq!(flags(&mut p) & 6, 4, "F1 never shows a pending frame");
    let line = equate(&p, "PVW_BUSY_LINE");
    match tokens {
        None => set_cost(&mut p, line),
        Some(t) => assert!(24 * t > line, "the refit's own estimate is over the line"),
    }
    let list = &mut p.w.list;
    list.run.shell.at_rest();
    list.run.shell.expect_idle_frame();
    list.run
        .shell
        .expect_mask(crate::frame_rig::Mask::Exact(0x01));
    list.run.shell.app.poke(GATE_COUNT, &[1]);
    let frame = list.run.next_blit();
    assert!(
        frame[..96] == busy[..96],
        "the title row is the model's busy title"
    );
    assert!(frame[96..] == before[96..], "the rows of the old picture");
    assert_eq!(rows_differing(&frame, &before), 0x01, "the title row alone");
    assert_eq!(flags(&mut p) & 2, 2, "the mark is shown");
    assert_eq!(p.w.list.run.byte("PVW_PHASE"), 9, "the refit has not run");
    if let Some(t) = tokens {
        assert_eq!(cost(&mut p), 24 * t, "the account is the refit's estimate");
    }
}

#[test]
fn f1_on_a_view_whose_account_is_set_to_the_line_shows_the_mark_over_the_old_picture() {
    f1_with_the_mark(None);
}

#[test]
fn f1_on_a_view_whose_refit_estimate_alone_is_over_the_line_shows_the_mark_before_the_refit() {
    f1_with_the_mark(Some(200));
}

#[test]
fn the_rig_takes_the_mark_over_the_old_picture_then_the_settled_frame_at_a_marked_f1() {
    let (built, n) = fan31();
    let mut p = Prover::at(built, n);
    p.gate_loud();
    let at = equate(&p, "PVW_TOK");
    p.w.list.run.shell.app.poke(at, &200u16.to_le_bytes());
    let (frames, busy) = (p.frames, p.busy_frames);
    p.press(F1, Key::F1);
    assert_eq!(p.busy_frames, busy + 1, "the refit showed the mark");
    assert_eq!(p.frames, frames + 2, "the mark's frame and the settled one");
    p.same_position("folded");
}

pub fn at_phase(p: &mut Prover, phase: u8) {
    at_phase_with(p, phase, false);
}

fn at_phase_with(p: &mut Prover, phase: u8, zero: bool) {
    for _ in 0..200 {
        if p.w.list.run.byte("PVW_PHASE") == phase {
            return;
        }
        if zero {
            set_cost(p, 0);
        }
        call(p);
    }
    panic!("the open never reached phase {phase}");
}

fn byte(p: &mut Prover, name: &str) -> u8 {
    p.w.list.run.byte(name)
}

/// The estimate of the call phase 8 or 9 is about to make, from the tokens the build counted: 10 units a token
/// of the statement fm_nodes does next, 24 a token of the store for fm_fit_each. The stub libraries hold no goal of
/// hundreds of tokens, so the node case writes the count the estimate reads, PVW_GTOK, and the call it then runs
/// is the real fm_nodes on the small goal.
pub fn estimate(p: &mut Prover, phase: u8) -> u16 {
    if phase == 9 {
        return 24 * var(p, "PVW_TOK");
    }
    let i = usize::from(byte(p, "PVW_I"));
    let instore = usize::from(byte(p, "PVW_INSTORE"));
    let tokens = if i == 0 && instore == 1 {
        byte(p, "PVW_GTOK")
    } else {
        let at = equate(p, "PVW_SUBS") + (i - instore) as u16;
        p.w.list.run.peek(at, 1)[0]
    };
    10 * u16::from(tokens)
}

#[test]
fn the_mark_comes_before_a_whole_call_whose_estimate_carries_the_account_over_the_line() {
    for (phase, name, advance) in [
        (8u8, "fm_nodes", false),
        (8, "fm_nodes of a subgoal", true),
        (9, "fm_fit_each", false),
    ] {
        let line = equate(&pending(), "PVW_BUSY_LINE");
        for over in [false, true] {
            let mut p = pending();
            at_phase_with(&mut p, phase, true);
            if advance {
                set_cost(&mut p, 0);
                call(&mut p);
                assert_eq!(byte(&mut p, "PVW_PHASE"), 8, "the next statement's nodes");
            }
            if phase == 8 {
                let want = u8::from(advance);
                assert_eq!(
                    (byte(&mut p, "PVW_I"), byte(&mut p, "PVW_INSTORE")),
                    (want, 1)
                );
                let at = if advance {
                    equate(&p, "PVW_SUBS")
                } else {
                    equate(&p, "PVW_GTOK")
                };
                p.w.list.run.shell.app.poke(at, &[250]);
            }
            let est = estimate(&mut p, phase);
            if phase == 8 {
                assert_eq!(est, 2_500, "{name}: a statement of 250 tokens");
            }
            assert!(est > 100, "{name}: the call is a large one, {est} units");
            if phase == 9 {
                assert_eq!(var(&mut p, "PVW_TOK"), 64, "fan31's tokens");
            }
            let i = byte(&mut p, "PVW_I");
            p.w.list.run.shell.finish_frame();
            p.w.list.run.run(200_000);
            let blits = p.w.list.run.blits();
            set_cost(&mut p, line - est + u16::from(over));
            assert_eq!(flags(&mut p) & 2, 0, "{name}: no mark yet");
            call(&mut p);
            assert_eq!(cost(&mut p), line + u16::from(over), "{name}: the account");
            assert_eq!(flags(&mut p) & 2, 2 * u8::from(over), "{name}: the mark");
            if over {
                assert_eq!(byte(&mut p, "PVW_PHASE"), phase, "{name}: not run yet");
                assert_eq!(byte(&mut p, "PVW_I"), i, "{name}: nothing built");
                assert_eq!(p.w.list.run.blits(), blits + 1, "{name}: the mark's frame");
                assert_eq!(sent(&mut p), 0x01, "{name}: the title row alone");
            } else {
                assert_ne!(
                    (byte(&mut p, "PVW_PHASE"), byte(&mut p, "PVW_I")),
                    (phase, i),
                    "{name}: the call ran"
                );
            }
        }
    }
}
