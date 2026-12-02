//! The Hyps view's moves through the shell: after every key the frame is the model's, a forced full draw makes the
//! frame the app has, and the blit sends exactly the rows the partial draw wrote (all three are the rig's checks on
//! every frame, with the mask from try_part.rs), and scr_patch holds the value the header gives the move.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_part::*;
use crate::try_screen::*;
use crate::try_views::{in_hyps, notice_and_back, same_cursor, screens, views_built};
use mcui::Key;
use std::collections::BTreeMap;

const ARROWS: [(u8, Key); 4] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
];

/// Presses `key` and checks what scr_patch holds after it, counting the move by kind and goal rows.
fn step(w: &mut Walker, scan: u8, key: Key, tally: &mut BTreeMap<(usize, Move), usize>) -> bool {
    let before = place(&mut w.list).expect("the settled Hyps view");
    let drew = w.key(scan, key);
    let patch = w.var("scr_patch");
    if drew {
        let after = place(&mut w.list).expect("still the Hyps view");
        assert_eq!(
            after.top,
            before.top_for(after.at),
            "the model's first shown"
        );
        assert_eq!(
            patch,
            super::try_part::patch(&before, after.at),
            "{before:?} to {after:?}"
        );
        *tally
            .entry((before.rows, kind(&before, after.at)))
            .or_default() += 1;
    } else {
        assert_eq!(patch, 0, "a key that moves nothing stores no patch");
    }
    drew
}

/// Every arrow from every place of each theorem of two or more hypotheses, and each end.
fn every_move(real: bool) -> BTreeMap<(usize, Move), usize> {
    let built = views_built();
    let mut tally = BTreeMap::new();
    let cases: Vec<_> = screens(built).into_iter().filter(|c| c.hyps > 1).collect();
    assert!(
        cases.len() >= 2,
        "the library has theorems of both goal heights"
    );
    for case in &cases {
        for (scan, key) in ARROWS {
            for start in 0..case.hyps {
                let mut w = in_hyps(built, real, case.n);
                for _ in 0..start {
                    assert!(w.key(DOWN, Key::Down));
                }
                step(&mut w, scan, key, &mut tally);
            }
        }
        let mut w = in_hyps(built, real, case.n);
        for _ in 0..case.hyps {
            step(&mut w, DOWN, Key::Down, &mut tally);
        }
        for _ in 0..case.hyps {
            step(&mut w, UP, Key::Up, &mut tally);
        }
        for _ in 0..case.hyps {
            step(&mut w, RIGHT, Key::Right, &mut tally);
        }
        for _ in 0..case.hyps {
            step(&mut w, LEFT, Key::Left, &mut tally);
        }
        same_cursor(&mut w, 1, 0, 0);
    }
    tally
}

fn twin(real: bool) {
    let tally = every_move(real);
    println!("moves by goal rows and kind: {tally:?}");
    let up = |rows| Move::Scroll { rows, down: false };
    let down = |rows| Move::Scroll { rows, down: true };
    let want = BTreeMap::from([
        ((1, Move::Inside), 38),
        ((1, up(1)), 24),
        ((1, down(1)), 20),
        ((1, up(2)), 5),
        ((1, up(3)), 2),
        ((1, Move::List), 5),
        ((2, Move::Inside), 28),
        ((2, up(1)), 23),
        ((2, down(1)), 19),
        ((2, up(2)), 5),
        ((2, down(2)), 1),
        ((2, Move::List), 6),
    ]);
    assert_eq!(tally, want, "moves by goal rows and kind");
}

#[test]
fn every_move_stub() {
    twin(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn every_move_real() {
    twin(true);
}

/// After anything that clears scr_patch the next move is drawn as the contract says: the frame of the event is a
/// full one and the move after a notice or a view switch is partial again, but the move after a power down's
/// refresh is a full draw with scr_patch 0.
fn after_events(real: bool) {
    let built = views_built();
    let case = crate::try_views::walked(built)[2];
    let mut tally = BTreeMap::new();
    let mut w = in_hyps(built, real, case.n);
    assert!(step(&mut w, DOWN, Key::Down, &mut tally));
    notice_and_back(&mut w, F3, Key::F3, "Auto");
    assert!(step(&mut w, DOWN, Key::Down, &mut tally));
    assert!(w.var("scr_patch") != 0, "a move after a notice is partial");
    assert!(w.key(F2, Key::F2));
    assert!(w.key(F2, Key::F2));
    assert_eq!(
        w.var("scr_patch"),
        0,
        "the view switch's frame is a full one"
    );
    assert!(step(&mut w, DOWN, Key::Down, &mut tally));
    assert!(
        w.var("scr_patch") != 0,
        "a move after a view switch is partial"
    );
    w.list.run.run(600_000);
    w.list.run.shell.power_down();
    assert!(w.key(DOWN, Key::Down));
    assert_eq!(
        w.var("scr_patch"),
        0,
        "the move after a power down is a full draw"
    );
    assert!(step(&mut w, DOWN, Key::Down, &mut tally));
    assert!(w.var("scr_patch") != 0, "and the next one partial again");
    assert_eq!(tally.values().sum::<usize>(), 4);
}

#[test]
fn events_stub() {
    after_events(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn events_real() {
    after_events(true);
}
