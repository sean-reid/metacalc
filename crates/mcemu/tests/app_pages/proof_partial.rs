//! The proof screen's partial draws on the stub OS: the mask each move sends with its precondition built from the
//! model's position, and what the draw leaves behind after the other ways onto the screen. Every frame goes
//! through the rig's checks (frame_rig.rs): the model's frame, the LCD's memory, the mask the rule gives, every row
//! the model changed, and a forced full draw.

use crate::app::UI_FRAME;
use crate::frame_counts::{mask_counts_of, reset_mask_counts};
use crate::proof_refusals::fan31;
use crate::proof_rig::*;
use crate::shellrig::*;
use mcui::Key;
use std::collections::BTreeMap;

/// A goal of one row over 31 subgoals: the first six rows hold the goal, the by row and subgoals 0 to 3.
fn fan() -> Prover {
    let (built, n) = fan31();
    Prover::at(built, n)
}

fn now(p: &Prover) -> Where {
    p.at_model().unwrap()
}

/// The keys, each with where the model must be after it: selected subgoal, on the goal, scroll.
fn keys(p: &mut Prover, steps: &[(u8, Key, usize, bool, usize)]) {
    for &(scan, key, selected, on_goal, scroll) in steps {
        p.press(scan, key);
        let at = now(p);
        assert_eq!(
            (at.selected, at.on_goal, at.scroll),
            (selected, on_goal, scroll),
            "after {key:?}"
        );
    }
}

#[test]
fn every_case_of_a_move_sends_the_rows_the_rule_gives_at_each_boundary_of_the_rule() {
    reset_mask_counts();
    let mut p = fan();
    let at = now(&p);
    assert_eq!(
        (at.selected, at.on_goal, at.scroll),
        (0, false, 0),
        "opened"
    );
    let frames = p.frames;
    keys(
        &mut p,
        &[
            (UP, Key::Up, 0, true, 0),
            (DOWN, Key::Down, 0, false, 0),
            (DOWN, Key::Down, 1, false, 0),
            (DOWN, Key::Down, 2, false, 0),
            (DOWN, Key::Down, 3, false, 0),
            (DOWN, Key::Down, 4, false, 1),
            (UP, Key::Up, 3, false, 1),
            (UP, Key::Up, 2, false, 1),
            (UP, Key::Up, 1, false, 1),
            (UP, Key::Up, 0, false, 1),
            (UP, Key::Up, 0, true, 1),
            (DOWN, Key::Down, 0, false, 1),
            (UP, Key::Up, 0, true, 1),
            (UP, Key::Up, 0, true, 0),
            (DOWN, Key::Down, 0, false, 0),
        ],
    );
    assert_eq!(p.frames - frames, 15, "every key drew");
    for _ in 0..9 {
        p.press(DOWN, Key::Down);
    }
    assert_eq!((now(&p).selected, now(&p).scroll), (9, 6));
    keys(
        &mut p,
        &[
            (UP, Key::Up, 8, false, 6),
            (UP, Key::Up, 7, false, 6),
            (UP, Key::Up, 6, false, 6),
            (UP, Key::Up, 5, false, 6),
            (UP, Key::Up, 4, false, 6),
            (UP, Key::Up, 3, false, 5),
        ],
    );
    println!("cases {:?}, masks {:?}", p.cases, p.masks);
    let masks = mask_counts_of(KIND_PROOF);
    for (mask, n) in &p.masks {
        assert_eq!(
            masks.get(mask),
            Some(n),
            "mask {mask:02X} as the rig counted"
        );
    }
    let want: BTreeMap<String, usize> = [
        ("goal>goal scroll -1", 1),
        ("goal>sub, marker cleared", 2),
        ("goal>sub, no marker", 1),
        ("sub>goal, marker set", 1),
        ("sub>goal, no marker", 2),
        ("sub>sub", 15),
        ("sub>sub scroll +1", 7),
        ("sub>sub scroll -1", 1),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    assert_eq!(p.cases, want, "the frames of each case");
}

/// The byte of the frame, and of the LCD's row, a stray write is aimed at: in text row 7, the soft keys, which no
/// move redraws or sends.
const STRAY_ROW: usize = 60;
const STRAY_COLUMN: usize = 5;

/// One move in view after a write to the frame, the LCD's memory or both, and what its checks said.
fn move_after(poke_frame: bool, poke_lcd: bool) -> Option<String> {
    let mut p = fan();
    p.w.list.run.shell.finish_frame();
    let app = &mut p.w.list.run.shell.app;
    let at = UI_FRAME + (STRAY_ROW * 12 + STRAY_COLUMN) as u16;
    let was = app.peek(at, 1)[0];
    if poke_frame {
        app.poke(at, &[!was]);
    }
    if poke_lcd {
        let m = &mut app.m;
        let lit = |m: &mut mcemu::Machine| {
            let lcd = m.lcd_ram();
            (0..8).fold(0u8, |b, i| {
                (b << 1) | u8::from(lcd.pixel(STRAY_COLUMN * 8 + i, STRAY_ROW))
            })
        };
        let before = lit(m);
        for (port, value) in [
            (0x10, 0x20 | STRAY_COLUMN as u8),
            (0x10, 0x80 | STRAY_ROW as u8),
            (0x11, !before),
        ] {
            m.out_port(port, value);
            m.run_app(200);
        }
        assert_eq!(lit(m), !before, "the write reached the controller's memory");
    }
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        p.press(DOWN, Key::Down);
    }));
    caught
        .err()
        .map(|why| why.downcast_ref::<String>().cloned().unwrap_or_default())
}

#[test]
fn a_stray_byte_in_a_row_the_move_does_not_redraw_fails_the_forced_draw_check_and_names_the_row() {
    assert_eq!(move_after(false, false), None, "no stray write, no failure");
    for lcd in [false, true] {
        let said = move_after(true, lcd).expect("a stray byte in the frame is found");
        assert!(
            said.contains("forced full draw") && said.contains("text row 7"),
            "{said}"
        );
    }
}

#[test]
fn a_stray_byte_in_the_lcds_memory_fails_the_lcd_check_and_names_the_row() {
    let said = move_after(false, true).expect("a stray byte in the LCD is found");
    assert!(
        said.contains("LCD's memory differs") && said.contains("text row 7"),
        "{said}"
    );
}

#[test]
fn the_first_move_after_a_left_is_partial_with_the_rows_the_rule_gives() {
    reset_mask_counts();
    let mut p = fan();
    keys(&mut p, &[(DOWN, Key::Down, 1, false, 0)]);
    p.press(ENTER, Key::Enter);
    p.settle();
    let child = now(&p);
    assert_eq!(child.path.len(), 1, "the subgoal's own view is open");
    p.press(LEFT, Key::Left);
    assert_eq!(now(&p).selected, 1, "Left selects the subgoal it came from");
    let before = p.cases.values().sum::<usize>();
    p.press(DOWN, Key::Down);
    assert_eq!(
        p.cases.values().sum::<usize>(),
        before + 1,
        "the first move after Left is a partial frame"
    );
}
