//! The room a saved proof is left in: the calculator makes the variable 304 bytes, and what a
//! variable of that room opens as.

mod support;

use mcedit::Trial;
use mcui::Key::*;
use mcui::SavedProof;
use support::kit::{TWO_STEPS, aply, at, forged, kept, pack, refused, steps_of, try_open};
use support::{LOGIC, index_of, open, ui_over};

/// A theorem whose proof is five applications of `axs`, each under one more `ph ->`.
fn five_steps() -> String {
    let wff = |k: usize| format!("{}wch{}", "wph ".repeat(k), " wi".repeat(k));
    let mut proof = String::from("t5.1");
    for k in 1..=5 {
        proof = format!("wph {} {proof} axs", wff(k - 1));
    }
    format!(
        "${{ t5.1 $e |- ch $.\n t5 $p |- {} $= {proof} $. $}}\n",
        format_args!("{}ch{}", "( ph -> ".repeat(5), " )".repeat(5))
    )
}

/// The proofs of `label` as the calculator saves them after each of `count` applications of `axs`.
fn saved_after_each(lib: &[u8], label: &str, count: usize) -> Vec<SavedProof> {
    let mut donor = ui_over(lib.to_vec(), &[], &[]);
    try_open(&mut donor, label);
    (0..count)
        .map(|_| {
            aply(&mut donor, "axs");
            kept(&donor).remove(0)
        })
        .collect()
}

#[test]
fn a_sound_proof_left_304_bytes_long_opens_as_its_counted_steps() {
    let lib = pack(&format!("{LOGIC}{TWO_STEPS}{}", five_steps()));
    let (two, five) = (
        saved_after_each(&lib, "tt", 2),
        saved_after_each(&lib, "t5", 5),
    );
    let zero = forged(&two[0], |b| {
        b.truncate(16);
        b[12] = 0;
    });
    let forms = [
        ("tt", 0usize, zero),
        ("tt", 1, two[0].clone()),
        ("tt", 2, two[1].clone()),
        ("t5", 5, five[4].clone()),
    ];
    for (label, steps, saved) in forms {
        let number = index_of(&lib, label) as u16;
        assert_eq!(
            u16::from_le_bytes([saved.bytes[9], saved.bytes[10]]),
            number
        );
        assert_eq!(steps_of(&saved).len(), steps, "{label}");
        assert_eq!(saved.bytes.len(), Trial::saved_size(steps), "{label}");

        let mut exact = ui_over(lib.clone(), &[], &[]);
        exact.plant_proof(number, saved.bytes.clone(), false);
        try_open(&mut exact, label);
        assert_eq!(at(&exact).steps, steps, "{label}");

        for len in [saved.bytes.len() + 1, 100, 303, 304] {
            let mut padded_bytes = saved.bytes.clone();
            padded_bytes.resize(len, 0xa5);
            assert!(
                padded_bytes.len() > saved.bytes.len() && padded_bytes.len() <= 304,
                "{label} {len}"
            );
            let mut long = ui_over(lib.clone(), &[], &[]);
            long.plant_proof(number, padded_bytes, false);
            try_open(&mut long, label);
            assert_eq!(at(&long).steps, steps, "{label} {len} bytes");
            assert!(
                long.frame() == exact.frame(),
                "{label}: {steps} steps in {len} bytes"
            );
        }
    }

    // One byte past the room the calculator makes is not a saved proof.
    let number = index_of(&lib, "tt") as u16;
    let mut ui = ui_over(lib.clone(), &[], &[]);
    let mut bytes = two[0].bytes.clone();
    bytes.resize(Trial::saved_room() + 1, 0xa5);
    ui.plant_proof(number, bytes, false);
    open(&mut ui, "tt");
    refused(&mut ui, &[F4], "Prove", "the saved proof is damaged", None);
}
