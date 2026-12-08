//! Del and the question on the My proofs screen, called through the entry page's stubs on the stub OS and, ignored, on the
//! reference OS, every frame against the model's: the question for each state of row, each way of answering No with the machine
//! left as it was, and Yes with exactly the asked variable gone.

use crate::delete_rig::{Item, Pos, assert_deleted};
use crate::list_rig::Plant;
use crate::myp_del_rig::*;
use crate::myp_rig::*;
use crate::screen::{KEY_F5, REDRAW};
use mcui::Key;

pub fn plants() -> Vec<Plant> {
    vec![
        sound(1, 1, false),
        sound(2, 96, true),
        sound(3, 5, false),
        changed(4),
        damaged(5),
        of(number(LONG_LABEL), 7, false),
        of(number(LONGER_LABEL), 3, false),
        sound(6, 2, false).archived(),
        foreign(0x300),
    ]
}

fn questions(real: bool) {
    let all = plants();
    let mut s = open_items(real, &items_of(&all), &all);
    s.same_frame("the list");
    let (mut asked, mut skipped) = (0, 0);
    for row in 0..all.len() {
        if row > 0 {
            down(&mut s, 1);
        }
        let n = number_at(&mut s);
        let plant = all.iter().find(|p| p.number == n).expect("a planted row");
        if plant.archived || plant.bytes.len() < 16 {
            skipped += 1;
            continue;
        }
        for (scan, key) in NO {
            let what = format!("row {row} answered by {scan}");
            s.draw();
            let (before, frame, shown) = (snap(&mut s, &[]), s.bytes(), s.shown());
            ask(&mut s, plant, &what);
            assert_eq!(press(&mut s, scan, key), REDRAW, "{what}: No");
            assert_eq!(s.bytes(), frame, "{what}: the frame as it was");
            s.same_frame(&format!("{what}: the list again"));
            assert_eq!(s.shown(), shown, "{what}: the list drawn as before");
            same_snap(
                &snap(&mut s, &[]),
                &before,
                &format!("{what}: the machine as it was"),
            );
        }
        asked += 1;
    }
    assert_eq!(
        (asked, skipped),
        (7, 2),
        "seven rows ask, an archived and a foreign one do not"
    );
}

#[test]
fn the_question_is_the_models_for_every_state_and_each_no_leaves_everything() {
    questions(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_question_is_the_models_for_every_state_and_each_no_leaves_everything_on_the_reference_os() {
    questions(true);
}

/// The variables around `target` in the order they are made, as delete_rig::population has them but over this library: the
/// proofs of the numbers one below and one above, MCWORK, a program of its name, byte for byte copies of it under two other
/// numbers and an archived proof; the plants are what the model holds.
fn around(pos: Pos, target: &Plant) -> (Vec<Item>, Vec<Plant>) {
    let n = |d: i32| (i32::from(target.number) + d) as u16;
    let copy = |d: i32| Plant::new(n(d), target.bytes.clone());
    let (before, after) = (of(n(-1), 3, false), of(n(1), 1, false));
    let rest = |first: Vec<Plant>| {
        let mut v = first.iter().map(Item::proof).collect::<Vec<_>>();
        v.extend([
            Item::var("MCWORK", 600, 0x70),
            Item::program(&target.name(), 40),
            Item::proof(&copy(2)),
            Item::proof(&copy(-2)),
            Item::proof(&of(n(4), 2, false).archived()),
        ]);
        v
    };
    let me = Item::proof(target);
    let items = match pos {
        Pos::First => {
            let mut v = vec![me];
            v.extend(rest(vec![before, after]));
            v
        }
        Pos::Middle => rest(vec![before, target.clone(), after]),
        Pos::Last => {
            let mut v = rest(vec![before, after]);
            v.push(me);
            v
        }
        Pos::Only => vec![me],
    };
    let plants = items
        .iter()
        .filter(|i| i.ty == crate::vars_rig::APPVAR && i.name != "MCWORK")
        .map(|i| {
            let number = u16::from_str_radix(&i.name[2..], 16).expect("a proof's name");
            let p = Plant::new(number, i.bytes.clone());
            if i.archived { p.archived() } else { p }
        })
        .collect();
    (items, plants)
}

fn yes(real: bool) {
    let mut seen = Vec::new();
    for pos in [Pos::First, Pos::Middle, Pos::Last, Pos::Only] {
        for steps in [1u16, 96] {
            let target = of(th(10), steps, false);
            let what = format!("{pos:?}, {steps} steps");
            let (items, plants) = around(pos, &target);
            let mut s = open_items(real, &items, &plants);
            go_to(&mut s, target.number);
            let before = snap(&mut s, &["SCR_STACK", "APP_TEXT", "LIB_STATE"]);
            ask(&mut s, &target, &what);
            let (answer, _) = s.key(YES.0);
            s.ui.press(YES.1);
            assert_eq!(answer, REDRAW, "{what}: Yes lists at once");
            let after = snap(&mut s, &["SCR_STACK", "APP_TEXT", "LIB_STATE"]);
            assert_deleted(&before, &after, &target.name(), target.bytes.len(), &what);
            let list = if matches!(pos, Pos::Only) { 0 } else { LISTING };
            assert_eq!(
                mode(&mut s),
                (list, vec![0; 4]),
                "{what}: the mode is the list's"
            );
            s.same_frame(&format!("{what}: the list after Yes"));
            seen.push((format!("{pos:?}"), steps, target.bytes.len()));
        }
    }
    assert_eq!(seen.len(), 8);
    assert!(seen.iter().any(|c| c.2 == 19) && seen.iter().any(|c| c.2 == 304));
}

#[test]
fn yes_deletes_exactly_the_asked_proof_and_lists_as_the_model_does() {
    yes(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn yes_deletes_exactly_the_asked_proof_and_lists_as_the_model_does_on_the_reference_os() {
    yes(true);
}

fn cursor_rules(real: bool) {
    let nine: Vec<Plant> = (1..=9).map(|k| sound(k, 1 + k as u16, false)).collect();
    let mut s = open_items(real, &items_of(&nine), &nine);
    down(&mut s, 8);
    assert_eq!(s.bytes()[1], 8, "the cursor is on the ninth row");
    let target = nine[8].clone();
    assert_eq!(number_at(&mut s), target.number);
    ask(&mut s, &target, "nine, the last");
    assert_eq!(press(&mut s, KEY_F1_SCAN, Key::F1), REDRAW);
    s.same_frame("nine, the last, after Yes");
    let b = s.bytes();
    assert_eq!(
        (b[1], b[2]),
        (7, 2),
        "the cursor is the new last row, the first row by the rule"
    );

    let many: Vec<Plant> = (1..=33)
        .map(|k| sound(k, 1 + (k % 5) as u16, false))
        .collect();
    for (row, name) in [(2usize, "the third"), (31, "the last listed")] {
        let mut s = open_items(real, &items_of(&many), &many);
        down(&mut s, row);
        let target = many[row].clone();
        assert_eq!(number_at(&mut s), target.number, "{name}");
        let before = s.ui.state();
        ask(&mut s, &target, name);
        assert_eq!(press(&mut s, KEY_F1_SCAN, Key::F1), REDRAW);
        s.same_frame(&format!("{name} of 33, after Yes"));
        let (
            mcui::State::MyProofs {
                rows: r0,
                count: c0,
                ..
            },
            mcui::State::MyProofs { rows, count, .. },
        ) = (before, s.ui.state())
        else {
            panic!("My proofs")
        };
        assert_eq!(
            (r0, c0, rows, count),
            (32, 33, 32, 32),
            "{name}: the 33rd comes in"
        );
    }
}

const KEY_F1_SCAN: u8 = crate::screen::KEY_F1;

#[test]
fn after_yes_the_cursor_and_the_first_row_are_the_models_with_nine_rows_and_with_33() {
    cursor_rules(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn after_yes_the_cursor_and_the_first_row_are_the_models_on_the_reference_os() {
    cursor_rules(true);
}

#[allow(dead_code)]
const _: u8 = KEY_F5;
