//! A proof fetched from the scripted calculator goes into mcexport, with nothing faked between:
//! the bytes are the ones a trial saves, the file is the one the fetch writes, and the statement
//! is the one mcexport checks.

mod common;
#[path = "../../mcexport/tests/rig/mod.rs"]
mod rig;

use common::{Calc, TempDir, Var, fetch};
use mcexport::{OK, PROOF};
use mcsend::fetch::Selection;
use rig::{A1I, A1I_STEPS, Rig, SRC, go};

#[test]
fn a_fetched_proof_exports_to_its_statement_from_ram_and_from_the_archive() {
    let rig = Rig::new(SRC);
    let saved = rig.saved("a1i", &A1I_STEPS);
    let name = format!("MP{:04X}", rig.number("a1i"));
    for archived in [false, true] {
        let dir = TempDir::new();
        let cfg = Calc::with_vars(vec![Var::appvar(&name, archived, &saved)]);
        let o = fetch(cfg, &Selection::One(name.clone()), dir.path(), false);
        o.result.unwrap();
        let file = dir.path().join(format!("{name}.8xv"));
        let held = mc8xv::parse(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            (held.archived, held.data.as_slice()),
            (archived, &saved[..])
        );
        let ran = go(&rig, &file, &[]);
        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err.as_str()),
            (OK, A1I, "")
        );
    }
}

#[test]
fn the_same_bytes_under_another_theorems_number_are_refused_for_their_name() {
    let rig = Rig::new(SRC);
    let saved = rig.saved("a1i", &A1I_STEPS);
    let (right, other) = (rig.number("a1i"), rig.number("id"));
    assert_ne!(right, other);
    let name = format!("MP{other:04X}");
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![Var::appvar(&name, false, &saved)]);
    fetch(cfg, &Selection::One(name.clone()), dir.path(), false)
        .result
        .unwrap();
    let ran = go(&rig, &dir.path().join(format!("{name}.8xv")), &[]);
    assert_eq!(
        (ran.code, ran.out.as_str(), ran.err.as_str()),
        (
            PROOF,
            "",
            format!(
                "the AppVar is named {name} but the proof in it is for a1i, theorem {right:04X}\n"
            )
            .as_str()
        )
    );
}
