//! Every key the Dist screen takes, from every first row, on assertions with more rows than the window and
//! with exactly five, six and seven. A move by one from the screen's own frame sends 7Eh, every other frame
//! sends FFh, a key that stays draws nothing and leaves ui_sent as the last frame left it. Every frame goes
//! through the rig's checks (frame_rig.rs), and the walks' frames are counted by kind.

use crate::app::Built;
use crate::dist_lib::{self, ALL, SCROLL, SEVEN, SIX};
use crate::dist_more::*;
use crate::dist_rig::*;
use crate::dist_screens::{IGNORED, ignores};
use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_rig::*;
use mcui::Key;

/// What a fixture's walk counted: the frames of 7Eh and the frames of FFh.
pub struct Walked {
    pub partial: usize,
    pub full: usize,
}

/// Walks `label` down and up with every ignored key tried at every first row and DOWN and UP at each,
/// then presses CLEAR from every first row, each on a screen of its own.
pub fn every_key(built: &'static Built, label: &str, rows: usize) -> Walked {
    let lib = lib_of(built);
    assert_eq!(
        rows_of(&lib, index_of(&lib, label)).len(),
        rows,
        "{label}: rows"
    );
    let last = last_of(rows);
    let mut walker = dist_of(built, label);
    assert_eq!(app_rows(&mut walker), rows);
    let mut walked = Walked {
        partial: 0,
        full: 1,
    };
    for top in 0..=last {
        assert_eq!(model_top(&walker), top);
        assert_eq!(ignores(&mut walker), IGNORED.len());
        if top < last {
            assert!(
                press(&mut walker, DOWN, Key::Down),
                "{label}: Down from {top}"
            );
            walked.partial += 1;
        } else {
            assert!(
                !press(&mut walker, DOWN, Key::Down),
                "{label}: Down stays at the end"
            );
        }
    }
    for top in (0..=last).rev() {
        assert_eq!(model_top(&walker), top);
        assert_eq!(ignores(&mut walker), IGNORED.len());
        if top > 0 {
            assert!(press(&mut walker, UP, Key::Up), "{label}: Up from {top}");
            walked.partial += 1;
        } else {
            assert!(
                !press(&mut walker, UP, Key::Up),
                "{label}: Up stays at the start"
            );
        }
    }
    leave(&mut walker);
    for top in 0..=last {
        let mut walker = scrolled_to(built, label, top);
        assert!(
            !press(&mut walker, F1, Key::F1),
            "{label}: a key that stays at {top}"
        );
        leave(&mut walker);
        walker
            .list
            .run
            .shell
            .check_frame("the theorem after CLEAR", None, Mask::Full);
        walked.partial += top;
        walked.full += 1;
    }
    walked
}

#[test]
fn every_key_from_every_first_row_of_assertions_with_more_rows_than_the_window() {
    crate::frame_rig::reset_mask_counts();
    let built = dist_lib::built();
    let mut total = Walked {
        partial: 0,
        full: 0,
    };
    for (label, rows) in [(SCROLL, 16), (ALL, 47)] {
        let walked = every_key(built, label, rows);
        let last = last_of(rows);
        assert!(walked.partial >= 2 * last, "{label}: both ways");
        println!("{label}: {} moves", walked.partial);
        total.partial += walked.partial;
        total.full += walked.full;
    }
    assert_walk("more rows than the window", total.partial, total.full);
}

#[test]
fn every_key_on_exactly_five_six_and_seven_rows() {
    crate::frame_rig::reset_mask_counts();
    let dist = dist_lib::built();
    let more = built();
    let (mut partial, mut full) = (0, 0);
    let mut moves = Vec::new();
    for (built, label, rows) in [(more, FIVE, 5), (dist, SIX, 6), (dist, SEVEN, 7)] {
        let walked = every_key(built, label, rows);
        moves.push((label, walked.partial));
        partial += walked.partial;
        full += walked.full;
    }
    assert_eq!(
        moves,
        [(FIVE, 0), (SIX, 0), (SEVEN, 2 + 1)],
        "five and six rows never scroll, seven scrolls down once, up once and CLEAR from the second row costs one"
    );
    assert_walk("five, six and seven rows", partial, full);
}
