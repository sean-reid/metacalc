//! The marks in the proof screen's title, pending and settled, on sound proofs the status table marks, and the theorems
//! the kernel rejected: one whose stored proof does not read (the notice) and one whose proof reads (its view with the
//! failed mark). The error notice for a status outside the table is constructed.

use crate::built::staged;
use crate::proof_libs::{chain_with_axd, patch_reference};
use crate::proof_rig::*;
use crate::proofs::number_of;
use crate::shellrig::*;
use crate::theorem_rig::{KIND_THEOREM, lib_of};
use mcui::{Key, Status};

struct Marked {
    pending: Vec<u8>,
    settled: Vec<u8>,
}

/// The chain `k0` to `k4` with `axd` over a status table where `status` says what each theorem is, and Why on `label`.
fn marked(bytes: &[u8], status: &[Status], name: &str, label: &str) -> Marked {
    let count = crate::table::header_of(bytes).1 as usize;
    assert_eq!(status.len(), count);
    let built = staged(name, bytes, &[count]);
    let table = crate::table::of(bytes, &crate::table::values(built, status));
    let n = usize::from(number_of(bytes, label));
    let mut prover = Prover::theorem_with(built, Some((&table, status)), n);
    prover.why();
    let pending = prover.pending_frame();
    prover.settle();
    let settled = prover.w.list.shown();
    Marked { pending, settled }
}

fn chain_bytes() -> Vec<u8> {
    crate::proofs::packed(&chain_with_axd(5))
}

fn statuses(bytes: &[u8], set: &[(&str, Status)]) -> Vec<Status> {
    let count = crate::table::header_of(bytes).1 as usize;
    let mut status = vec![Status::Checked; count];
    for &(label, s) in set {
        status[usize::from(number_of(bytes, label))] = s;
    }
    status
}

#[test]
fn a_failed_and_an_unchecked_mark_is_in_the_title_pending_and_settled_and_each_differs_from_the_checked_one()
 {
    let bytes = chain_bytes();
    let mut pending = Vec::new();
    let mut settled = Vec::new();
    for (name, set) in [
        ("checked", vec![]),
        ("failed", vec![("k3", Status::Failed)]),
        ("unchecked", vec![("k3", Status::Unchecked)]),
        ("resting", vec![("k2", Status::Failed)]),
    ] {
        let status = statuses(&bytes, &set);
        let m = marked(&bytes, &status, &format!("proof-marks-{name}"), "k3");
        pending.push(m.pending);
        settled.push(m.settled);
    }
    for i in 1..4 {
        assert_ne!(
            pending[0], pending[i],
            "the pending title carries the mark {i}"
        );
        assert_ne!(
            settled[0], settled[i],
            "the settled title carries the mark {i}"
        );
    }
    assert_ne!(pending[1], pending[2]);
    assert_ne!(settled[1], settled[2]);
    assert_ne!(pending[3], pending[1]);
}

/// A theorem whose first reference was set to `to`, with its table marking it failed.
fn rejected(theorem: &str, to: &str, name: &str) -> (Vec<u8>, Vec<Status>) {
    let sound = chain_bytes();
    let to = number_of(&sound, to);
    let bytes = patch_reference(&sound, theorem, 0, to);
    let status = statuses(&bytes, &[(theorem, Status::Failed)]);
    let _ = name;
    (bytes, status)
}

#[test]
fn a_rejected_theorem_with_a_forward_reference_gets_the_does_not_verify_notice_and_clear_goes_back()
{
    let (bytes, status) = rejected("k1", "k3", "forward");
    let count = status.len();
    let built = staged("proof-rejected", &bytes, &[count]);
    let table = crate::table::of(&bytes, &crate::table::values(built, &status));
    let n = usize::from(number_of(&bytes, "k1"));
    assert_eq!(
        lib_of(built).goals(n).err(),
        Some("the proof does not verify")
    );
    let mut p = Prover::theorem_with(built, Some((&table, &status)), n);
    p.why();
    let depth = p.w.list.run.depth();
    assert!(p.settle(), "the notice is drawn");
    assert_eq!(p.w.list.run.top_kind(), KIND_NOTICE);
    assert_eq!(
        p.w.list.run.depth(),
        depth,
        "the notice replaces the proof screen"
    );
    let frame = p.w.list.run.frames().last().unwrap().clone();
    assert_eq!(
        frame[..3],
        [KIND_NOTICE, 8, 0],
        "the does not verify notice"
    );
    p.press(CLEAR, Key::Clear);
    assert_eq!(
        p.w.list.run.top_kind(),
        KIND_THEOREM,
        "CLEAR goes back to the theorem screen"
    );
}

#[test]
fn a_rejected_theorem_whose_proof_reads_shows_its_view_with_the_failed_mark() {
    let (bytes, status) = rejected("rj", "wk", "readable");
    let count = status.len();
    let built = staged("proof-readable", &bytes, &[count]);
    let table = crate::table::of(&bytes, &crate::table::values(built, &status));
    let n = usize::from(number_of(&bytes, "rj"));
    let lib = lib_of(built);
    println!("model: {:?}", lib.goals(n).err());
    assert!(lib.goals(n).is_ok(), "the model reads the proof");
    let mut p = Prover::theorem_with(built, Some((&table, &status)), n);
    p.why();
    let pending = p.pending_frame();
    p.settle();
    p.same_position("rejected");
    assert_eq!(p.w.list.run.top_kind(), KIND_PROOF);
    let sound = marked(
        &chain_bytes(),
        &statuses(&chain_bytes(), &[]),
        "proof-marks-sound",
        "rj",
    );
    assert_ne!(pending, sound.pending, "the title carries the cross");
    p.press(DOWN, Key::Down);
    p.press(CLEAR, Key::Clear);
    assert_eq!(p.w.list.run.top_kind(), KIND_THEOREM);
}

/// A status the table does not name draws the error notice with the status as its parameter.
#[test]
fn a_status_outside_the_table_draws_the_error_notice_with_it_and_clear_goes_back() {
    let (built, n) = crate::proof_refusals::fan31();
    let mut p = crate::proof_depth::held(built, n);
    p.w.list.run.shell.at_rest();
    let depth = p.w.list.run.depth();
    let app = &mut p.w.list.run.shell.app;
    let frame = app.label("SCR_STACK") + 16 * (depth as u16 - 1);
    let place = app.peek(frame + 4, 3);
    assert_eq!(place, [0, 0, 0], "the root");
    app.poke(frame + 4, &[0xFF, 0xFF, 0x7F]);
    p.w.list.run.shell.app.poke(GATE_COUNT, &[255]);
    p.w.list.run.run(3_000_000);
    assert_eq!(
        p.w.list.run.top_kind(),
        KIND_NOTICE,
        "a notice replaced the screen"
    );
    let f = p.w.list.run.frames().last().unwrap().clone();
    println!("notice frame {:02X?}", &f[..4]);
    let table = [
        9u8, 42, 38, 39, 40, 43, 44, 49, 50, 51, 32, 33, 34, 35, 36, 37, 41,
    ];
    assert_eq!(f[1], 2, "the error notice");
    assert!(
        f[2] != 0 && !table.contains(&f[2]),
        "status {:02X} is outside the table",
        f[2]
    );
    assert_eq!(p.w.list.run.depth(), depth);
}
