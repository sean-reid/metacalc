//! The delete that must not happen after Del: between the question and F1 the variable changes, or it has changed since the list
//! was built. Each case gives the "Not deleted, it has changed" notice with the machine as the change left it, and the list that
//! the notice closes on is the model's.

use crate::delete_rig::{data_of, resize_to};
use crate::list_rig::Plant;
use crate::myp_del_rig::*;
use crate::myp_rig::*;
use crate::os_rig::archive;
use crate::screen::{KEY_ENTER, KEY_F5, PUSH};
use crate::vars_rig::{delete, make};
use mcui::Key;

#[derive(Clone, Copy, Debug)]
enum Change {
    Removed,
    Archived,
    Longer,
    Shorter,
    Byte(usize),
    Longer256,
    Shorter256,
    Replaced,
}

const CHANGES: [Change; 13] = [
    Change::Removed,
    Change::Archived,
    Change::Longer,
    Change::Shorter,
    Change::Byte(0),
    Change::Byte(1),
    Change::Byte(2),
    Change::Byte(3),
    Change::Byte(14),
    Change::Byte(15),
    Change::Longer256,
    Change::Shorter256,
    Change::Replaced,
];

/// The target is 316 bytes long where a length of 256 less than it still holds a header.
fn population(how: Change) -> Vec<Plant> {
    let steps = if matches!(how, Change::Shorter256) {
        96
    } else {
        3
    };
    vec![
        sound(1, 2, false),
        sound(2, steps, false),
        sound(3, 1, false),
    ]
}

/// Makes `how` of the proof in the machine and in the model; the bytes it holds afterwards, none when it is gone.
fn change(s: &mut Screen, real: bool, p: &Plant, how: Change) {
    let name = p.name();
    let mut bytes = p.bytes.clone();
    match how {
        Change::Removed => {
            delete(&mut s.c, &name);
            s.ui.remove_proof(p.number);
            return;
        }
        Change::Archived => {
            archive(&mut s.c, real, &name);
            s.ui.plant_proof(p.number, bytes, true);
            return;
        }
        Change::Longer => {
            resize_to(&mut s.c, &name, bytes.len() as u16 + 1);
            bytes.push(0);
        }
        Change::Shorter => {
            resize_to(&mut s.c, &name, bytes.len() as u16 - 1);
            bytes.pop();
        }
        Change::Longer256 => {
            resize_to(&mut s.c, &name, bytes.len() as u16 + 256);
            bytes.resize(bytes.len() + 256, 0);
        }
        Change::Shorter256 => {
            assert_eq!(bytes.len(), 304, "the target is long enough to lose 256");
            resize_to(&mut s.c, &name, bytes.len() as u16 - 256);
            bytes.truncate(bytes.len() - 256);
        }
        Change::Byte(i) => {
            bytes[i] ^= 1;
            let (at, _) = data_of(&mut s.c, &name);
            s.c.m().load_ram(at + 2, &bytes);
        }
        Change::Replaced => {
            delete(&mut s.c, &name);
            bytes = of(p.number, 2, false).bytes;
            bytes[14] ^= 0x5A;
            make(&mut s.c, &name, bytes.len(), 0);
            let (at, _) = data_of(&mut s.c, &name);
            s.c.m().load_ram(at + 2, &bytes);
        }
    }
    s.ui.plant_proof(p.number, bytes, false);
}

fn changed_after_the_question(real: bool) {
    for how in CHANGES {
        let all = population(how);
        let mut s = open_items(real, &items_of(&all), &all);
        let target = all[1].clone();
        go_to(&mut s, target.number);
        let what = format!("{how:?}");
        ask(&mut s, &target, &what);
        change(&mut s, real, &target, how);
        let before = snap(&mut s, &["SCR_STACK", "SCR_VARS"]);
        let answer = press(&mut s, YES.0, YES.1);
        assert_eq!(answer, PUSH, "{what}: the notice is pushed");
        assert_eq!(pushed(&mut s), changed_notice(), "{what}: Not deleted");
        assert_eq!(
            mode(&mut s),
            (LISTING, vec![0; 4]),
            "{what}: back to the list first"
        );
        same_snap(
            &snap(&mut s, &["SCR_STACK", "SCR_VARS"]),
            &before,
            &format!("{what}: nothing deleted"),
        );
        press(&mut s, KEY_ENTER, Key::Enter);
        s.enter();
        s.same_frame(&format!("{what}: the list the notice closes on"));
    }
}

#[test]
fn a_proof_that_changed_after_the_question_is_not_deleted() {
    changed_after_the_question(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_proof_that_changed_after_the_question_is_not_deleted_on_the_reference_os() {
    changed_after_the_question(true);
}

fn changed_before_del(real: bool) {
    for how in [Change::Removed, Change::Shorter] {
        let all = population(how);
        let mut s = open_items(real, &items_of(&all), &all);
        let mut target = all[1].clone();
        go_to(&mut s, target.number);
        if matches!(how, Change::Shorter) {
            resize_to(&mut s.c, &target.name(), 15);
            target.bytes.truncate(15);
            s.ui.plant_proof(target.number, target.bytes.clone(), false);
        } else {
            change(&mut s, real, &target, how);
        }
        let before = snap(&mut s, &["SCR_STACK", "SCR_VARS"]);
        let frame = s.bytes();
        let what = format!("{how:?} before Del");
        assert_eq!(
            press(&mut s, KEY_F5, Key::F5),
            PUSH,
            "{what}: the notice at once"
        );
        assert_eq!(pushed(&mut s), changed_notice(), "{what}");
        assert_eq!(s.bytes(), frame, "{what}: the frame as it was");
        same_snap(
            &snap(&mut s, &["SCR_STACK", "SCR_VARS"]),
            &before,
            &format!("{what}: nothing written"),
        );
        press(&mut s, KEY_ENTER, Key::Enter);
        s.enter();
        s.same_frame(&format!("{what}: the list the notice closes on"));
    }
    let all = population(Change::Removed);
    let mut s = open_items(real, &items_of(&all), &all);
    let mut target = all[1].clone();
    go_to(&mut s, target.number);
    resize_to(&mut s.c, &target.name(), 16);
    target.bytes.resize(16, 0);
    assert_eq!(
        &target.bytes[..5],
        &all[1].bytes[..5],
        "the magic is kept at 16 bytes"
    );
    ask(&mut s, &target, "at the shortest length that asks");
}

#[test]
fn del_on_a_proof_that_is_gone_or_under_16_bytes_says_so_at_once() {
    changed_before_del(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn del_on_a_proof_that_is_gone_or_under_16_bytes_says_so_at_once_on_the_reference_os() {
    changed_before_del(true);
}
