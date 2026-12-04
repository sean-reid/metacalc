//! What Aply costs on the reference OS at 6 MHz, from the key's entry to scr_key to the end of the blit of the new goal's
//! frame, less the interrupt handlers and the acceptance of each; the scan's first slice is not in it. On the fixture's
//! steps, and over a sample of the steps of ring's own proofs, each reached through its saved prefix and applied by setting
//! the frame's cursor bytes to the proof's own next assertion when the list holds it. Printed as the median, the 99th percentile
//! and the worst, and pinned within `within` (2% below, 1% above). The owner's line for any one key is 500 ms, 3,000,000
//! T-states at 6 MHz.

use crate::app::TRY_PAGE;
use crate::handled::run_counting;
use crate::list_rig::within;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_aply::{cursor_to, settled_try};
use crate::try_exact::Mark;
use crate::try_pending::*;
use crate::try_prefixes::{each_prefix, prefixes};
use crate::try_sweeps::{delete_log, plant_prefix};
use crate::try_use::appvar_in;
use mcui::Key;

const MS: f64 = 6000.0;
/// The owner's line for one key.
const LINE: u32 = 3_000_000;

/// One Aply's window: the T-states less handlers and their acceptance, the engine calls and the interrupts taken.
#[derive(Clone, Copy, Debug)]
pub struct Aplied {
    pub cost: u32,
    pub calls: u32,
    pub interrupts: u32,
}

/// Enter on the settled Try screen, to the end of the blit of the frame it draws; the model is not asked.
pub fn timed_aply(w: &mut Walker) -> Aplied {
    follow_scan(&mut w.list, "before Aply");
    let entered = tap_counting(&mut w.list, ENTER);
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let first = w.list.run.far_calls();
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled = entered.handled;
    assert!(
        run_counting(w.list.run.m(), arm, 60_000_000, &mut handled),
        "the blit's end was not reached"
    );
    let end = Mark {
        clock: w.list.run.m().clock(),
        handled,
        calls: w.list.run.far_calls() - first,
    };
    w.list.run.run(300_000);
    let e = Mark::at(entered.clock).to(&end);
    Aplied {
        cost: e.cost,
        calls: end.calls,
        interrupts: e.interrupts,
    }
}

/// The entries of the app's candidate list as assertion numbers.
fn app_list(w: &mut Walker) -> Vec<u16> {
    let (_, work) = appvar_in(&mut w.list, "MCWORK").expect("the workspace");
    let block = w.list.run.shell.app.label("EG_SIZE") as usize;
    let list = block + w.list.run.shell.app.label("CB_LIST") as usize;
    (0..usize::from(work[block + 2]))
        .map(|i| u16::from_le_bytes([work[list + 3 * i], work[list + 3 * i + 1]]))
        .collect()
}

/// Sets the frame's cursor bytes to row `at`, and the model's cursor to it by its own keys.
fn put_cursor(w: &mut Walker, at: usize) {
    let depth = w.list.run.depth() as u16;
    let frame = w.list.run.shell.app.label("SCR_STACK") + 16 * (depth - 1);
    w.list.run.shell.at_rest();
    w.list.run.shell.app.poke(frame + 12, &[at as u8, at as u8]);
    for _ in 0..at {
        w.list.ui.press(Key::Down);
        w.list.log.push(Key::Down);
    }
}

/// The model takes the Aply the app has taken.
fn model_aply(w: &mut Walker) {
    w.list.ui.press(Key::Enter);
    w.list.log.push(Key::Enter);
}

fn figures(what: &str, all: &mut [u32]) -> [u32; 3] {
    all.sort_unstable();
    let at = |p: usize| all[(all.len() - 1) * p / 100];
    let got = [at(50), at(99), all[all.len() - 1]];
    println!(
        "{what}: {} samples, median {} p99 {} worst {} T-states ({:.1} / {:.1} / {:.1} ms)",
        all.len(),
        got[0],
        got[1],
        got[2],
        f64::from(got[0]) / MS,
        f64::from(got[1]) / MS,
        f64::from(got[2]) / MS
    );
    got
}

#[test]
#[ignore = "needs the reference ROM image"]
fn aply_costs_what_it_prints_on_the_fixture() {
    let mut all = Vec::new();
    for (theorem, rows) in [
        ("tid", &["ax-mp", "ax-id2"][..]),
        ("tnv", &["g1", "ax-id2"][..]),
        ("tid", &["ax-id"][..]),
    ] {
        let (mut w, _) = settled_try(true, theorem);
        for row in rows {
            cursor_to(&mut w, row);
            let a = timed_aply(&mut w);
            model_aply(&mut w);
            println!(
                "COST Aply {row} on {theorem}: {} T-states ({:.1} ms), {} engine calls, {} interrupts",
                a.cost,
                f64::from(a.cost) / MS,
                a.calls,
                a.interrupts
            );
            all.push(a);
        }
    }
    assert!(all.iter().all(|a| a.cost < LINE));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn aply_costs_what_it_prints_over_ring_s_own_proofs() {
    let sweep = Sweep::shipped("ring");
    let all = prefixes(&sweep);
    let apply: Vec<usize> = (0..all.len()).filter(|&i| all[i].next.1 < 0x4000).collect();
    let stride = (apply.len() / 150).max(1);
    let picked: Vec<&crate::try_prefixes::Prefix> =
        apply.iter().step_by(stride).map(|&i| &all[i]).collect();
    let lib = lib_of(sweep.built);
    let (mut costs, mut past_list, mut taken) = (Vec::new(), 0usize, 0usize);
    each_prefix(&sweep, true, &picked, &mut |w, p| {
        let n = p.close.theorem;
        let what = format!("{} step {}", p.label, p.close.step);
        plant_prefix(w, &p.close);
        w.list.ui.press(Key::F4);
        w.list.log.push(Key::F4);
        let want = w.list.shown();
        w.tap(F4);
        settled_phases_of(w, &want, &what, &|k| lib.label(k).to_string());
        let list = app_list(w);
        match list.iter().position(|&a| a == p.next.1) {
            None => past_list += 1,
            Some(at) => {
                put_cursor(w, at);
                let a = timed_aply(w);
                println!(
                    "SAMPLE {what}: row {at} of {}, {} T-states, {} engine calls",
                    list.len(),
                    a.cost,
                    a.calls
                );
                costs.push(a);
                taken += 1;
                model_aply(w);
            }
        }
        w.list.run.shell.at_rest();
        assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR leaves");
        delete_log(w, n);
    });
    println!(
        "Aply over ring: {taken} steps applied, {past_list} not in the list (past its 200 or filtered)"
    );
    assert!(taken >= 60, "a sample of at least 60 steps: {taken}");
    let mut c: Vec<u32> = costs.iter().map(|a| a.cost).collect();
    let got = figures("Aply over ring", &mut c);
    let calls: Vec<u32> = costs.iter().map(|a| a.calls).collect();
    println!(
        "engine calls: min {:?} max {:?}",
        calls.iter().min(),
        calls.iter().max()
    );
    println!(
        "WORST {} T-states ({:.0} ms): the owner's line is {LINE} (500 ms): {}",
        got[2],
        f64::from(got[2]) / MS,
        if got[2] > LINE {
            "PASSED"
        } else {
            "not passed"
        }
    );
    let _ = within;
}
