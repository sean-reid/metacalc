//! The proof screen's pending frame on the stub OS: a key that starts an open leaves the old picture up, and the
//! idle routine draws the pending frame once, before the first call whose estimate carries the account past the
//! slow line, and the mark after it past the busy line. The account's value is asserted before each frame.

use crate::proof_busy::{call, cost, equate, flags, sent, set_cost};
use crate::proof_depth::held;
use crate::proof_refusals::fan31;
use crate::proof_rig::*;
use crate::proof_states::with_subgoals;
use crate::shellrig::*;
use crate::theorem_rig::KIND_THEOREM;
use crate::ui_support::same_frame;
use mcui::Key;

/// A goal over 31 subgoals after Why: pending, quiet, no idle call made, the account left to the idle routine.
fn quiet() -> Prover {
    let (built, n) = fan31();
    let mut p = held(built, n);
    p.gate_loud();
    p
}

fn rested(p: &mut Prover) -> u16 {
    p.w.list.run.shell.finish_frame();
    p.w.list.run.run(200_000);
    p.w.list.run.blits()
}

fn phase(p: &mut Prover) -> u8 {
    p.w.list.run.byte("PVW_PHASE")
}

/// A theorem with a few subgoals after Why, pending and quiet, the account left to the idle routine: its whole open
/// adds up to well under the slow line.
fn small() -> Prover {
    let (built, n) = with_subgoals();
    let mut p = held(built, n);
    p.gate_loud();
    p
}

/// The account a whole open of the small theorem adds up to from 0, which is under the slow line.
fn whole_open() -> u16 {
    let mut p = small();
    p.settle();
    assert_eq!(
        flags(&mut p) & 6,
        0,
        "the fan's open ends under the slow line"
    );
    let account = cost(&mut p);
    assert!(account > 100, "{account}");
    account
}

#[test]
fn an_open_that_ends_on_the_slow_line_draws_no_pending_frame_and_one_over_it_draws_it_once_before_the_last_call()
 {
    let whole = whole_open();
    for over in [false, true] {
        let mut p = small();
        let (line, start) = (equate(&p, "PVW_SLOW_LINE"), equate(&p, "PVW_START"));
        assert_eq!((cost(&mut p), flags(&mut p) & 4), (0, 0), "a quiet start");
        let blits = rested(&mut p);
        assert_eq!(sent(&mut p), 0, "Why sent no row");
        let old = p.w.list.shown();
        let pending = p.pending_frame();
        assert_ne!(
            pending, old,
            "the pending frame differs from the old picture"
        );
        set_cost(&mut p, line - whole + u16::from(over));
        if !over {
            assert!(p.settle(), "the settled frame");
            assert_eq!(cost(&mut p), line, "the account ends on the line");
            assert_eq!(flags(&mut p) & 4, 0, "no pending frame");
            assert_eq!(p.w.list.run.blits(), blits + 1, "one frame in all");
            assert_eq!(sent(&mut p), 0xFF, "whole");
            continue;
        }
        crate::proof_busy::at_phase(&mut p, 9);
        let fit = crate::proof_busy::estimate(&mut p, 9);
        assert_eq!(cost(&mut p), line + 1 - fit, "the account before the fit");
        assert_eq!(flags(&mut p) & 4, 0, "no pending frame yet");
        assert_eq!(p.w.list.run.blits(), blits, "no frame yet");
        same_frame("the old picture", &p.w.list.run.frame(), &old);
        call(&mut p);
        assert_eq!(cost(&mut p), line + 1 - fit + start, "the account");
        assert_eq!(flags(&mut p) & 6, 4, "the pending frame, no mark");
        assert_eq!(phase(&mut p), 9, "the frame came before the fit");
        assert_eq!(p.w.list.run.blits(), blits + 1, "one frame");
        assert_eq!(sent(&mut p), 0xFF, "the pending frame is whole");
        same_frame("the pending frame", &p.w.list.run.frame(), &pending);
        call(&mut p);
        assert_eq!(cost(&mut p), line + 1 + start, "the fit is added");
        assert_eq!(phase(&mut p), 0, "the fit ran");
        assert_eq!(p.w.list.run.blits(), blits + 2, "pending, then settled");
        assert_eq!(sent(&mut p), 0xFF);
    }
}

#[test]
fn an_account_over_both_lines_draws_the_pending_frame_then_the_mark_then_the_settled_frame() {
    let mut p = quiet();
    let (slow, busy, fm, start) = (
        equate(&p, "PVW_SLOW_LINE"),
        equate(&p, "PVW_BUSY_LINE"),
        equate(&p, "PVW_C_FM"),
        equate(&p, "PVW_START"),
    );
    assert!(busy > slow);
    let blits = rested(&mut p);
    let pending = p.pending_frame();
    set_cost(&mut p, busy - fm + 1);
    call(&mut p);
    assert_eq!(cost(&mut p), busy - fm + 1 + start, "the account");
    assert_eq!(
        flags(&mut p) & 6,
        4,
        "the pending frame first, not the mark"
    );
    assert_eq!(p.w.list.run.blits(), blits + 1);
    same_frame("pending", &p.w.list.run.frame(), &pending);
    call(&mut p);
    assert_eq!(cost(&mut p), busy + 1 + start, "the account with the call");
    assert_eq!(flags(&mut p) & 6, 6, "then the mark");
    assert_eq!(phase(&mut p), 1, "the call has not run");
    assert_eq!(p.w.list.run.blits(), blits + 2);
    assert_eq!(sent(&mut p), 0x01, "the title row alone");
    let list = &mut p.w.list;
    list.ui.set_slow(true);
    list.ui.set_busy(true);
    let want = list.shown();
    list.ui.set_busy(false);
    same_frame("busy", &list.run.frame(), &want);
    call(&mut p);
    assert_ne!(phase(&mut p), 1, "the call ran");
    assert_eq!(p.w.list.run.blits(), blits + 2, "each frame once");
    assert!(p.settle());
    assert_eq!(p.w.list.run.blits(), blits + 3, "pending, mark, settled");
    assert_eq!(sent(&mut p), 0xFF);
    assert_eq!(flags(&mut p) & 6, 4, "the mark goes with the open");
}

#[test]
fn why_leaves_the_theorem_screen_up_with_the_account_at_0() {
    let mut p = quiet();
    rested(&mut p);
    assert_eq!(
        (cost(&mut p), flags(&mut p) & 4, phase(&mut p)),
        (0, 0, 1),
        "an open under way, quiet"
    );
    assert_eq!(sent(&mut p), 0, "the blit after the push sent no row");
    let list = &mut p.w.list;
    assert_eq!(list.run.top_kind(), KIND_PROOF);
    same_frame("the theorem screen", &list.run.frame(), &list.shown());
}

#[test]
fn enter_right_left_and_f2_start_an_open_with_the_account_at_0_and_draw_nothing() {
    type Start = (&'static [(u8, Key)], u8, Key);
    let starts: [Start; 4] = [
        (&[], ENTER, Key::Enter),
        (&[], RIGHT, Key::Right),
        (&[(ENTER, Key::Enter)], LEFT, Key::Left),
        (&[(ENTER, Key::Enter)], F2, Key::F2),
    ];
    for (setup, scan, key) in starts {
        let (built, n) = fan31();
        let mut p = Prover::at(built, n);
        for &(s, k) in setup {
            p.press(s, k);
        }
        p.gate_loud();
        let blits = rested(&mut p);
        let before = p.quiet_starts;
        p.press_pending(scan, key);
        assert_eq!(p.quiet_starts, before + 1, "{key:?} started a quiet open");
        assert_eq!(
            (cost(&mut p), flags(&mut p) & 6, phase(&mut p)),
            (0, 0, 1),
            "{key:?}: the account"
        );
        assert_eq!(p.w.list.run.blits(), blits, "{key:?}: no frame");
    }
}

#[test]
fn f1_never_shows_a_pending_frame() {
    let (built, n) = fan31();
    let mut p = Prover::at(built, n);
    p.gate_loud();
    let blits = rested(&mut p);
    p.w.list.run.shell.app.poke(GATE_COUNT, &[0]);
    assert_eq!(p.tap_key(F1), 0);
    p.w.list.run.run(200_000);
    assert_eq!(
        (cost(&mut p), flags(&mut p) & 6, phase(&mut p)),
        (0, 4, 9),
        "the refit, with no pending frame to draw"
    );
    let slow = equate(&p, "PVW_SLOW_LINE");
    set_cost(&mut p, slow + 100);
    assert_eq!(flags(&mut p) & 4, 4);
    call(&mut p);
    assert_eq!(phase(&mut p), 0, "the refit ran");
    assert_eq!(p.w.list.run.blits(), blits + 1, "the settled frame alone");
    assert_eq!(sent(&mut p), 0xFF);
}

#[test]
fn clear_in_a_quiet_open_pops_and_the_theorem_screen_draws_everything() {
    let mut p = quiet();
    assert_eq!(flags(&mut p) & 6, 0);
    p.press(CLEAR, Key::Clear);
    assert_eq!(p.w.list.run.top_kind(), KIND_THEOREM);
    p.w.list.run.run(200_000);
    assert_eq!(sent(&mut p), 0xFF, "every row");
    let (built, n) = fan31();
    let mut p = Prover::at(built, n);
    p.press_pending(ENTER, Key::Enter);
    assert_eq!(flags(&mut p) & 6, 0, "a quiet open under a proof screen");
    p.press(CLEAR, Key::Clear);
    assert_eq!(p.w.list.run.top_kind(), KIND_THEOREM);
    p.w.list.run.run(200_000);
    assert_eq!(sent(&mut p), 0xFF, "every row");
}
