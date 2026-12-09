//! The My proofs list: what each key does, how the cursor and the window move, what Open does
//! with each state of variable, and where the cursor lands when the list is built again.

mod support;

use mcui::Key::{self, *};
use mcui::canvas::Call;
use mcui::{State, Ui};
use support::kit::{at, notice, refused, refused_as, try_open};
use support::mine::{Mk, Rig, flipped, mp, real};
use support::{open, press};

const EVERY_KEY: [Key; 14] = [
    Up,
    Down,
    Left,
    Right,
    Enter,
    Clear,
    On,
    F1,
    F2,
    F3,
    F4,
    F5,
    Letter('a'),
    Letter('7'),
];

/// The text of each list row on screen: left, right and whether it is selected.
fn shown(ui: &Ui) -> Vec<(String, String, bool)> {
    ui.frame_calls()
        .1
        .into_iter()
        .filter_map(|call| match call {
            Call::ListRow {
                left,
                right,
                selected,
                ..
            } => Some((left, right, selected)),
            _ => None,
        })
        .collect()
}

#[test]
fn enter_and_f1_open_the_list_with_the_cursor_on_the_first_row_and_f2_f3_stay_as_they_were() {
    for key in [Enter, F1] {
        let mut rig = Rig::new();
        rig.plant_tps(3);
        press(&mut rig.ui, &[Down, key]);
        let name = Some(mp(rig.n("tp1")));
        assert_eq!(rig.at(), (0, 0, 3, 3, name, false), "{key:?}");
        assert_eq!(rig.ui.depth(), 2, "{key:?}");
        rig.ui.press_settled(Clear);
        assert_eq!(
            rig.ui.state(),
            State::Libraries { cursor: 1, top: 0 },
            "{key:?}"
        );
    }
    let mut rig = Rig::new();
    press(&mut rig.ui, &[Down, F2]);
    assert_eq!(notice(&rig.ui), "Verify");
    press(&mut rig.ui, &[Clear, F3]);
    assert_eq!(rig.ui.state(), State::About);
}

#[test]
fn at_most_32_rows_are_listed_the_title_counts_every_variable_and_a_delete_brings_the_33rd_in() {
    let mut rig = Rig::new();
    rig.plant_tps(33);
    rig.mine();
    let (_, _, rows, count, ..) = rig.at();
    assert_eq!((rows, count), (32, 33));
    press(&mut rig.ui, &[Right; 20]);
    assert_eq!(rig.at().0, 31);
    let last = shown(&rig.ui).pop().unwrap();
    assert_eq!(last.0, "tp32");
    press(&mut rig.ui, &[Up; 31]);
    press(&mut rig.ui, &[F5, F1]);
    let (cursor, _, rows, count, name, _) = rig.at();
    assert_eq!((cursor, rows, count), (0, 32, 32));
    assert_eq!(name, Some(mp(rig.n("tp2"))));
    press(&mut rig.ui, &[Right; 20]);
    assert_eq!(shown(&rig.ui).pop().unwrap().0, "tp33");
}

/// Presses each key and checks the cursor and the first row it leaves.
fn walk(rig: &mut Rig, steps: &[(Key, usize, usize)]) {
    for (i, &(key, cursor, top)) in steps.iter().enumerate() {
        rig.ui.press_settled(key);
        let (c, t, ..) = rig.at();
        assert_eq!((c, t), (cursor, top), "step {i}: {key:?}");
    }
}

#[test]
fn up_down_left_right_stop_at_both_ends_and_move_the_window_for_7_rows() {
    let mut rig = Rig::new();
    rig.plant_tps(7);
    rig.mine();
    let down: Vec<_> = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 1), (6, 1)]
        .map(|(c, t)| (Down, c, t))
        .to_vec();
    walk(&mut rig, &down);
    let up: Vec<_> = [(5, 1), (4, 1), (3, 1), (2, 1), (1, 1), (0, 0), (0, 0)]
        .map(|(c, t)| (Up, c, t))
        .to_vec();
    walk(&mut rig, &up);
    let pages = [
        (Right, 6, 1),
        (Right, 6, 1),
        (Left, 0, 0),
        (Left, 0, 0),
        (Down, 1, 0),
        (Right, 6, 1),
        (Up, 5, 1),
        (Left, 0, 0),
    ];
    walk(&mut rig, &pages);
}

#[test]
fn the_pages_and_arrows_cross_the_32_rows_of_a_33_variable_list() {
    let mut rig = Rig::new();
    rig.plant_tps(33);
    rig.mine();
    let right = [
        (6, 1),
        (12, 7),
        (18, 13),
        (24, 19),
        (30, 25),
        (31, 26),
        (31, 26),
    ];
    walk(&mut rig, &right.map(|(c, t)| (Right, c, t)));
    walk(&mut rig, &[(Down, 31, 26), (Up, 30, 26)]);
    let left = [(24, 24), (18, 18), (12, 12), (6, 6), (0, 0), (0, 0)];
    walk(&mut rig, &left.map(|(c, t)| (Left, c, t)));
    walk(&mut rig, &[(Up, 0, 0), (Down, 1, 0), (Left, 0, 0)]);
}

#[test]
fn every_key_acts_or_leaves_the_frame_and_the_state_alone() {
    let acts = [Up, Down, Left, Right, Enter, Clear, F1, F5];
    for key in EVERY_KEY {
        let mut rig = Rig::new();
        rig.plant_tps(9);
        rig.mine();
        press(&mut rig.ui, &[Down; 4]);
        let (frame, state, held) = (rig.ui.frame(), rig.ui.state(), rig.held());
        rig.ui.press_settled(key);
        let same = rig.ui.frame() == frame && rig.ui.state() == state;
        assert_eq!(same, !acts.contains(&key), "{key:?}");
        assert_eq!(rig.held(), held, "{key:?} changed a variable");
    }
}

#[test]
fn with_no_row_every_key_but_clear_stays() {
    for key in EVERY_KEY {
        let mut rig = Rig::new();
        rig.mine();
        let (frame, state) = (rig.ui.frame(), rig.ui.state());
        rig.ui.press_settled(key);
        if key == Clear {
            assert_eq!(rig.ui.state(), State::Libraries { cursor: 1, top: 0 });
        } else {
            assert!(
                rig.ui.frame() == frame && rig.ui.state() == state,
                "{key:?}"
            );
        }
    }
}

#[test]
fn the_rows_say_the_label_or_the_name_and_the_steps_or_the_state() {
    let mut rig = Rig::new();
    let marks = [
        ("tp1", Mk::Sound(0), false),
        ("tp2", Mk::Sound(1), false),
        ("tp3", Mk::Sound(12), true),
        ("tp4", Mk::Done(2), true),
        ("tp5", Mk::Changed, false),
        ("tp6", Mk::Damaged, true),
        ("tp7", Mk::Foreign, false),
    ];
    for (label, mk, archived) in marks {
        rig.plant(label, mk, archived);
    }
    rig.mine();
    let want = [
        ("tp1".to_string(), "0 steps"),
        ("tp2".to_string(), "1 step"),
        ("tp3".to_string(), "* 12 steps"),
        ("tp4".to_string(), "* done"),
        (mp(rig.n("tp5")), "changed"),
        (mp(rig.n("tp6")), "* damaged"),
    ];
    let rows = shown(&rig.ui);
    let got: Vec<_> = rows
        .iter()
        .map(|(l, r, _)| (l.clone(), r.as_str()))
        .collect();
    assert_eq!(got, want);
    press(&mut rig.ui, &[Down; 6]);
    let last = shown(&rig.ui).pop().unwrap();
    assert_eq!(
        (last.0, last.1),
        (mp(rig.n("tp7")), "not a proof".to_string())
    );
}

#[test]
fn open_refuses_an_archived_variable_of_any_state_and_the_states_that_are_not_sound() {
    let cases = [
        (Mk::Sound(1), true, "Unarchive it first"),
        (Mk::Done(1), true, "Unarchive it first"),
        (Mk::Changed, true, "Unarchive it first"),
        (Mk::Damaged, true, "Unarchive it first"),
        (Mk::Foreign, true, "Unarchive it first"),
        (Mk::Changed, false, "the library has changed"),
        (Mk::Damaged, false, "the saved proof is damaged"),
        (Mk::Foreign, false, "Not a proof, use the memory menu"),
    ];
    for key in [Enter, F1] {
        for (mk, archived, text) in cases {
            let mut rig = Rig::new();
            rig.plant("tp2", mk, archived);
            rig.mine();
            let held = rig.held();
            let case = format!("{key:?} {mk:?} archived={archived}");
            refused_as(&mut rig.ui, &[key], "Prove", text, None, &case);
            assert_eq!(rig.held(), held, "{case}");
            assert_eq!(rig.ui.depth(), 2, "{case}");
        }
    }
}

/// A rig with a real proof of `label` among the one-step proofs `tp1` to `tp9`.
fn rig_with_real(label: &str) -> Rig {
    let mut rig = Rig::new();
    rig.plant_tps(9);
    rig.plant_real(label, false);
    rig
}

fn down_to(rig: &mut Rig, label: &str) {
    rig.mine();
    let rows = rig.ui.listing();
    let at = rows
        .iter()
        .position(|r| r.number == rig.n(label))
        .expect("the row is listed");
    press(&mut rig.ui, &vec![Down; at]);
}

#[test]
fn open_of_a_sound_proof_is_what_try_makes_of_it_and_clear_comes_back_to_the_list() {
    for (key, label) in [(Enter, "tp5"), (Enter, "tp9"), (F1, "tp5"), (F1, "tp9")] {
        let case = format!("{key:?} on {label}");
        let mut rig = rig_with_real(label);
        down_to(&mut rig, label);
        let (list_frame, list_state) = (rig.ui.frame(), rig.ui.state());
        rig.ui.press_settled(key);

        let mut try_ui = rig_with_real(label).ui;
        try_open(&mut try_ui, label);
        assert_eq!(rig.ui.state(), try_ui.state(), "{case}");
        assert!(rig.ui.frame() == try_ui.frame(), "{case}");
        assert_eq!(at(&rig.ui).steps, 1, "{case}");

        rig.ui.press_settled(Clear);
        assert_eq!(rig.ui.state(), list_state, "{case}");
        assert!(rig.ui.frame() == list_frame, "{case}");
    }
}

#[test]
fn a_finished_proof_in_ram_opens_where_try_from_the_theorem_screen_opens_those_bytes() {
    let finished = real("tp5");
    assert_eq!(finished[11], 0xfe);
    let mut rig = rig_with_real("tp5");
    rig.ui.plant_proof(rig.n("tp5"), finished.clone(), false);
    down_to(&mut rig, "tp5");
    assert_eq!(rig.at().4, Some(mp(rig.n("tp5"))));
    assert!(
        rig.ui
            .listing()
            .iter()
            .any(|r| r.done && r.steps == Some(1))
    );
    rig.ui.press_settled(Enter);

    let mut try_ui = rig_with_real("tp5").ui;
    try_ui.plant_proof(rig.n("tp5"), finished, false);
    try_open(&mut try_ui, "tp5");
    assert_eq!(at(&rig.ui).steps, 1);
    assert_eq!(rig.ui.state(), try_ui.state());
    assert!(rig.ui.frame() == try_ui.frame());
}

#[test]
fn a_proof_whose_sum_is_wrong_gives_trys_notice_and_clear_comes_back_to_the_list() {
    let mut rig = rig_with_real("tp4");
    let bytes = flipped(real("tp4"), 16);
    rig.ui.plant_proof(rig.n("tp4"), bytes.clone(), false);
    down_to(&mut rig, "tp4");
    let (frame, state) = (rig.ui.frame(), rig.ui.state());
    refused(
        &mut rig.ui,
        &[Enter],
        "Prove",
        "the saved proof is damaged",
        None,
    );
    assert!(rig.ui.frame() == frame && rig.ui.state() == state);
    assert!(rig.held().contains(&(rig.n("tp4"), bytes, false)));

    let mut try_ui = rig_with_real("tp4").ui;
    try_ui.plant_proof(rig.n("tp4"), flipped(real("tp4"), 16), false);
    open(&mut try_ui, "tp4");
    try_ui.press_settled(F4);
    rig.ui.press_settled(Enter);
    assert_eq!(rig.ui.state(), try_ui.state());
}

#[test]
fn a_sound_proof_left_304_bytes_long_opens() {
    let exact = real("tp3");
    assert_eq!(exact.len(), 19);
    let mut long = exact.clone();
    long.resize(304, 0xa5);
    let open_with = |bytes: Vec<u8>| {
        let mut rig = Rig::new();
        rig.ui.plant_proof(rig.n("tp3"), bytes, false);
        rig.mine();
        rig.ui.press_settled(Enter);
        rig.ui
    };
    let (a, b) = (open_with(exact), open_with(long));
    assert_eq!((at(&a).steps, at(&b).steps), (1, 1));
    assert!(a.frame() == b.frame());
}

/// Opens the proof under the cursor, undoes its only step, and goes back to the list.
fn undo_to_nothing(rig: &mut Rig) {
    rig.ui.press_settled(Enter);
    assert_eq!(at(&rig.ui).steps, 1);
    rig.ui.press_settled(F4);
    assert_eq!(at(&rig.ui).steps, 0);
    rig.ui.press_settled(Clear);
}

#[test]
fn a_proof_undone_to_nothing_leaves_the_list_and_the_cursor_takes_the_rule() {
    // 8 rows, the proof opened is the first, a middle one and the last.
    for (open_at, cursor, top) in [(0, 0, 0), (3, 3, 0), (7, 6, 1)] {
        let mut rig = Rig::new();
        rig.plant_tps(8);
        let label = format!("tp{}", open_at + 1);
        rig.plant_real(&label, false);
        rig.mine();
        press(&mut rig.ui, &vec![Down; open_at]);
        undo_to_nothing(&mut rig);
        let (c, t, rows, count, name, _) = rig.at();
        assert_eq!((c, t, rows, count), (cursor, top, 7, 7), "{label}");
        let next = if open_at == 7 {
            "tp7"
        } else {
            &format!("tp{}", open_at + 2)
        };
        assert_eq!(name, Some(mp(rig.n(next))), "{label}");
        assert!(shown(&rig.ui).iter().all(|(l, ..)| *l != label));
        assert_eq!(shown(&rig.ui).len(), 6, "no blank row shows: {label}");
    }
}

#[test]
fn the_cursor_follows_its_name_when_a_row_comes_in_above_it_or_its_variable_goes() {
    let mut rig = Rig::new();
    rig.plant_tps(8);
    rig.plant("tp7", Mk::Sound(1), true);
    rig.mine();
    press(&mut rig.ui, &[Down; 6]);
    assert_eq!((rig.at().0, rig.at().1), (6, 1));
    rig.ui.press_settled(F5);
    assert_eq!(notice(&rig.ui), "Delete");
    rig.plant("a1i", Mk::Sound(1), false);
    rig.ui.press_settled(Clear);
    let (cursor, top, rows, _, name, _) = rig.at();
    assert_eq!((cursor, top, rows), (7, 2, 9));
    assert_eq!(name, Some(mp(rig.n("tp7"))));

    rig.ui.press_settled(F5);
    rig.ui.remove_proof(rig.n("tp7"));
    rig.ui.press_settled(Clear);
    let (cursor, top, rows, _, name, _) = rig.at();
    assert_eq!((cursor, top, rows), (7, 2, 8));
    assert_eq!(name, Some(mp(rig.n("tp8"))));
}
