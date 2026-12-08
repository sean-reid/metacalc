//! The rig of Del on the My proofs screen through the real shell: the app on the screen over some saved proofs, a key at a
//! time with the frame and depth compared with the model's, and the entries of ts_delete and of the OS's delete counted while
//! the key runs.

use crate::app::TRY_PAGE;
use crate::keys::Probe;
use crate::myp_open::Var;
use crate::myp_shots_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::{Key, State};

const OP1: u16 = 0x8478;

/// The labels of the Try page whose entry is a delete: ts_delete, and ts_far_delete, the page's only way to the entry page's
/// ts_os_delete, which makes the OS's _DelVarArc call. Try's own delete of its workspace goes the same way, so an entry of the
/// second counts when OP1 names a proof (MP and four digits) and not MCWORK.
pub const DELETES: [&str; 2] = ["ts_delete", "ts_far_delete"];

/// The app on the My proofs screen over `vars`, the cursor on the first row.
pub fn on_proofs(real: bool, vars: &[Var]) -> Walker {
    let mut w = start_on(real);
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(DOWN);
    w.list.ui.press(Key::Down);
    quiet(&mut w);
    for var in vars {
        put(&mut w, var);
    }
    key(&mut w, F1, Key::F1);
    assert!(matches!(w.list.ui.state(), State::MyProofs { .. }));
    assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS);
    w
}

/// Runs until the frame has not changed for four stretches, then tells the model the scan is done.
pub fn quiet(w: &mut Walker) {
    let (mut last, mut same) = (w.list.run.frame(), 0);
    for _ in 0..400 {
        w.list.run.run(600_000);
        let now = w.list.run.frame();
        same = if now == last { same + 1 } else { 0 };
        last = now;
        if same == 4 {
            break;
        }
    }
    assert_eq!(same, 4, "the screen never settled");
    if let Some((_, true, _)) = crate::try_pending::scan_state(&mut w.list) {
        w.list.ui.set_filling(None);
    }
}

/// Runs the app on for 300,000 T-states, counting the entries of `DELETES`: each is a stretch's end at the next entry of
/// either, which `run_to_either` finds whichever comes first.
fn run_counting_deletes(w: &mut Walker, hits: &mut [usize; 2]) {
    let at = DELETES.map(|l| w.list.run.shell.app.label(l));
    let m = w.list.run.m();
    let start = m.clock();
    loop {
        let left = 300_000u32.saturating_sub(m.clock().wrapping_sub(start));
        if left == 0 {
            break;
        }
        match m.run_to_either(TRY_PAGE, at[0], at[1], left) {
            mcemu::ReachedEither::First => hits[0] += 1,
            mcemu::ReachedEither::Second => {
                let name = m.read_ram(OP1, 3);
                hits[1] += usize::from(name[1..] == *b"MP");
            }
            _ => {}
        }
    }
}

/// `scans` on the app, the last giving `k` on the model when there is one, the frame then the model's. Returns how many
/// blits the keys drew and how many times the app entered ts_delete and the OS's delete while they ran on.
pub fn scans_watching(w: &mut Walker, scans: &[u8], k: Option<Key>, at: &str) -> (u16, [usize; 2]) {
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    let (blits, mut hits) = (w.list.run.blits(), [0; 2]);
    let (last, modifiers) = scans.split_last().expect("a scan");
    for &scan in modifiers {
        let keys = w.list.run.scr_keys();
        w.list.run.press(scan);
        w.list.run.run(120_000);
        w.list.run.release(scan);
        w.list.run.run(480_000);
        assert_eq!(w.list.run.scr_keys(), keys, "{at}: {scan:02X} is no key");
    }
    match k {
        Some(k) => {
            w.tap(*last);
            w.list.ui.press(k);
            w.list.log.push(k);
        }
        None => {
            w.list.run.press(*last);
            w.list.run.run(120_000);
            w.list.run.release(*last);
            w.list.run.run(480_000);
        }
    }
    for _ in 0..4 {
        run_counting_deletes(w, &mut hits);
    }
    quiet(w);
    same_frame(
        &format!("{at}: after {last:02X}"),
        &w.list.run.frame(),
        &w.list.shown(),
    );
    assert_eq!(
        w.list.run.depth(),
        w.list.ui.depth(),
        "{at}: after {last:02X}: depth"
    );
    (w.list.run.blits() - blits, hits)
}

/// `scans_watching` for one of `crate::keys::PROBES`.
pub fn probe_watching(w: &mut Walker, probe: &Probe, at: &str) -> (u16, [usize; 2]) {
    scans_watching(
        w,
        probe.scans,
        probe.model,
        &format!("{at}, {}", probe.name),
    )
}

pub fn key_watching(w: &mut Walker, scan: u8, k: Key) -> (u16, [usize; 2]) {
    scans_watching(w, &[scan], Some(k), "")
}

pub fn key(w: &mut Walker, scan: u8, k: Key) -> u16 {
    key_watching(w, scan, k).0
}
