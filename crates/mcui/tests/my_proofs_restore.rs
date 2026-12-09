//! Handing a saved proof back to the interface: it becomes the variable of its theorem's number,
//! except where that variable is archived.

mod support;

use mcui::{RestoreError, Ui};
use support::kit::{aply, kept, try_open};
use support::mine::seventeen;
use support::{index_of, ui_over};

/// The proof of `label` after one application of `a1i`, as Try saves it.
fn donated(label: &str) -> mcui::SavedProof {
    let mut donor = ui_over(seventeen(), &[], &[]);
    try_open(&mut donor, label);
    aply(&mut donor, "a1i");
    kept(&donor).remove(0)
}

fn owned(ui: &Ui) -> Vec<(u16, Vec<u8>, bool)> {
    ui.variables()
        .into_iter()
        .map(|(n, b, a)| (n, b.to_vec(), a))
        .collect()
}

#[test]
fn a_restored_proof_becomes_the_variable_of_its_theorems_number() {
    let saved = donated("tp6");
    let number = index_of(&seventeen(), "tp6") as u16;

    let mut ui = ui_over(seventeen(), &[], &[]);
    ui.plant_proof(number, b"older".to_vec(), false);
    ui.restore_proof(saved.clone()).unwrap();
    assert_eq!(ui.variables(), [(number, &saved.bytes[..], false)]);
}

#[test]
fn a_restored_proof_is_refused_over_an_archived_variable_and_leaves_it_byte_for_byte() {
    let saved = donated("tp6");
    let number = index_of(&seventeen(), "tp6") as u16;
    let other = index_of(&seventeen(), "tp7") as u16;
    let sound = donated("tp7").bytes;
    let mut padded = saved.bytes.clone();
    padded.resize(304, 0xa5);
    for (what, bytes) in [
        ("foreign", b"older".to_vec()),
        ("empty", Vec::new()),
        ("sound", padded.clone()),
    ] {
        let mut ui = ui_over(seventeen(), &[], &[]);
        ui.plant_proof(other, sound.clone(), false);
        ui.plant_proof(number, bytes.clone(), true);
        let before = owned(&ui);
        assert_eq!(
            ui.restore_proof(saved.clone()),
            Err(RestoreError::Unreadable("Unarchive it first")),
            "{what}"
        );
        assert_eq!(owned(&ui), before, "{what}");
        assert_eq!(ui.variables()[1], (number, &bytes[..], true), "{what}");
    }
}
