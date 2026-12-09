//! The My proofs screen drawn: each frame is compared with its checked-in art and its text is read
//! back from the pixels, so a blessed frame cannot be wrong unseen.

mod support;

use mcui::Key::*;
use mcui::canvas::text_width;
use mcui::{Key, Ui};
use support::mine::{
    CUT, Mk, OVEQ, Rig, WIDE, key_blank, keys_are, list_is, mp, row_blank, row_is,
};
use support::{check_frame, key_label_is, notice_says, press, title_is};

const LIST_KEYS: [&str; 5] = ["Open", "", "", "", "Del"];

fn pairs(rows: &[(String, String)]) -> Vec<(&str, &str)> {
    rows.iter().map(|(l, r)| (l.as_str(), r.as_str())).collect()
}

/// Checks the list on screen: the title count, the rows from `top`, the cursor row and the keys.
fn list(ui: &Ui, count: &str, rows: &[(String, String)], cursor: usize, name: &str) {
    let frame = ui.frame();
    let (keys, selected) = (LIST_KEYS, Some(cursor));
    assert!(
        list_is(&frame, count, &pairs(rows), selected, keys),
        "{name}"
    );
    check_frame(&frame, name);
}

/// `n` proofs of one step each, `tp1` to `tpN`, the keys pressed on the list, and the window the
/// state says: the cursor and the first row.
fn window(n: usize, keys: &[Key], at: (usize, usize), name: &str) {
    let mut rig = Rig::new();
    rig.plant_tps(n);
    rig.mine();
    press(&mut rig.ui, keys);
    let (cursor, top, listed, count, ..) = rig.at();
    assert_eq!(
        (cursor, top, listed, count),
        (at.0, at.1, n.min(32), n),
        "{name}"
    );
    let rows: Vec<_> = (top..listed.min(top + 6))
        .map(|i| (format!("tp{}", i + 1), "1 step".to_string()))
        .collect();
    list(&rig.ui, &format!("{n}/16"), &rows, cursor - top, name);
}

#[test]
fn the_lists_of_each_length_with_the_cursor_and_window_at_the_start_the_middle_and_the_end() {
    let down = |n: usize| vec![Down; n];
    window(1, &[], (0, 0), "myproofs-1");
    window(6, &[], (0, 0), "myproofs-6-first");
    window(6, &down(5), (5, 0), "myproofs-6-last");
    window(7, &[], (0, 0), "myproofs-7-first");
    window(7, &down(3), (3, 0), "myproofs-7-middle");
    window(7, &down(6), (6, 1), "myproofs-7-last");
    window(16, &[], (0, 0), "myproofs-16-first");
    window(16, &down(8), (8, 3), "myproofs-16-middle");
    window(16, &down(15), (15, 10), "myproofs-16-last");
    window(17, &[], (0, 0), "myproofs-17-first");
    window(17, &down(8), (8, 3), "myproofs-17-middle");
    window(17, &down(16), (16, 11), "myproofs-17-last");
    window(33, &[], (0, 0), "myproofs-33-first");
    window(33, &down(17), (17, 12), "myproofs-33-middle");
    window(33, &down(40), (31, 26), "myproofs-33-last");
}

#[test]
fn the_empty_list_says_none_on_row_three_and_has_no_keys() {
    let mut rig = Rig::new();
    rig.mine();
    let frame = rig.ui.frame();
    assert!(support::text_at(
        &frame,
        (96 - text_width("none")) / 2,
        3,
        "none",
        false
    ));
    assert!((1..7).filter(|&r| r != 3).all(|r| row_blank(&frame, r)));
    assert!((0..5).all(|k| key_blank(&frame, k)));
    assert!(title_is(&frame, "My proofs", "0/16"));
    check_frame(&frame, "myproofs-empty");
}

/// Plants `tp1` to `tp6` one in each state, the sound ones with 12 steps, done and 1 step.
fn every_state(archived: bool) -> Rig {
    let mut rig = Rig::new();
    let marks = [
        ("tp1", Mk::Sound(12)),
        ("tp2", Mk::Done(5)),
        ("tp3", Mk::Changed),
        ("tp4", Mk::Damaged),
        ("tp5", Mk::Foreign),
        ("tp6", Mk::Sound(1)),
    ];
    for (label, mk) in marks {
        rig.plant(label, mk, archived);
    }
    rig.mine();
    rig
}

#[test]
fn every_state_in_ram_and_archived_with_the_sound_ones_first() {
    for (archived, name, star) in [(false, "ram", ""), (true, "archived", "* ")] {
        let rig = every_state(archived);
        let n = |label| mp(rig.n(label));
        let rows = [
            ("tp1".to_string(), format!("{star}12 steps")),
            ("tp2".to_string(), format!("{star}done")),
            ("tp6".to_string(), format!("{star}1 step")),
            (n("tp3"), format!("{star}changed")),
            (n("tp4"), format!("{star}damaged")),
            (n("tp5"), format!("{star}not a proof")),
        ];
        list(
            &rig.ui,
            "6/16",
            &rows,
            0,
            &format!("myproofs-states-{name}"),
        );
    }
}

/// The one proof `label` in `mk`, drawn, with the left text the row shows.
fn single(label: &str, mk: Mk, archived: bool, shown: &str, right: &str, name: &str) {
    let mut rig = Rig::new();
    rig.plant(label, mk, archived);
    rig.mine();
    let frame = rig.ui.frame();
    assert!(
        list_is(&frame, "1/16", &[(shown, right)], Some(0), LIST_KEYS),
        "{name}"
    );
    check_frame(&frame, name);
}

#[test]
fn a_long_label_beside_each_right_text_and_the_label_that_is_cut() {
    let ellipsis = "\u{2026}";
    assert_eq!(
        (text_width(OVEQ), text_width(CUT), text_width(WIDE)),
        (44, 72, 95)
    );
    let s = Mk::Sound;
    single(OVEQ, s(1), false, OVEQ, "1 step", "myproofs-long-1");
    single(OVEQ, s(96), false, OVEQ, "96 steps", "myproofs-long-96");
    single(
        OVEQ,
        s(96),
        true,
        OVEQ,
        "* 96 steps",
        "myproofs-long-archived-96",
    );
    single(
        CUT,
        s(1),
        false,
        &format!("oveqan12dlon{ellipsis}"),
        "1 step",
        "myproofs-cut-1",
    );
    single(
        CUT,
        s(96),
        false,
        &format!("oveqan12dl{ellipsis}"),
        "96 steps",
        "myproofs-cut-96",
    );
    single(
        CUT,
        s(96),
        true,
        &format!("oveqan12{ellipsis}"),
        "* 96 steps",
        "myproofs-cut-archived-96",
    );
    single(CUT, Mk::Done(3), false, CUT, "done", "myproofs-cut-done");
    single("tp1", s(0), false, "tp1", "0 steps", "myproofs-zero-steps");
}

/// Checks the confirmation on screen.
fn confirm(ui: &Ui, left: &str, right: &str, name: &str) {
    let frame = ui.frame();
    assert!(title_is(&frame, "Delete", ""), "{name}");
    assert!(
        notice_says(&frame, &[(2, "Delete this proof?"), (3, left), (4, right)]),
        "{name}"
    );
    assert!([1, 5, 6].iter().all(|&r| row_blank(&frame, r)), "{name}");
    assert!((0..5).all(|k| match k {
        0 => key_label_is(&frame, 0, "Yes"),
        4 => key_label_is(&frame, 4, "No"),
        k => key_blank(&frame, k),
    }));
    check_frame(&frame, name);
}

#[test]
fn the_confirmation_for_each_state_and_for_a_label_that_is_cut() {
    let n = |label: &str| mp(Rig::new().n(label));
    for (down, left, right, name) in [
        (0, "tp1".to_string(), "12 steps", "sound"),
        (1, "tp2".to_string(), "done", "done"),
        (3, n("tp3"), "changed", "changed"),
        (4, n("tp4"), "damaged", "damaged"),
    ] {
        let mut rig = every_state(false);
        press(&mut rig.ui, &vec![Down; down]);
        rig.ui.press_settled(F5);
        confirm(&rig.ui, &left, right, &format!("myproofs-confirm-{name}"));
    }
    let mut rig = Rig::new();
    rig.plant(CUT, Mk::Sound(7), false);
    rig.mine();
    rig.ui.press_settled(F5);
    confirm(&rig.ui, CUT, "7 steps", "myproofs-confirm-cut");
}

#[test]
fn a_label_wider_than_a_line_is_cut_in_the_confirmation() {
    let mut rig = Rig::new();
    rig.plant(WIDE, Mk::Sound(2), false);
    rig.mine();
    rig.ui.press_settled(F5);
    assert!(text_width(WIDE) > 94);
    confirm(
        &rig.ui,
        "oveqan12dlongerlab\u{2026}",
        "2 steps",
        "myproofs-confirm-wide",
    );
}

/// Checks the notice on screen: its title, its lines from the row the body starts on, and a Back key.
fn notice(ui: &Ui, title: &str, lines: &[&str], name: &str) {
    let frame = ui.frame();
    assert!(title_is(&frame, title, ""), "{name}");
    let first = 1 + (6 - lines.len()) / 2;
    let at: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| (first + i, *l))
        .collect();
    assert!(notice_says(&frame, &at), "{name}");
    assert!(
        (1..7)
            .filter(|r| !(first..first + lines.len()).contains(r))
            .all(|r| row_blank(&frame, r)),
        "{name}"
    );
    assert!(key_label_is(&frame, 0, "Back") && (1..5).all(|k| key_blank(&frame, k)));
    check_frame(&frame, name);
}

/// A variable, whether it is archived, the key, the notice's title and lines, and its frame's name.
type Case = (
    Mk,
    bool,
    Key,
    &'static str,
    &'static [&'static str],
    &'static str,
);

#[test]
fn each_notice_the_screen_gives_with_the_lines_the_wrap_makes() {
    let cases: [Case; 6] = [
        (
            Mk::Sound(1),
            true,
            F1,
            "Prove",
            &["Unarchive it first"],
            "prove-archived",
        ),
        (
            Mk::Changed,
            false,
            F1,
            "Prove",
            &["the library has", "changed"],
            "prove-changed",
        ),
        (
            Mk::Damaged,
            false,
            F1,
            "Prove",
            &["the saved proof is", "damaged"],
            "prove-damaged",
        ),
        (
            Mk::Foreign,
            false,
            F1,
            "Prove",
            &["Not a proof, use the", "memory menu"],
            "prove-foreign",
        ),
        (
            Mk::Sound(1),
            true,
            F5,
            "Delete",
            &["Unarchive it first"],
            "delete-archived",
        ),
        (
            Mk::Foreign,
            false,
            F5,
            "Delete",
            &["Not a proof, use the", "memory menu"],
            "delete-foreign",
        ),
    ];
    for (mk, archived, key, title, lines, name) in cases {
        let mut rig = Rig::new();
        rig.plant("tp1", mk, archived);
        rig.mine();
        rig.ui.press_settled(key);
        notice(&rig.ui, title, lines, &format!("myproofs-notice-{name}"));
    }
}

#[test]
fn the_notice_of_a_delete_that_found_the_variable_changed() {
    let mut rig = Rig::new();
    rig.plant("tp1", Mk::Sound(1), false);
    rig.mine();
    rig.ui.press_settled(F5);
    rig.ui.remove_proof(rig.n("tp1"));
    rig.ui.press_settled(F1);
    let lines = ["Not deleted, it has", "changed"];
    notice(&rig.ui, "Delete", &lines, "myproofs-notice-delete-changed");
}

#[test]
fn libraries_shows_the_number_of_variables_held() {
    let mark = mcglyph::CHECK.to_string();
    for (n, name) in [(0, "0"), (3, "3"), (17, "17")] {
        let mut rig = Rig::new();
        rig.plant_tps(n);
        let frame = rig.ui.frame();
        let case = format!("{name} variables");
        assert!(title_is(&frame, "Libraries", "metacalc"), "{case}");
        assert!(row_is(&frame, 1, "logic", &mark, true), "{case}");
        assert!(row_is(&frame, 2, "My proofs", name, false), "{case}");
        assert!((3..7).all(|row| row_blank(&frame, row)), "{case}");
        assert!(keys_are(&frame, ["Open", "Run", "Info", "", ""]), "{case}");
        check_frame(&frame, &format!("myproofs-libraries-{name}"));
    }
}
