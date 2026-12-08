//! The saved proofs as the calculator's variables: the state each is in, the order My proofs lists
//! them, what the 16-variable limit counts, and what Try does with a variable of the theorem's number.

mod support;

use mcedit::Trial;
use mcpack::library;
use mcui::Key::*;
use mcui::canvas::Call;
use mcui::{Installed, Statuses, Ui, VarState};
use support::kit::{aply, at, kept, pack, refused, summed, try_open};
use support::mine::{crc, flipped, head, seventeen};
use support::{LOGIC, index_of, open, press, proving_bytes, statuses, ui_over};

const FULL: &str = "Sixteen proofs are kept, delete one to start another";

/// The state `bytes` are in as the variable named for `number`.
fn state_of(ui: &mut Ui, number: u16, bytes: Vec<u8>) -> VarState {
    ui.plant_proof(number, bytes, false);
    let rows = ui.listing();
    ui.remove_proof(number);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].number, number);
    rows[0].state
}

#[test]
fn the_state_of_a_variable_at_each_edge_beside_its_neighbour() {
    use VarState::*;
    let lib = seventeen();
    let rows = library::read(&lib).unwrap();
    let total = rows.len();
    let last = (total - 1) as u16;
    let theorem = index_of(&lib, "tp3") as u16;
    let axiom = index_of(&lib, "ax-1") as u16;
    assert_eq!(
        index_of(&lib, "tp17"),
        total - 1,
        "the last assertion is a theorem"
    );
    assert!(rows[usize::from(last)].theorem && rows[usize::from(theorem)].theorem);
    assert!(!rows[usize::from(axiom)].theorem);
    let c = crc(&lib);
    let mut ui = ui_over(lib.clone(), &[], &[]);

    // The header alone: 15 bytes is not a header, 16 is.
    assert_eq!(state_of(&mut ui, theorem, head(c, theorem, 0, 15)), Foreign);
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 0, 16)),
        Sound(0)
    );

    // 96 steps are the most, and fill 304 bytes exactly.
    assert_eq!(Trial::saved_room(), 304);
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 96, 304)),
        Sound(0)
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 97, 307)),
        Damaged
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 97, 304)),
        Damaged
    );

    // One byte short of the counted steps is wrong, the counted size and one past it are not.
    assert_eq!(Trial::saved_size(5), 31);
    assert_eq!(state_of(&mut ui, theorem, head(c, theorem, 5, 30)), Damaged);
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 5, 31)),
        Sound(0)
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 5, 32)),
        Sound(0)
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 5, 100)),
        Sound(0)
    );

    // The room the calculator makes the variable at is 304; the steps need fewer bytes.
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 10, 304)),
        Sound(0)
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 10, 305)),
        Damaged
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem, 0, 400)),
        Damaged
    );

    // The version is 1.
    let mut v2 = head(c, theorem, 0, 16);
    v2[4] = 2;
    assert_eq!(state_of(&mut ui, theorem, v2), Damaged);
    let mut v0 = head(c, theorem, 0, 16);
    v0[4] = 0;
    assert_eq!(state_of(&mut ui, theorem, v0), Damaged);

    // A checksum of no library held is a library that changed, whichever byte of it differs.
    for at in 5..9 {
        let off = flipped(head(c, theorem, 0, 16), at);
        assert_eq!(state_of(&mut ui, theorem, off), Changed, "byte {at}");
    }

    // The theorem is one of the library, and the header's is the name's.
    assert_eq!(state_of(&mut ui, last, head(c, last, 0, 16)), Sound(0));
    let past = total as u16;
    assert_eq!(state_of(&mut ui, past, head(c, past, 0, 16)), Damaged);
    assert_eq!(state_of(&mut ui, axiom, head(c, axiom, 0, 16)), Damaged);
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem + 1, 0, 16)),
        Damaged
    );
    assert_eq!(
        state_of(&mut ui, theorem, head(c, theorem - 1, 0, 16)),
        Damaged
    );

    // Anything without the magic is not a saved proof.
    for at in 0..4 {
        let off = flipped(head(c, theorem, 0, 16), at);
        assert_eq!(state_of(&mut ui, theorem, off), Foreign, "letter {at}");
    }
    assert_eq!(state_of(&mut ui, theorem, Vec::new()), Foreign);

    // A library that changed wins over a length that is wrong, a short one is not read at all.
    let off = |len, steps| flipped(head(c, theorem, steps, len), 5);
    assert_eq!(state_of(&mut ui, theorem, off(17, 5)), Changed);
    assert_eq!(state_of(&mut ui, theorem, off(400, 200)), Changed);
    assert_eq!(state_of(&mut ui, theorem, off(15, 0)), Foreign);
    assert_eq!(state_of(&mut ui, theorem, head(c, theorem, 5, 17)), Damaged);
}

#[test]
fn a_variable_is_sound_against_the_library_whose_checksum_it_carries() {
    let (first, second) = (seventeen(), proving_bytes());
    assert_ne!(crc(&first), crc(&second));
    let mut ui = Ui::new(
        vec![
            Installed {
                name: "first".into(),
                bytes: first.clone(),
            },
            Installed {
                name: "second".into(),
                bytes: second.clone(),
            },
        ],
        Statuses {
            libraries: vec![statuses(&first, &[], &[]), statuses(&second, &[], &[])],
        },
    )
    .unwrap();
    let in_second = index_of(&second, "tq") as u16;
    assert!(
        library::read(&second).unwrap()[usize::from(in_second)].theorem,
        "tq is a theorem"
    );
    let against = |lib: &[u8]| head(crc(lib), in_second, 1, 19);
    assert_eq!(
        state_of(&mut ui, in_second, against(&second)),
        VarState::Sound(1)
    );
    let first_theorem = index_of(&first, "tp9") as u16;
    let bytes = head(crc(&first), first_theorem, 1, 19);
    assert_eq!(state_of(&mut ui, first_theorem, bytes), VarState::Sound(0));
    assert_ne!(
        usize::from(in_second),
        usize::from(first_theorem),
        "the two numbers differ, so the checksum picks the library"
    );
}

#[test]
fn the_listing_puts_sound_variables_first_by_number_then_the_rest_by_number() {
    let lib = seventeen();
    let c = crc(&lib);
    let (t3, t5, t9) = (
        index_of(&lib, "tp3") as u16,
        index_of(&lib, "tp5") as u16,
        index_of(&lib, "tp9") as u16,
    );
    assert!(t3 < t5 && t5 < t9);
    let low = index_of(&lib, "ax-1") as u16;
    let between = t5 + 1;
    assert!(low < t3 && t3 < between && between < t9 && between != t5);
    let mut done = head(c, t3, 2, 22);
    done[11] = 0xfe;
    let mut ui = ui_over(lib.clone(), &[], &[]);
    // Planted in an order that is neither by number nor by state.
    ui.plant_proof(0xffff, b"not a proof".to_vec(), false);
    ui.plant_proof(t9, head(c, t9, 0, 16), false);
    ui.plant_proof(low, head(c, low, 0, 16), true);
    ui.plant_proof(between, flipped(head(c, between, 1, 19), 6), false);
    ui.plant_proof(t3, done, true);
    ui.plant_proof(t5, head(c, t5, 1, 19), false);
    ui.plant_proof(0, vec![1, 2], false);
    let order: Vec<u16> = ui.variables().iter().map(|v| v.0).collect();
    assert_eq!(order, [0xffff, t9, low, between, t3, t5, 0]);

    let list = ui.listing();
    let shape: Vec<_> = list
        .iter()
        .map(|r| (r.number, r.state, r.done, r.steps, r.archived))
        .collect();
    use VarState::*;
    assert_eq!(
        shape,
        [
            (t3, Sound(0), true, Some(2), true),
            (t5, Sound(0), false, Some(1), false),
            (t9, Sound(0), false, Some(0), false),
            (0, Foreign, false, None, false),
            (low, Damaged, false, Some(0), true),
            (between, Changed, false, Some(1), false),
            (0xffff, Foreign, false, None, false),
        ]
    );
}

#[test]
fn the_libraries_row_counts_every_variable_held() {
    let lib = seventeen();
    let mut ui = ui_over(lib.clone(), &[], &[]);
    let count = |ui: &Ui| {
        ui.frame_calls()
            .1
            .into_iter()
            .find_map(|call| match call {
                Call::ListRow { left, right, .. } if left == "My proofs" => Some(right),
                _ => None,
            })
            .expect("the My proofs row is drawn")
    };
    assert_eq!(count(&ui), "0");
    ui.plant_proof(40, head(crc(&lib), 40, 0, 16), true);
    ui.plant_proof(41, b"foreign".to_vec(), false);
    ui.plant_proof(42, Vec::new(), false);
    assert_eq!(count(&ui), "3");
    for n in 50..64 {
        ui.plant_proof(n, vec![0], false);
    }
    assert_eq!(count(&ui), "17", "a link transfer can pass 16");
    assert_eq!(ui.listing().len(), 17);
    ui.remove_proof(41);
    assert_eq!(count(&ui), "16");
}

/// Begins the proof of `label` with one step.
fn begin(ui: &mut Ui, label: &str) {
    try_open(ui, label);
    assert_eq!(at(ui).steps, 0, "{label}");
    aply(ui, "a1i");
    assert_eq!(at(ui).steps, 1, "{label}");
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
}

#[test]
fn a_proof_undone_to_nothing_is_dropped_through_the_keys() {
    let mut ui = ui_over(seventeen(), &[], &[]);
    assert_eq!(ui.variables().len(), 0);
    try_open(&mut ui, "tp1");
    assert_eq!(ui.variables().len(), 0, "opening alone keeps nothing");
    aply(&mut ui, "a1i");
    assert_eq!((at(&ui).steps, ui.variables().len()), (1, 1));
    press(&mut ui, &[F4]);
    assert_eq!((at(&ui).steps, ui.variables().len()), (0, 0));
    aply(&mut ui, "a1i");
    assert_eq!(ui.variables().len(), 1);
}

#[test]
fn a_17th_proof_is_refused_when_16_variables_of_any_state_are_held() {
    let lib = seventeen();
    let mut ui = ui_over(lib.clone(), &[], &[]);
    let numbers: Vec<u16> = (1..=3)
        .map(|n| index_of(&lib, &format!("tp{n}")) as u16)
        .collect();
    for (i, &n) in numbers.iter().enumerate() {
        ui.plant_proof(n, head(crc(&lib), n, 1, 19), i == 0);
    }
    for n in 0..13u16 {
        ui.plant_proof(0xf000 + n, vec![n as u8], n % 2 == 0);
    }
    assert_eq!(ui.variables().len(), 16);
    let before: Vec<_> = ui
        .variables()
        .iter()
        .map(|&(n, b, a)| (n, b.to_vec(), a))
        .collect();
    open(&mut ui, "tp17");
    refused(&mut ui, &[F4], "Prove", FULL, None);
    let after: Vec<_> = ui
        .variables()
        .iter()
        .map(|&(n, b, a)| (n, b.to_vec(), a))
        .collect();
    assert_eq!(after, before);

    ui.remove_proof(0xf000);
    refused_not(&mut ui);
    assert_eq!(ui.variables().len(), 16, "the 16th is begun and kept");
}

/// Presses Try on the theorem screen that is open and expects the proving screen, not a notice.
fn refused_not(ui: &mut Ui) {
    ui.press_settled(F4);
    assert_eq!(at(ui).steps, 0);
    aply(ui, "a1i");
    while ui.depth() > 2 {
        ui.press_settled(Clear);
    }
}

#[test]
fn a_foreign_variable_under_the_theorems_number_is_damaged_and_no_new_proof_starts() {
    let lib = seventeen();
    let mut ui = ui_over(lib.clone(), &[], &[]);
    let number = index_of(&lib, "tp4") as u16;
    ui.plant_proof(number, b"this is not a saved proof".to_vec(), false);
    open(&mut ui, "tp4");
    refused(&mut ui, &[F4], "Prove", "the saved proof is damaged", None);
    let held = ui.variables();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].1, b"this is not a saved proof");
}

#[test]
fn a_variable_written_against_another_library_says_the_library_changed() {
    let lib = seventeen();
    let other = proving_bytes();
    let mut ui = ui_over(lib.clone(), &[], &[]);
    let number = index_of(&lib, "tp4") as u16;
    ui.plant_proof(number, head(crc(&other), number, 1, 19), false);
    open(&mut ui, "tp4");
    refused(&mut ui, &[F4], "Prove", "the library has changed", None);
    let one = index_of(&lib, "tp5") as u16;
    ui.plant_proof(one, summed(head(crc(&lib), one + 1, 0, 16)), false);
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
    open(&mut ui, "tp5");
    refused(
        &mut ui,
        &[F4],
        "Prove",
        "the saved proof is for another theorem",
        None,
    );
}

#[test]
fn try_on_an_archived_variable_asks_to_unarchive_it_and_leaves_it_alone() {
    let lib = seventeen();
    let mut donor = ui_over(lib.clone(), &[], &[]);
    begin(&mut donor, "tp2");
    let sound = kept(&donor).remove(0).bytes;
    let number = index_of(&lib, "tp2") as u16;

    for bytes in [sound.clone(), b"foreign".to_vec(), Vec::new()] {
        let mut ui = ui_over(lib.clone(), &[], &[]);
        ui.plant_proof(number, bytes.clone(), true);
        open(&mut ui, "tp2");
        let depth = ui.depth();
        refused(&mut ui, &[F4], "Prove", "Unarchive it first", None);
        assert_eq!(ui.depth(), depth, "Clear is back on the theorem");
        assert_eq!(ui.variables(), [(number, &bytes[..], true)]);
    }

    let mut ui = ui_over(lib.clone(), &[], &[]);
    ui.plant_proof(number, sound.clone(), false);
    try_open(&mut ui, "tp2");
    assert_eq!((at(&ui).steps, at(&ui).finished), (1, true));
}

#[test]
fn an_axiom_is_refused_for_being_one_before_the_archive_is_asked_about() {
    let lib = seventeen();
    let mut ui = ui_over(lib.clone(), &[], &[]);
    let axiom = index_of(&lib, "ax-1") as u16;
    ui.plant_proof(axiom, b"x".to_vec(), true);
    open(&mut ui, "ax-1");
    refused(&mut ui, &[F4], "Prove", "an axiom has no proof", None);
    assert_eq!(ui.variables(), [(axiom, &b"x"[..], true)]);
}

/// A theorem of 32 hypotheses and a conclusion: one statement more than the calculator holds.
fn too_large() -> String {
    let hyps: String = (1..=32).map(|n| format!("big.{n} $e |- ph $.\n")).collect();
    format!("bigax $a |- ph $.\n${{\n{hyps}big $p |- ph $= wph bigax $.\n$}}\n")
}

#[test]
fn an_archived_variable_under_a_syntax_statement_or_a_statement_too_large_gets_that_notice() {
    let syntax = proving_bytes();
    let large = pack(&format!("{LOGIC}{}", too_large()));
    let cases = [
        (syntax, "wtwice", "it proves a syntax statement"),
        (large, "big", "its statement is too large"),
    ];
    for (lib, label, text) in cases {
        let number = index_of(&lib, label) as u16;
        let mut ui = ui_over(lib, &[], &[]);
        ui.plant_proof(number, b"x".to_vec(), true);
        open(&mut ui, label);
        refused(&mut ui, &[F4], "Prove", text, None);
        assert_eq!(ui.variables(), [(number, &b"x"[..], true)], "{label}");
    }
}
