//! The count of saved proofs on Libraries' My proofs row and in the list's title, from the app and from the model: with 0, 3 and
//! 17 proofs, with variables that are not proofs beside them, and after a proof is planted while the list is open and the list
//! is left and entered again.

use crate::myp_del_watch::{key, on_proofs};
use crate::myp_shots_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::plant;
use mcui::canvas::Call;
use mcui::{Key, State};

/// Names that are not saved proofs, with bytes of the kinds a proof's variable holds.
const NOT_PROOFS: [&str; 4] = ["MP000", "MQ0001", "MP00012", "MPxyz1"];

/// The count the model draws on Libraries' My proofs row, as text.
pub fn libraries_count(w: &mut Walker) -> String {
    let rows: Vec<String> = w
        .list
        .ui
        .frame_calls()
        .1
        .iter()
        .filter_map(|c| match c {
            Call::ListRow { left, right, .. } if left == "My proofs" => Some(right.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 1, "one My proofs row on Libraries");
    rows[0].clone()
}

/// The count in the list's title, from the model.
pub fn title_count(w: &mut Walker) -> String {
    let titles: Vec<String> = w
        .list
        .ui
        .frame_calls()
        .1
        .iter()
        .filter_map(|c| match c {
            Call::Title { left, right, .. } if left == "My proofs" => Some(right.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(titles.len(), 1, "one title on the list");
    titles[0].clone()
}

fn proofs(n: usize) -> Vec<crate::myp_open::Var> {
    (1..=n).map(|i| sound(&format!("tp{i}"), 1)).collect()
}

/// Leaves the list for Libraries, whose frame the key compares with the model's, and returns that frame and its count.
fn on_libraries(w: &mut Walker) -> (Vec<u8>, String) {
    key(w, CLEAR, Key::Clear);
    assert!(matches!(w.list.ui.state(), State::Libraries { .. }));
    (w.list.run.frame(), libraries_count(w))
}

fn the_count_is_the_models_on_libraries_and_in_the_title(real: bool) {
    let mut frames = Vec::new();
    for (n, beside) in [(0, false), (3, false), (3, true), (17, false), (17, true)] {
        let mut w = on_proofs(real, &proofs(n));
        let what = format!(
            "{n} proofs, {} beside",
            if beside { "4 names" } else { "none" }
        );
        assert_eq!(title_count(&mut w), format!("{n}/16"), "{what}: the title");
        if beside {
            for name in NOT_PROOFS {
                plant(&mut w, name, &[1, 2, 3, 4]);
            }
        }
        let (frame, count) = on_libraries(&mut w);
        assert_eq!(count, n.to_string(), "{what}: Libraries");
        key(&mut w, F1, Key::F1);
        assert_eq!(
            title_count(&mut w),
            format!("{n}/16"),
            "{what}: the title again"
        );
        let State::MyProofs { rows, count, .. } = w.list.ui.state() else {
            panic!("{what}: the list is open")
        };
        assert_eq!((rows, count), (n, n), "{what}: the list");
        if !beside {
            frames.push(frame);
        }
    }
    assert_eq!(frames.len(), 3, "the three counts were drawn");
    for (i, a) in frames.iter().enumerate() {
        for b in &frames[i + 1..] {
            assert_ne!(a, b, "Libraries differs by its count");
        }
    }
}

fn a_proof_planted_while_the_list_is_open_is_counted_when_it_is_entered_again(real: bool) {
    let mut w = on_proofs(real, &proofs(3));
    assert_eq!(title_count(&mut w), "3/16");
    put(&mut w, &sound("tp4", 1));
    let (_, count) = on_libraries(&mut w);
    assert_eq!(count, "4", "Libraries counts the planted proof");
    key(&mut w, F1, Key::F1);
    assert_eq!(title_count(&mut w), "4/16", "the list's title");
    let State::MyProofs { rows, count, .. } = w.list.ui.state() else {
        panic!("the list is open")
    };
    assert_eq!((rows, count), (4, 4));
}

#[test]
fn myp_count_libraries_and_title() {
    the_count_is_the_models_on_libraries_and_in_the_title(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_count_libraries_and_title() {
    the_count_is_the_models_on_libraries_and_in_the_title(true);
}

#[test]
fn myp_count_after_a_plant_with_the_list_open() {
    a_proof_planted_while_the_list_is_open_is_counted_when_it_is_entered_again(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_count_after_a_plant_with_the_list_open() {
    a_proof_planted_while_the_list_is_open_is_counted_when_it_is_entered_again(true);
}
