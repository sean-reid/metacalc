//! A saved proof of two steps, `tid` then `tnv`, under this library's table: the open is refused when the second step's
//! theorem is failed, which a scan that read only the first step would miss, and is not refused when it is unchecked.
//! The second step has no goal to apply to, so the proof that is not refused ends on the damaged notice. Each body runs
//! on the stub OS and, ignored, on the reference OS.

use crate::shellrig::model;
use crate::try_aply::number;
use crate::try_marks_kept::{Kept, rig_kept};
use crate::try_marks_rig::*;
use crate::try_screen::KIND_TRY;

/// The frame of an open the scan lets through whose replay then fails at the second step: the screen's own notice,
/// byte 4 is 4 and byte 5 its text, TYT_DAMAGED, the fifth of screen_try.inc's texts after axiom, large, syntax and
/// memory. The model gets there the same way: `tid` closes the goal, `Trial::open_with` cannot replay `tnv` on it and
/// `Editor::start` answers "the saved proof is damaged", so the proof store keeps the saved proof as it was.
const DAMAGED: (u8, u8, u8) = (KIND_TRY, 4, 4);
const DAMAGED_TEXT: &str = "the saved proof is damaged";

fn two_steps(real: bool, tnv: u8, want: (u8, u8, u8)) {
    let (unchecked, failed): (&[&str], &[&str]) = match tnv {
        0 => (&["tnv"], &[]),
        _ => (&[], &["tnv"]),
    };
    let status = statuses(unchecked, failed);
    let t = own_of(&status);
    assert_eq!(
        table_value(&t, number("tnv")),
        tnv,
        "the table holds tnv as {tnv}"
    );
    let mut w = rig_kept(real, Some(&t), &status, Kept::Ram);
    let log = applied_log_of(&["tid", "tnv"]);
    let faults = replay_log_faults(&mut w, &log, want);
    println!("tnv held as {tnv}: {faults:?}");
    if want == DAMAGED {
        assert_eq!(
            w.list.run.frame(),
            model::notice("Prove", DAMAGED_TEXT),
            "tnv held as {tnv}: the notice is the model's"
        );
    }
    assert!(faults.is_empty(), "tnv held as {tnv}: {faults:?}");
}

fn second_step_failed(real: bool) {
    two_steps(real, 2, REFUSED);
}

fn second_step_unchecked(real: bool) {
    two_steps(real, 0, DAMAGED);
}

crate::try_aply::both! {
    second_failed_stub, second_failed_real, second_step_failed;
    second_unchecked_stub, second_unchecked_real, second_step_unchecked;
}
