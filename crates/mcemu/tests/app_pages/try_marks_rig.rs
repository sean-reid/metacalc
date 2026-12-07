//! The rig of try_marks_table.rs: the theorem screen of `tsym` on either OS holding the status table a case wants, Try
//! opened on it, the candidate rows and Aply compared with the host model, and the saved proof's open read by the
//! frame's bytes.

use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::table;
use crate::theorem_rig::*;
use crate::try_aply::{built, listed, number};
use crate::try_open::plant;
use crate::try_pending::*;
use crate::try_screen::{KIND_TRY, variables};
use crate::try_use::{appvar, log_name, saved};
use mcui::{Key, Status};

pub const VAR: &str = "MCSTAT";
pub const FAILED_TEXT: &str = "the saved proof uses a theorem that failed its check";
pub const UNCHECKED: &str = "It has not been checked";
pub const FAILED: &str = "It failed its check";

pub fn lib_len() -> usize {
    lib_of(built()).len()
}

pub fn crc_of() -> [u8; 4] {
    table::header_of(built().library.as_ref().unwrap()).0
}

/// MCSTAT of this library holding `values`.
pub fn own(values: &[u8]) -> Vec<u8> {
    table::of(built().library.as_ref().unwrap(), values)
}

/// MCSTAT of this library's CRC and `count` assertions, every value `value`.
pub fn own_counted(count: usize, value: u8) -> Vec<u8> {
    table::bytes(crc_of(), count as u16, 0, &vec![value; count])
}

/// MCSTAT of another library of `count` assertions, every value `value`.
pub fn other(count: usize, value: u8) -> Vec<u8> {
    let mut crc = crc_of();
    crc[0] ^= 0xFF;
    table::bytes(crc, count as u16, 0, &vec![value; count])
}

/// This library's statuses with the labels in `unchecked` and `failed` marked so, the rest checked.
pub fn statuses(unchecked: &[&str], failed: &[&str]) -> Vec<Status> {
    let lib = lib_of(built());
    (0..lib.len())
        .map(|i| match lib.label(i) {
            l if failed.contains(&l) => Status::Failed,
            l if unchecked.contains(&l) => Status::Unchecked,
            _ => Status::Checked,
        })
        .collect()
}

/// This library's table for `status`.
pub fn own_of(status: &[Status]) -> Vec<u8> {
    own(&table::values(built(), status))
}

/// Writes `value` over the value MCSTAT holds for `label`, in RAM where the table is.
pub fn hold_as(w: &mut Walker, label: &str, value: u8) {
    hold_value(w, number(label), value);
}

/// Writes `value` over the value MCSTAT holds for assertion `i`, and asserts the table reads it back.
pub fn hold_value(w: &mut Walker, i: usize, value: u8) {
    let (at, bytes) = appvar(w, VAR).expect("the table is in RAM");
    let (byte, shift) = (10 + i / 4, 2 * (i % 4));
    let new = bytes[byte] & !(3 << shift) | value << shift;
    w.list.run.m().load_ram(at + 2 + byte as u16, &[new]);
    let (_, held) = appvar(w, VAR).expect("the table is still there");
    assert_eq!(table_value(&held, i), value, "{i} is held as {value}");
}

pub fn table_value(bytes: &[u8], i: usize) -> u8 {
    (bytes[10 + i / 4] >> (2 * (i % 4))) & 3
}

pub fn model_on(ui: &mut mcui::Ui) {
    ui.set_search(true);
    ui.set_finish(false);
    ui.set_auto(false);
    ui.set_tree(true);
    ui.set_lagging(true);
}

/// A model that knows `status`, brought to where `keys` leave it, with its list filled when Try is among them.
pub fn model_after(status: &[Status], keys: &[Key]) -> mcui::Ui {
    let mut ui = crate::shellrig::model::ui(built(), status);
    model_on(&mut ui);
    for &key in keys {
        ui.press(key);
        if key == Key::F4 {
            ui.set_filling(None);
        }
    }
    ui
}

/// The theorem screen of `tsym`: the reference OS or the stub OS holding `table` as MCSTAT if there is one, the model
/// knowing `status`, and `then` run once the table is planted and before the theorem screen opens: on the reference
/// OS the app is at its Libraries screen then, on the stub OS the Libraries screen is.
pub fn rig_after(
    real: bool,
    table: Option<&[u8]>,
    status: &[Status],
    then: &dyn Fn(&mut Walker),
) -> Walker {
    let n = number("tsym");
    let mut w = if real {
        let mut w = Walker::new(Lister::on_rom_of(built(), 0), 0, built());
        if let Some(table) = table {
            plant(&mut w, VAR, table);
            w.list.ui = crate::shellrig::model::ui(built(), status);
            w.list.status = status.to_vec();
        }
        then(&mut w);
        w.list.open_on_rom();
        w.gap = 600_000;
        w
    } else {
        let mut w = Walker::new(
            Lister::at_stage(built(), table.map(|t| (t, status)), 0),
            0,
            built(),
        );
        then(&mut w);
        assert!(w.list.key(ENTER, Key::Enter), "the list opens");
        assert_eq!(w.list.run.top_kind(), KIND_LIST);
        w.list.settle();
        w
    };
    w.mirrored = false;
    model_on(&mut w.list.ui);
    w.goto(n);
    w.open();
    w
}

/// Try opened on the app and the model, the app's scan run to its end without a comparison.
pub fn open_try(w: &mut Walker) {
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    w.tap(F4);
    for _ in 0..400 {
        if matches!(scan_state(&mut w.list), Some((_, true, _))) {
            break;
        }
        w.list.run.run(200_000);
    }
    assert!(
        matches!(scan_state(&mut w.list), Some((_, true, _))),
        "the scan ends"
    );
    w.list.run.run(300_000);
    w.list.ui.set_filling(None);
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "Try is open");
}

/// The cursor of the app and the model on the row `label`.
pub fn cursor_to_row(w: &mut Walker, label: &str) {
    let at = listed(w)
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("the list has {label}"));
    for _ in 0..40 {
        let now = usize::from(live_frame(w)[12]);
        if now == at {
            return;
        }
        let (scan, key) = if now < at {
            (DOWN, Key::Down)
        } else {
            (UP, Key::Up)
        };
        w.list.run.run(200_000);
        w.tap(scan);
        w.list.run.run(200_000);
        w.list.ui.press(key);
        w.list.log.push(key);
    }
    panic!("the cursor reaches {label}");
}

/// The rows the model marks, each with its glyph, and how many rows the list has.
pub fn marked(w: &Walker) -> (Vec<(String, char)>, usize) {
    let rows = w.list.ui.candidates();
    let marked = rows
        .iter()
        .filter_map(|r| r.2.map(|g| (r.0.clone(), g)))
        .collect();
    (marked, rows.len())
}

/// Every row of the list brought on screen in turn, the app's frame against the model's; the labels whose frame differs.
pub fn rows_that_differ(w: &mut Walker) -> Vec<String> {
    let labels = listed(w);
    assert_eq!(labels.len(), marked(w).1, "the app lists the model's rows");
    let mut differ = Vec::new();
    for label in &labels {
        cursor_to_row(w, label);
        w.list.run.run(300_000);
        let (got, want) = (w.list.run.frame(), w.list.shown());
        let got = without_unscanned_list(&mut w.list, &got);
        let want = without_unscanned_list(&mut w.list, &want);
        if got != want {
            differ.push(label.clone());
        }
    }
    differ
}

/// Aply on `label` in the app and the model, what differs between them, and with `refusal` the text the notice must
/// carry: the app's frame is then the model's and the one stated.
pub fn aply_faults(w: &mut Walker, label: &str, refusal: Option<&str>) -> Vec<String> {
    cursor_to_row(w, label);
    let depth = w.list.ui.depth();
    w.tap(ENTER);
    w.list.run.run(3_500_000);
    w.list.ui.press(Key::Enter);
    let mut faults = Vec::new();
    let model_refused = w.list.ui.depth() > depth;
    let app_refused = w.list.run.top_kind() == KIND_NOTICE;
    match refusal {
        Some(text) => {
            assert!(model_refused, "the model refuses {label}");
            let frame = w.list.run.frame();
            if !app_refused {
                faults.push(format!("Aply on `{label}` applies it"));
            } else if frame != w.list.shown() {
                faults.push(format!(
                    "Aply on `{label}` refuses with another notice than the model's"
                ));
            } else if frame != crate::shellrig::model::notice("Apply", text) {
                faults.push(format!("the notice on `{label}` is not \"{text}\""));
            }
        }
        None => {
            assert!(!model_refused, "the model applies {label}");
            if app_refused {
                faults.push(format!("Aply on `{label}` refuses it"));
            } else if w.list.run.frame() != w.list.shown() {
                faults.push(format!(
                    "the screen after Aply on `{label}` is not the model's"
                ));
            }
        }
    }
    faults
}

/// The saved proof of `tsym` whose steps apply `labels` in turn, each as the first goal's step. One step applying a
/// theorem of no hypothesis leaves no goal; a second then has none to apply to.
pub fn applied_log_of(labels: &[&str]) -> Vec<u8> {
    let mut header = crc_of().to_vec();
    header.splice(0..0, *b"MCTP\x01");
    let steps: Vec<(u8, u16)> = labels.iter().map(|l| (0x80, number(l) as u16)).collect();
    saved(&header, number("tsym"), 0xFF, &steps)
}

/// The saved proof of `tsym` whose one step applies `label`, which leaves no goal.
pub fn applied_log(label: &str) -> Vec<u8> {
    applied_log_of(&[label])
}

/// The open of Try on the saved proof that applies `label`, on `w`, a theorem screen of `tsym`, against `want`, the top
/// kind and the frame's bytes 4 and 5. Whatever the open does the log's bytes are as they were; a refusal leaves the
/// variables as they were and draws the model's notice for `FAILED_TEXT`.
pub fn replay_faults(w: &mut Walker, label: &str, want: (u8, u8, u8)) -> Vec<String> {
    replay_log_faults(w, &applied_log(label), want)
}

/// `replay_faults` for the saved proof `log`.
pub fn replay_log_faults(w: &mut Walker, log: &[u8], want: (u8, u8, u8)) -> Vec<String> {
    plant(w, &log_name(number("tsym")), log);
    let before = (want == REFUSED).then(|| variables(w));
    w.tap(F4);
    w.list.run.run(8_000_000);
    let f = live_frame(w);
    let got = (w.list.run.top_kind(), f[4], f[5]);
    let mut faults = Vec::new();
    if got != want {
        faults.push(format!("the saved proof opened as {got:?}, not {want:?}"));
    }
    let (_, held) = appvar(w, &log_name(number("tsym"))).expect("the log is kept");
    if held[..log.len()] != *log {
        faults.push("the open changed the log's bytes".to_string());
    }
    if want == REFUSED {
        if w.list.run.frame() != crate::shellrig::model::notice("Prove", FAILED_TEXT) {
            faults.push("the refusal is not the model's notice".to_string());
        }
        if Some(variables(w)) != before {
            faults.push("the refusal changed the variables".to_string());
        }
    }
    faults
}

/// The frame of an open that replays: Try on top, byte 4 the settled screen, byte 5 no notice kind.
pub const OPENED: (u8, u8, u8) = (KIND_TRY, 1, 255);
/// The frame of the Try screen's own refusal: byte 4 the notice, byte 5 the failed kind.
pub const REFUSED: (u8, u8, u8) = (KIND_TRY, 4, 16);
