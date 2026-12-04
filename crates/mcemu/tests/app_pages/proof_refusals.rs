//! Libraries built for one refusal each: Why on a theorem whose proof the calculator cannot show draws the
//! model's notice, and CLEAR goes back to the theorem screen, whose frame is the model's.

use crate::built::{Built, staged};
use crate::proof_rig::*;
use crate::proofs::{BASE, Token::*, number_of, packed, theorem};
use crate::shellrig::*;
use crate::theorem_rig::{KIND_THEOREM, lib_of};
use mcui::Key;
use std::sync::OnceLock;

/// The library of `src` as one stage, and the assertion `label`.
pub fn library(name: &str, src: &str, label: &str) -> (&'static Built, usize) {
    let bytes = packed(src);
    let n = usize::from(number_of(&bytes, label));
    let count = crate::table::header_of(&bytes).1 as usize;
    (staged(name, &bytes, &[count]), n)
}

/// The library of a goal over 31 subgoals, built once for every test that uses it.
pub fn fan31() -> (&'static Built, usize) {
    static FAN: OnceLock<(&'static Built, usize)> = OnceLock::new();
    *FAN.get_or_init(|| library("proof-31", &fanout_source(31), "tgt"))
}

/// A theorem whose goal has `k` subgoals, a chain over one saved goal as tests/pw/caps.rs builds it.
pub fn fanout_source(k: usize) -> String {
    let mut src = String::from(BASE);
    src += "${\n";
    for i in 0..k {
        src += &format!("  e{k}x{i} $e |- p $.\n");
    }
    src += &format!("  ax{k} $a |- p $.\n$}}\n");
    let mut proof = vec![Num(0), Num(1), Save];
    proof.extend(vec![Num(3); k - 1]);
    proof.push(Num(2));
    src += &theorem(
        "tgt",
        &[("h", "|- p")],
        "|- p",
        &[&format!("ax{k}")],
        &proof,
    );
    src
}

pub fn notice_of(built: &'static Built, n: usize, text: &str) -> Vec<u8> {
    let lib = lib_of(built);
    let err = format!("{:?}", lib.goals(n).err());
    assert!(err.contains(text), "the model refuses with {text}: {err}");
    let mut p = Prover::theorem(built, n);
    p.why();
    let depth = p.w.list.run.depth();
    assert!(p.settle(), "the notice is drawn");
    assert_eq!(p.w.list.run.top_kind(), KIND_NOTICE);
    assert_eq!(
        p.w.list.run.depth(),
        depth,
        "the notice replaces the proof screen"
    );
    let frame = p.w.list.run.frames().last().unwrap().clone();
    p.press(CLEAR, Key::Clear);
    assert_eq!(
        p.w.list.run.top_kind(),
        KIND_THEOREM,
        "CLEAR goes back to the theorem"
    );
    frame
}

#[test]
fn a_theorem_that_proves_a_syntax_statement_gets_the_syntax_notice() {
    let (built, n) = library("proof-syntax", &crate::proofs::fixture_source(), "wtest");
    let frame = notice_of(built, n, "syntax");
    assert_eq!(frame[..3], [KIND_NOTICE, 6, 0]);
}

#[test]
fn a_proof_with_too_many_subgoals_gets_the_too_large_notice() {
    let src = fanout_source(32);
    let (built, n) = library("proof-large", &src, "tgt");
    let frame = notice_of(built, n, "too large");
    assert_eq!(frame[..3], [KIND_NOTICE, 7, 0]);
}

#[test]
fn a_goal_with_31_subgoals_is_shown_and_scrolled_to_both_ends_as_the_model_does() {
    let (built, n) = fan31();
    assert!(
        lib_of(built).goals(n).is_ok(),
        "the model shows 31 subgoals"
    );
    let mut p = Prover::at(built, n);
    let before = p.frames;
    for _ in 0..34 {
        p.press(DOWN, Key::Down);
    }
    let at = p.at_model().unwrap();
    assert_eq!((at.selected, at.on_goal), (30, false), "the last subgoal");
    assert!(at.scroll > 0, "the view scrolled");
    for _ in 0..34 {
        p.press(UP, Key::Up);
    }
    let at = p.at_model().unwrap();
    assert_eq!((at.on_goal, at.scroll), (true, 0), "back on the goal");
    assert_eq!(
        p.frames - before,
        63,
        "the keys that change the model's place draw one frame each"
    );
}
