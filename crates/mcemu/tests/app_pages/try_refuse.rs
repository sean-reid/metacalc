//! A saved proof that applies a theorem the status table marks failed is refused at the open of Try with the model's
//! notice, before any step replays, and leaves the AppVar's bytes as they were; a theorem that is unchecked, checked
//! or checked over something unchecked does not refuse. Each body runs on the stub OS and, ignored, on the reference
//! OS.
//!
//! The library has two theorems with a proof the kernel rejects, `bad` and `bad2`, so the model refuses a proof that
//! applies one at the restore. A twin of the library whose proofs of the two are sound stands for the model where the
//! rules differ (see `opened_over`).

use crate::app::Built;
use crate::list_kind_rig::{count, table_of};
use crate::list_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::{PHASE, settled_phases_of};
use crate::try_screen::*;
use crate::try_use::*;
use mcui::{Key, RestoreError, SavedProof};

const FAILED_TEXT: &str = "the saved proof uses a theorem that failed its check";
const UNCHECKED: u8 = 0;
const CHECKED: u8 = 1;
const FAILED: u8 = 2;
const RESTING: u8 = 3;

fn source(sound: bool) -> Vec<u8> {
    let (bad, bad2) = if sound {
        ("wch ax-id", "wph wps ax-id2")
    } else {
        ("wch wch ax-id2", "wph wph ax-id2")
    };
    let mut src = String::new();
    src += "ax-id $a |- ( ph -> ph ) $.\n";
    src += "ax-id2 $a |- ( ph -> ( ps -> ps ) ) $.\n";
    src += "${ rule.1 $e |- ( ph -> ps ) $. rule $a |- ps $. $}\n";
    src += "good $p |- ( ch -> ch ) $= wch ax-id $.\n";
    src += &format!("bad $p |- ( ch -> ch ) $= {bad} $.\n");
    src += &format!("bad2 $p |- ( ph -> ( ps -> ps ) ) $= {bad2} $.\n");
    src += "${ tw.1 $e |- ( ph -> ps ) $. tw $p |- ps $= wph wps tw.1 rule $. $}\n";
    src += "${ host.1 $e |- ( ch -> ch ) $. host $p |- ( ch -> ch ) $= host.1 $. $}\n";
    crate::fixture::custom(&src)
}

/// The app with the library whose `bad` and `bad2` the kernel rejects.
fn rejecting() -> &'static Built {
    static BUILT: std::sync::OnceLock<&'static Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| crate::built::around("try-refuse", &source(false)))
}

/// The same library with sound proofs of `bad` and `bad2`, which the model reads where the calculator's rule and its
/// own differ.
fn sound() -> &'static Built {
    static BUILT: std::sync::OnceLock<&'static Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| crate::built::around("try-refuse-sound", &source(true)))
}

fn number_in(built: &Built, label: &str) -> usize {
    let lib = lib_of(built);
    (0..lib.len())
        .find(|&i| lib.label(i) == label)
        .unwrap_or_else(|| panic!("the library has no {label}"))
}

/// The log of `host` for `built`: its header holds that library's checksum.
fn log_for(built: &Built, steps: &[(u8, u16)]) -> Vec<u8> {
    let mut h = lib_of(built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    saved(&h, number_in(built, "host"), 0xFF, steps)
}

/// The steps that apply `labels` in turn, each to the goal the one before left.
fn applying(labels: &[&str]) -> Vec<(u8, u16)> {
    labels
        .iter()
        .enumerate()
        .map(|(i, l)| (0x80 | i as u8, number_in(rejecting(), l) as u16))
        .collect()
}

/// The theorem screen of `host` on the app over `rejecting()`, whose status table holds `marks`, and the model over
/// `model`.
///
/// The calculator refuses a proof for a theorem its status table marks failed; the model refuses one the library's
/// own record says the kernel rejected at export, whatever a check has marked. With `model` = `rejecting()` the two
/// agree. With `sound()` the model reads a library that rejects nothing, which is the model a calculator that no check
/// has visited is compared with: this is the one place the rig skips the model's rule.
fn opened_over(real: bool, model: &'static Built, marks: &[(&str, u8)]) -> Walker {
    let built = rejecting();
    let mut list = if real {
        Lister::on_rom_of(built, 0)
    } else {
        Lister::at_stage(built, None, 0)
    };
    list.ui = crate::shellrig::model::ui(model, &[]);
    if real {
        list.open_on_rom();
    } else {
        assert!(list.key(ENTER, Key::Enter));
        list.settle();
    }
    let mut w = Walker::new(list, 0, built);
    if real {
        w.gap = 600_000;
    }
    w.mirrored = false;
    crate::theorem_rig::calculator_model(&mut w.list.ui);
    w.goto(number_in(built, "host"));
    w.open();
    if appvar(&mut w, "MCSTAT").is_none() {
        let table = table_of(built, &vec![mcui::Status::Unchecked; count(built)]);
        plant(&mut w, "MCSTAT", &table);
    }
    let (data, table) = appvar(&mut w, "MCSTAT").expect("the status table");
    assert!(table.len() > 10, "a table of assertions");
    for &(label, value) in marks {
        let n = number_in(built, label);
        let (at, shift) = (data + 2 + 10 + (n / 4) as u16, 2 * (n % 4));
        let byte = w.list.run.m().read_ram(at, 1)[0];
        w.list
            .run
            .m()
            .load_ram(at, &[byte & !(3 << shift) | (value << shift)]);
    }
    w
}

/// Try on a log applying `labels` with `marks` in the table: the calculator refuses with the model's notice and
/// leaves the AppVar as it was. `model_refuses` says whether the model refuses the same log, which it does for a
/// theorem the kernel rejected; where it does not, it holds the log and opens it.
fn refuses(real: bool, labels: &[&str], marks: &[(&str, u8)], model_refuses: bool) {
    let bytes = log_for(rejecting(), &applying(labels));
    let mut w = opened_over(
        real,
        if model_refuses { rejecting() } else { sound() },
        marks,
    );
    let theirs = SavedProof {
        library: 0,
        bytes: log_for(
            if model_refuses { rejecting() } else { sound() },
            &applying(labels),
        ),
    };
    let model = w.list.ui.restore_proof(theirs);
    if model_refuses {
        assert_eq!(
            model,
            Err(RestoreError::Unreadable(FAILED_TEXT)),
            "{labels:?}"
        );
    } else {
        assert_eq!(model, Ok(()), "the model opens {labels:?}");
    }
    let n = number_in(rejecting(), "host");
    plant(&mut w, &log_name(n), &bytes);
    refused_in(w, n, &bytes, FAILED_TEXT);
}

/// Try on a log applying `labels` with `marks` in the table opens and ends on the frame of the model over `model`, whose
/// candidate list is left out of the comparison: the model knows no statuses while the table holds `marks`, so the rows'
/// marks differ.
fn opens(real: bool, model: &'static Built, steps: &[(u8, u16)], marks: &[(&str, u8)]) {
    crate::try_pending::leave_the_list_uncompared(true);
    let mut w = opened_over(real, model, marks);
    let n = number_in(rejecting(), "host");
    let (theirs, ours) = (log_for(model, steps), log_for(rejecting(), steps));
    plant(&mut w, &log_name(n), &ours);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: theirs,
        })
        .expect("the model takes the log");
    let before = variables(&mut w);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let lib = lib_of(rejecting());
    let (frames, _) = settled_phases_of(&mut w, &want, "the open", &|n| lib.label(n).to_string());
    assert!(frames.len() >= 2, "a replay: the pending frame comes first");
    assert_eq!(w.frame()[PHASE], 1, "settled");
    let (_, held) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(held[..9], ours[..9], "the open leaves the header");
    assert_eq!(
        held[16..ours.len()],
        ours[16..],
        "the open leaves the steps"
    );
    assert!(w.key(CLEAR, Key::Clear));
    if steps.is_empty() {
        assert!(appvar(&mut w, &log_name(n)).is_none(), "no step, no AppVar");
    } else {
        same_vars("opened and left", &variables(&mut w), &before);
    }
    crate::try_pending::leave_the_list_uncompared(false);
}

fn a_proof_applying_a_failed_theorem_is_refused(real: bool) {
    refuses(real, &["bad"], &[("bad", FAILED)], true);
    refuses(
        real,
        &["tw", "bad2"],
        &[("tw", CHECKED), ("bad2", FAILED)],
        true,
    );
    refuses(
        real,
        &["tw", "bad2"],
        &[("tw", FAILED), ("bad2", CHECKED)],
        true,
    );
    refuses(real, &["good"], &[("good", FAILED)], false);
}

#[test]
fn refused_stub() {
    a_proof_applying_a_failed_theorem_is_refused(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn refused_real() {
    a_proof_applying_a_failed_theorem_is_refused(true);
}

fn a_proof_with_no_failed_theorem_opens(real: bool) {
    let all = [
        ("good", FAILED),
        ("bad", FAILED),
        ("bad2", FAILED),
        ("tw", FAILED),
    ];
    for value in [UNCHECKED, CHECKED, RESTING] {
        let marks = [("bad", value)];
        opens(real, sound(), &applying(&["bad"]), &marks);
    }
    opens(
        real,
        sound(),
        &applying(&["tw", "bad2"]),
        &[("tw", CHECKED), ("bad2", UNCHECKED)],
    );
    opens(
        real,
        rejecting(),
        &applying(&["good"]),
        &[("bad", FAILED), ("bad2", FAILED)],
    );
    opens(real, rejecting(), &[(0x80, 0x4000)], &all);
    opens(real, rejecting(), &[], &all);
}

#[test]
fn opens_stub() {
    a_proof_with_no_failed_theorem_opens(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn opens_real() {
    a_proof_with_no_failed_theorem_opens(true);
}
