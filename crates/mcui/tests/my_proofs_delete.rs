//! Del and its confirmation on the My proofs screen: which rows ask, what each key answers, what
//! Yes removes, and what the check at Yes refuses.

mod support;

use mcui::Key::{self, *};
use mcui::State;
use support::kit::{aply, kept, notice, refused, summed, try_open};
use support::mine::{Mk, Rig, mp};
use support::{press, title_is};

const NOT_YES: [Key; 9] = [Up, Down, Left, Right, On, F2, F3, F4, Letter('b')];

#[test]
fn del_asks_for_a_sound_done_changed_or_damaged_variable_in_ram_and_refuses_the_rest() {
    let asks = [Mk::Sound(2), Mk::Done(2), Mk::Changed, Mk::Damaged];
    for mk in asks {
        let mut rig = Rig::new();
        rig.plant("tp3", mk, false);
        rig.mine();
        let held = rig.held();
        rig.ui.press_settled(F5);
        let (cursor, top, rows, count, _, confirming) = rig.at();
        assert_eq!(
            (cursor, top, rows, count, confirming),
            (0, 0, 1, 1, true),
            "{mk:?}"
        );
        assert_eq!((rig.ui.depth(), rig.held()), (2, held), "{mk:?}");
    }
    for mk in [
        Mk::Sound(2),
        Mk::Done(2),
        Mk::Changed,
        Mk::Damaged,
        Mk::Foreign,
    ] {
        let mut rig = Rig::new();
        rig.plant("tp3", mk, true);
        rig.mine();
        let held = rig.held();
        refused(&mut rig.ui, &[F5], "Delete", "Unarchive it first", None);
        assert_eq!((rig.held(), rig.at().5), (held, false), "{mk:?}");
    }
    let mut rig = Rig::new();
    rig.plant("tp3", Mk::Foreign, false);
    rig.mine();
    let held = rig.held();
    refused(
        &mut rig.ui,
        &[F5],
        "Delete",
        "Not a proof, use the memory menu",
        None,
    );
    assert_eq!((rig.held(), rig.at().5), (held, false));
}

/// Six rows, the cursor on the third, and the confirmation up.
fn asking() -> Rig {
    let mut rig = Rig::new();
    rig.plant_tps(6);
    rig.plant("tp3", Mk::Sound(3), false);
    rig.mine();
    press(&mut rig.ui, &[Down, Down, F5]);
    assert_eq!(rig.at(), (2, 0, 6, 6, Some(mp(rig.n("tp3"))), true));
    rig
}

#[test]
fn f5_enter_and_clear_say_no_and_every_other_key_but_f1_stays_in_the_question() {
    for key in [F5, Enter, Clear] {
        let mut rig = Rig::new();
        rig.plant_tps(6);
        rig.mine();
        press(&mut rig.ui, &[Down, Down]);
        let (frame, state, held) = (rig.ui.frame(), rig.ui.state(), rig.held());
        rig.ui.press_settled(F5);
        assert!(rig.ui.frame() != frame);
        rig.ui.press_settled(key);
        assert!(
            rig.ui.frame() == frame && rig.ui.state() == state,
            "{key:?}"
        );
        assert_eq!((rig.held(), rig.ui.depth()), (held, 2), "{key:?}");
    }
    for key in NOT_YES {
        let mut rig = asking();
        let (frame, state, held) = (rig.ui.frame(), rig.ui.state(), rig.held());
        rig.ui.press_settled(key);
        assert!(
            rig.ui.frame() == frame && rig.ui.state() == state,
            "{key:?}"
        );
        assert_eq!((rig.held(), rig.ui.depth()), (held, 2), "{key:?}");
    }
}

/// Five changed variables of the numbers of `tp2`, `tp4`, `tp6`, `tp8` and `tp10`, none sound.
fn five() -> Rig {
    let mut rig = Rig::new();
    for n in [2, 4, 6, 8, 10] {
        rig.plant(&format!("tp{n}"), Mk::Changed, false);
    }
    rig
}

#[test]
fn yes_removes_the_one_variable_and_nothing_else_beside_a_copy_of_its_bytes() {
    // The variable, the number its bytes are copied under, the cursor row, and the one it lands on.
    let cases = [
        ("tp2", "tp3", 0, 0, "tp3"),
        ("tp6", "tp7", 2, 2, "tp7"),
        ("tp10", "tp9", 5, 4, "tp9"),
    ];
    for (label, beside, cursor, lands, name) in cases {
        let mut rig = five();
        let bytes = rig.bytes(label, Mk::Changed);
        rig.ui.plant_proof(rig.n(beside), bytes, false);
        rig.mine();
        press(&mut rig.ui, &vec![Down; cursor]);
        let before = rig.held();
        assert_eq!(before.len(), 6);
        assert_eq!(rig.at().4, Some(mp(rig.n(label))));
        press(&mut rig.ui, &[F5, F1]);
        assert_eq!(rig.ui.depth(), 2, "no notice");
        let want: Vec<_> = before.into_iter().filter(|v| v.0 != rig.n(label)).collect();
        assert_eq!(rig.held(), want, "{label}");
        let (c, top, rows, count, now, confirming) = rig.at();
        assert_eq!(
            (c, top, rows, count, confirming),
            (lands, 0, 5, 5, false),
            "{label}"
        );
        let landed = if label == "tp10" { beside } else { name };
        assert_eq!(now, Some(mp(rig.n(landed))), "{label}");
        assert!(rig.held().iter().any(|v| v.0 == rig.n(beside)));
    }
}

#[test]
fn yes_on_the_only_row_leaves_an_empty_list_whatever_state_it_was() {
    for mk in [Mk::Sound(3), Mk::Done(3), Mk::Changed, Mk::Damaged] {
        let mut rig = Rig::new();
        rig.plant("tp4", mk, false);
        rig.mine();
        press(&mut rig.ui, &[F5, F1]);
        assert_eq!(rig.at(), (0, 0, 0, 0, None, false), "{mk:?}");
        assert!(rig.held().is_empty());
    }
}

/// What the variable is changed to between Del and Yes.
enum Change {
    Removed,
    Archived,
    Longer,
    Magic,
    Sum,
    Replaced,
}

/// Five rows, Del on the third, `change` made to its variable, then Yes: the notice, and the rows
/// as the list is built again.
fn yes_after(change: Change) {
    let mut rig = Rig::new();
    rig.plant_tps(5);
    let n = rig.n("tp3");
    let bytes = summed(rig.bytes("tp3", Mk::Done(2)));
    assert_ne!(bytes[14..16], [0, 0], "a sum word that is not zero");
    rig.ui.plant_proof(n, bytes.clone(), false);
    rig.mine();
    press(&mut rig.ui, &[Down, Down, F5]);
    assert_eq!(rig.at().2, 5);
    let (gone, magic) = (
        matches!(change, Change::Removed),
        matches!(change, Change::Magic),
    );
    match change {
        Change::Removed => rig.ui.remove_proof(n),
        Change::Archived => rig.ui.plant_proof(n, bytes.clone(), true),
        Change::Longer => rig.ui.plant_proof(n, [&bytes[..], &[0]].concat(), false),
        Change::Magic => rig
            .ui
            .plant_proof(n, [&b"MCTq"[..], &bytes[4..]].concat(), false),
        Change::Sum => rig
            .ui
            .plant_proof(n, support::mine::flipped(bytes.clone(), 14), false),
        Change::Replaced => {
            let mut other = bytes.clone();
            other[11] = 0xff;
            rig.ui.plant_proof(n, summed(other), false);
        }
    }
    let held = rig.held();
    rig.ui.press_settled(F1);
    assert_eq!(notice(&rig.ui), "Delete");
    assert!(support::kit::says(
        &rig.ui.frame(),
        "Not deleted, it has changed"
    ));
    assert_eq!(rig.held(), held);
    rig.ui.press_settled(Clear);
    let now = rig.at();
    let (rows, cursor) = (if gone { 4 } else { 5 }, if magic { 4 } else { 2 });
    assert_eq!((now.0, now.1, now.2, now.5), (cursor, 0, rows, false));
    assert_eq!(rig.held(), held);
    assert_eq!(rig.ui.depth(), 2);
}

#[test]
fn yes_refuses_a_variable_that_is_gone() {
    yes_after(Change::Removed);
}

#[test]
fn yes_refuses_a_variable_that_is_archived() {
    yes_after(Change::Archived);
}

#[test]
fn yes_refuses_a_variable_that_is_longer() {
    yes_after(Change::Longer);
}

#[test]
fn yes_refuses_a_variable_that_lost_its_magic() {
    yes_after(Change::Magic);
}

#[test]
fn yes_refuses_a_variable_whose_sum_word_changed() {
    yes_after(Change::Sum);
}

#[test]
fn yes_refuses_a_variable_replaced_by_another_of_the_same_size() {
    yes_after(Change::Replaced);
}

/// Three rows, Del on the second after its variable became `bytes`, none when it is gone: the
/// notice, and the variables untouched.
fn del_with_no_header(bytes: Option<Vec<u8>>, what: &str) {
    let mut rig = Rig::new();
    rig.plant_tps(3);
    rig.mine();
    press(&mut rig.ui, &[Down]);
    let n = rig.n("tp2");
    assert_eq!(rig.at().4, Some(mp(n)), "{what}");
    match &bytes {
        None => rig.ui.remove_proof(n),
        Some(b) => rig.ui.plant_proof(n, b.clone(), false),
    }
    let held = rig.held();
    rig.ui.press_settled(F5);
    assert_eq!(notice(&rig.ui), "Delete", "{what}");
    assert!(
        support::kit::says(&rig.ui.frame(), "Not deleted, it has changed"),
        "{what}"
    );
    assert_eq!(rig.held(), held, "{what}");
    rig.ui.press_settled(Clear);
    assert!(!rig.at().5, "{what}");
    assert_eq!((rig.ui.depth(), rig.held()), (2, held), "{what}");
}

#[test]
fn del_on_a_variable_gone_since_the_list_was_built_gives_the_changed_notice() {
    del_with_no_header(None, "absent");
}

#[test]
fn del_on_a_variable_shorter_than_its_header_gives_the_changed_notice() {
    for len in [0, 1, 15] {
        del_with_no_header(Some(vec![0x4d; len]), &format!("{len} bytes"));
    }
}

#[test]
fn a_change_the_check_does_not_look_at_still_deletes() {
    let mut rig = Rig::new();
    let n = rig.n("tp3");
    let bytes = summed(rig.bytes("tp3", Mk::Sound(2)));
    rig.ui.plant_proof(n, bytes.clone(), false);
    rig.mine();
    press(&mut rig.ui, &[F5]);
    let mut stepped = bytes;
    stepped[17] ^= 0x01;
    rig.ui.plant_proof(n, stepped, false);
    rig.ui.press_settled(F1);
    assert_eq!((rig.ui.depth(), rig.held().len()), (2, 0));
    assert_eq!(rig.at(), (0, 0, 0, 0, None, false));
}

fn lib_count(ui: &mcui::Ui) -> String {
    ui.frame_calls()
        .1
        .into_iter()
        .find_map(|call| match call {
            mcui::canvas::Call::ListRow { left, right, .. } if left == "My proofs" => Some(right),
            _ => None,
        })
        .expect("the My proofs row is drawn")
}

#[test]
fn the_count_on_libraries_is_the_title_of_the_list_at_the_start_after_a_new_proof_and_a_delete() {
    let mut rig = Rig::new();
    // The state's count, with the drawn title `drawn` of the list read from its pixels.
    let title_count = |rig: &mut Rig, drawn: &str| {
        rig.mine();
        let count = rig.at().3;
        let title = format!("{drawn}/16");
        assert!(title_is(&rig.ui.frame(), "My proofs", &title), "{title}");
        press(&mut rig.ui, &[Clear, Up]);
        count
    };
    assert_eq!(
        (lib_count(&rig.ui), title_count(&mut rig, "0")),
        ("0".into(), 0)
    );

    try_open(&mut rig.ui, "tp1");
    aply(&mut rig.ui, "a1i");
    assert_eq!(kept(&rig.ui).len(), 1);
    while rig.ui.depth() > 1 {
        rig.ui.press_settled(Clear);
    }
    assert_eq!(
        (lib_count(&rig.ui), title_count(&mut rig, "1")),
        ("1".into(), 1)
    );

    rig.plant("tp5", Mk::Sound(1), true);
    rig.plant("tp6", Mk::Foreign, false);
    assert_eq!(
        (lib_count(&rig.ui), title_count(&mut rig, "3")),
        ("3".into(), 3)
    );

    rig.mine();
    press(&mut rig.ui, &[F5, F1, Clear]);
    assert_eq!(rig.ui.state(), State::Libraries { cursor: 1, top: 0 });
    press(&mut rig.ui, &[Up]);
    assert_eq!(
        (lib_count(&rig.ui), title_count(&mut rig, "2")),
        ("2".into(), 2)
    );
}

/// Nine rows with the cursor on the last: the first row shown is 3.
fn off_the_top() -> Rig {
    let mut rig = Rig::new();
    rig.plant_tps(9);
    rig.mine();
    press(&mut rig.ui, &[Down; 8]);
    let (cursor, top, rows, ..) = rig.at();
    assert_eq!((cursor, top, rows), (8, 3, 9));
    rig
}

#[test]
fn no_leaves_the_cursor_and_the_first_row_shown_where_they_were_with_the_window_off_the_top() {
    for no in [F5, Enter, Clear] {
        let mut rig = off_the_top();
        let held = rig.held();
        rig.ui.press_settled(F5);
        assert!(rig.at().5, "{no:?}");
        rig.ui.press_settled(no);
        let (cursor, top, rows, count, name, confirming) = rig.at();
        assert_eq!(
            (cursor, top, rows, count, confirming),
            (8, 3, 9, 9, false),
            "{no:?}"
        );
        assert_eq!(name, Some(mp(rig.n("tp9"))), "{no:?}");
        assert_eq!(rig.held(), held, "{no:?}");
    }
}

#[test]
fn yes_on_the_last_row_with_the_window_off_the_top_moves_the_cursor_up_and_the_window_with_it() {
    let mut rig = off_the_top();
    press(&mut rig.ui, &[F5, F1]);
    let (cursor, top, rows, count, name, confirming) = rig.at();
    assert_eq!((cursor, top, rows, count, confirming), (7, 2, 8, 8, false));
    assert_eq!(name, Some(mp(rig.n("tp8"))));
}

#[test]
fn yes_on_a_middle_row_of_a_window_off_the_top_leaves_the_first_row_where_it_was() {
    let mut rig = Rig::new();
    rig.plant_tps(12);
    rig.mine();
    press(&mut rig.ui, &[Down; 8]);
    let (cursor, top, rows, ..) = rig.at();
    assert_eq!((cursor, top, rows), (8, 3, 12));
    assert_eq!(rig.at().4, Some(mp(rig.n("tp9"))));
    press(&mut rig.ui, &[F5, F1]);
    let (cursor, top, rows, count, name, confirming) = rig.at();
    assert_eq!(
        (cursor, top, rows, count, confirming),
        (8, 3, 11, 11, false)
    );
    assert_eq!(name, Some(mp(rig.n("tp10"))));
}
