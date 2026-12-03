//! The proof screen draws its title alone until idle builds the view, and a refusal arrives at
//! idle.

mod support;

use mcglyph::Bitmap;
use mcui::Key::{self, *};
use mcui::{State, Ui};
use support::{check_frame, open, press, ui, ui_with};

fn raw(ui: &mut Ui, keys: &[Key]) {
    keys.iter().for_each(|&k| ui.press(k));
}

fn proof(ui: &Ui) -> (Vec<usize>, u64, usize, bool, bool, usize) {
    match ui.state() {
        State::Proof {
            path,
            place,
            selected,
            on_goal,
            scroll,
            pending,
            ..
        } => (path, place, selected, on_goal, pending, scroll),
        other => panic!("not a proof: {other:?}"),
    }
}

fn pending(ui: &Ui) -> bool {
    proof(ui).4
}

fn rows_equal(a: &Bitmap, b: &Bitmap, rows: std::ops::Range<usize>) -> bool {
    rows.into_iter()
        .all(|y| (0..96).all(|x| a.get(x, y) == b.get(x, y)))
}

/// A proof screen on `syl` that no idle has settled.
fn fresh() -> Ui {
    let mut ui = ui();
    open(&mut ui, "syl");
    ui.press(F3);
    ui
}

#[test]
fn why_shows_the_title_alone_until_idle_builds_the_view() {
    let mut ui = fresh();
    assert_eq!(proof(&ui), (vec![], 1, 0, false, true, 0));
    assert_eq!(ui.depth(), 4);
    ui.set_slow(true);
    check_frame(&ui.frame(), "proof-pending");
    assert!(ui.idle());
    assert!(!pending(&ui));
    let settled = ui.frame();
    assert!(!rows_equal(&settled, &fresh().frame(), 8..56));
    let mut other = ui_settled_syl();
    assert_eq!(other.frame(), settled);
    assert!(!other.idle(), "nothing is left to do");
}

fn ui_settled_syl() -> Ui {
    let mut ui = ui();
    open(&mut ui, "syl");
    ui.press_settled(F3);
    ui
}

#[test]
fn every_key_but_clear_left_and_f2_does_nothing_while_the_view_is_pending() {
    for key in [Up, Down, Right, Enter, F1, F3, F4, F5, On, Letter('x')] {
        let mut ui = fresh();
        let (state, frame, depth) = (ui.state(), ui.frame(), ui.depth());
        ui.press(key);
        assert_eq!(ui.state(), state, "{key:?}");
        assert_eq!(ui.frame(), frame, "{key:?}");
        assert_eq!(ui.depth(), depth, "{key:?}");
    }
    let mut ui = fresh();
    ui.press(Clear);
    assert!(matches!(ui.state(), State::Theorem { .. }));
    assert_eq!(ui.depth(), 3);
    for key in [Left, F2] {
        let mut ui = fresh();
        ui.press(key);
        assert_eq!(proof(&ui).0, Vec::<usize>::new(), "the root has no parent");
        assert!(pending(&ui));
    }
}

#[test]
fn enter_chooses_the_child_and_draws_the_title_alone_until_idle() {
    let mut ui = ui_settled_syl();
    press(&mut ui, &[Down]);
    raw(&mut ui, &[Enter]);
    let (path, place, selected, _, pend, _) = proof(&ui);
    assert_eq!((path.len(), pend, selected), (1, true, 0));
    assert!(place > 1);
    ui.set_slow(true);
    let pending_frame = ui.frame();
    assert!(
        (8..56).all(|y| (0..96).all(|x| !pending_frame.get(x, y))),
        "an empty body"
    );
    ui.idle();
    let (path, settled_place, ..) = proof(&ui);
    assert_eq!(path.len(), 1);
    assert_eq!(settled_place, place);
    assert!(!pending(&ui));
}

#[test]
fn left_pressed_while_pending_acts_as_it_does_on_the_settled_screen() {
    for keys in [
        vec![Down, Enter, Left],
        vec![Down, Enter, Left, Left],
        vec![Down, Enter, Enter, Left],
        vec![Down, Enter, Down, Enter, Left, Left],
        vec![Down, Enter, Enter, F2, Left],
    ] {
        let mut settled = ui_settled_syl();
        for &k in &keys {
            settled.press_settled(k);
        }
        let mut quick = ui_settled_syl();
        for (at, &k) in keys.iter().enumerate() {
            let up = matches!(k, Left | F2);
            let before_up = matches!(keys.get(at + 1), Some(Left | F2));
            if up {
                assert!(pending(&quick), "{keys:?}: pending before {k:?} at {at}");
            }
            if (k == Enter && !before_up) || k == Down {
                quick.press_settled(k);
            } else {
                quick.press(k);
            }
        }
        quick.idle();
        assert_eq!(quick.state(), settled.state(), "{keys:?}");
        assert_eq!(quick.frame(), settled.frame(), "{keys:?}");
    }
}

#[test]
fn fold_refits_at_once_and_never_shows_a_pending_frame() {
    let mut ui = ui_settled_syl();
    ui.press(F1);
    assert!(!pending(&ui));
    assert!(!(8..56).all(|y| (0..96).all(|x| !ui.frame().get(x, y))));
    assert!(!ui.idle(), "F1 leaves nothing pending");
}

#[test]
fn a_theorem_with_no_proof_to_show_is_replaced_by_its_notice_at_idle() {
    let mut ui = ui();
    open(&mut ui, "ax-2");
    let depth = ui.depth();
    ui.press(F3);
    assert!(pending(&ui));
    assert_eq!(ui.depth(), depth + 1);
    assert!(ui.idle());
    assert_eq!(
        ui.state(),
        State::Notice {
            title: "Proof".into()
        }
    );
    assert_eq!(ui.depth(), depth + 1);
    assert!(!ui.idle());
    ui.press_settled(Clear);
    assert!(matches!(ui.state(), State::Theorem { .. }));
    assert_eq!(ui.depth(), depth);
}

#[test]
fn busy_puts_the_ellipsis_after_the_mark_in_the_pending_title_only() {
    let mut ui = fresh();
    ui.set_slow(true);
    let quiet = ui.frame();
    ui.set_busy(true);
    let busy = ui.frame();
    check_frame(&busy, "proof-pending-busy");
    assert!(rows_equal(&busy, &quiet, 8..64), "only the title changes");
    assert!(!rows_equal(&busy, &quiet, 0..8));
    ui.set_busy(false);
    assert_eq!(ui.frame(), quiet);
    ui.set_busy(true);
    ui.idle();
    let settled = ui.frame();
    ui.set_busy(false);
    assert_eq!(ui.frame(), settled, "a settled screen ignores it");
}

#[test]
fn the_title_carries_the_theorems_mark_pending_and_settled() {
    let theirs = |failed: &[&str], unchecked: &[&str]| {
        let mut ui = ui_with(unchecked, failed);
        open(&mut ui, "a1i");
        ui.press(F3);
        let pend = ui.frame();
        ui.idle();
        (pend, ui.frame())
    };
    let checked = theirs(&[], &[]);
    let failed = theirs(&["a1i"], &[]);
    let unchecked = theirs(&[], &["a1i"]);
    check_frame(&failed.1, "proof-failed-mark");
    for (a, b) in [
        (&checked, &failed),
        (&checked, &unchecked),
        (&failed, &unchecked),
    ] {
        assert!(!rows_equal(&a.0, &b.0, 0..8), "pending title");
        assert!(!rows_equal(&a.1, &b.1, 0..8), "settled title");
        assert!(rows_equal(&a.0, &b.0, 8..64), "pending body");
        assert!(rows_equal(&a.1, &b.1, 8..64), "settled body");
    }
}

/// The frame of the theorem screen `fresh` pushed the proof screen over.
fn theorem_frame() -> Bitmap {
    let mut ui = ui();
    open(&mut ui, "syl");
    ui.frame()
}

#[test]
fn why_leaves_the_theorem_screen_up_until_the_open_is_slow() {
    let theorem = theorem_frame();
    let mut ui = fresh();
    assert!(pending(&ui));
    assert_eq!(ui.frame(), theorem, "pending and not slow: the old picture");
    check_frame(&ui.frame(), "proof-held-theorem");
    ui.set_busy(true);
    assert_eq!(ui.frame(), theorem, "busy alone shows nothing");
    ui.set_busy(false);
    ui.set_slow(true);
    let slow = ui.frame();
    assert_ne!(slow, theorem);
    check_frame(&slow, "proof-pending");
    ui.set_busy(true);
    let busy = ui.frame();
    assert_ne!(busy, slow);
    check_frame(&busy, "proof-pending-busy");
    ui.set_busy(false);
    ui.set_slow(false);
    assert!(ui.idle());
    assert!(!pending(&ui));
    assert_ne!(ui.frame(), theorem, "one idle call settles it");
    ui.set_slow(true);
    assert_eq!(
        ui.frame(),
        ui_settled_syl().frame(),
        "a settled screen ignores it"
    );
}

#[test]
fn every_key_that_starts_an_open_on_a_proof_screen_leaves_its_picture_up() {
    let starts: [(&[Key], Key); 4] = [
        (&[Down], Enter),
        (&[Down], Right),
        (&[Down, Enter], Left),
        (&[Down, Enter], F2),
    ];
    for (setup, key) in starts {
        let mut ui = ui_settled_syl();
        press(&mut ui, setup);
        let old = ui.frame();
        ui.press(key);
        assert!(pending(&ui), "{key:?} starts an open");
        assert_eq!(ui.frame(), old, "{key:?}: the old view stays");
        ui.set_slow(true);
        let slow = ui.frame();
        assert_ne!(slow, old, "{key:?}: the pending frame");
        assert!(
            (8..56).all(|y| (0..96).all(|x| !slow.get(x, y))),
            "an empty body"
        );
        ui.set_slow(false);
        assert!(ui.idle());
        assert_ne!(ui.frame(), old);
    }
    let mut ui = ui_settled_syl();
    press(&mut ui, &[Down]);
    check_frame(&ui.frame(), "proof-held-proof");
    ui.press(Enter);
    check_frame(&ui.frame(), "proof-held-proof");
}

#[test]
fn left_asked_again_while_the_open_is_quiet_keeps_the_old_picture() {
    let mut ui = ui_settled_syl();
    press(&mut ui, &[Down, Enter]);
    let old = ui.frame();
    ui.press(Enter);
    ui.press(Left);
    ui.press(Left);
    assert!(pending(&ui));
    assert_eq!(ui.frame(), old);
}

#[test]
fn keys_that_start_nothing_and_fold_never_hold_a_frame() {
    let mut ui = ui_settled_syl();
    ui.press(F1);
    assert!(!pending(&ui));
    let folded = ui.frame();
    ui.set_slow(true);
    assert_eq!(ui.frame(), folded);
    ui.press(Left);
    assert_eq!(ui.frame(), folded, "Left at the root starts nothing");
}
