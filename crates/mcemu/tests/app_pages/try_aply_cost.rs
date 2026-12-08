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
use crate::try_prefixes::{each_prefix, each_prefix_opened, prefixes};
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

/// Enter on the settled Try screen, to the end of the blit of the frame it draws; the model is not asked, and the caller has
/// followed the scan.
pub fn timed_aply(w: &mut Walker) -> Aplied {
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

/// Sets the frame's cursor bytes to row `at`. The model is left alone: it holds no status table in these rigs, so it would
/// refuse the rows the app's table-less list takes.
fn put_cursor(w: &mut Walker, at: usize) {
    let depth = w.list.run.depth() as u16;
    let frame = w.list.run.shell.app.label("SCR_STACK") + 16 * (depth - 1);
    w.list.run.shell.at_rest();
    w.list.run.shell.app.poke(frame + 12, &[at as u8, at as u8]);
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

/// The median, the 99th percentile and the worst over ring's sample, which the worst of (tfrlem5, step 18, row 0 of 188) is
/// under the owner's 500 ms by 97,003 T-states. Main measured 629,594, 1,783,143 and 2,893,430 (row 185 of 188 for the worst):
/// the sample has 130 steps in the list where main's had 119, and the median moves by the steps that joined it. From
/// 637,360, 1,789,739 and 2,902,533: the rig's status table moves the median by 4,836, the 99th percentile by 4,874 and the
/// worst by 4,912 (the OS's symbol table holds one more entry), the Z80 each by 418 (the row's lookup of 338 and ty_status).
/// The third key's label and the shorter copy take 4,866 from each.
const RING: [u32; 3] = [637_748, 1_790_165, 2_902_997];

/// What each Aply of the fixture's steps measured, less handlers and their acceptance, and the engine calls it made. From
/// 476,184, 397,264, 465,412, 333,476 and 369,383: the rig's status table adds 5,556, 2,018, 5,518, 952 and 3,762 (one more
/// entry in the OS's symbol table for each lookup, create and delete in the window), the Z80 adds 418 to each. The three windows
/// that end on a full draw lose 4,866 (4,746 for the third key's label, 120 for a shorter copy) and the two that end on a
/// finished proof's draw 120.
const FIXTURE: [(&str, &str, u32, u32); 5] = [
    ("tid", "ax-mp", 477_292, 11),
    ("tid", "ax-id2", 394_834, 11),
    ("tnv", "g1", 466_482, 11),
    ("tnv", "ax-id2", 334_726, 8),
    ("tid", "ax-id", 373_443, 8),
];

#[test]
#[ignore = "needs the reference ROM image"]
fn aply_costs_what_it_prints_on_the_fixture() {
    let mut taken = Vec::new();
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
            taken.push((theorem, *row, a));
        }
    }
    assert_eq!(taken.len(), FIXTURE.len());
    for ((theorem, row, a), (t, r, pin, calls)) in taken.into_iter().zip(FIXTURE) {
        assert_eq!((theorem, row), (t, r));
        within(&format!("Aply {row} on {theorem}"), a.cost, pin);
        assert_eq!(a.calls, calls, "Aply {row} on {theorem}: the engine calls");
        assert!(a.cost < LINE, "Aply {row} on {theorem} is under 500 ms");
    }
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
            }
        }
        w.list.run.shell.forget_model();
        w.list.ui.press(Key::Clear);
        w.list.log.push(Key::Clear);
        w.tap(CLEAR);
        w.list.run.run(600_000);
        assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}: CLEAR leaves");
        w.list.run.shell.at_rest();
        delete_log(w, n);
    });
    println!(
        "Aply over ring: {taken} steps applied, {past_list} not in the list (past its 200 or filtered)"
    );
    assert_eq!(
        (taken, past_list),
        (130, 21),
        "steps applied, and steps not in the list"
    );
    let mut c: Vec<u32> = costs.iter().map(|a| a.cost).collect();
    let got = figures("Aply over ring", &mut c);
    for (what, got, pin) in zip3(got, RING) {
        within(&format!("Aply over ring: the {what}"), got, pin);
    }
    let calls: Vec<u32> = costs.iter().map(|a| a.calls).collect();
    assert_eq!(
        (calls.iter().min(), calls.iter().max()),
        (Some(&8), Some(&11)),
        "the engine calls of an Aply"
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
    assert!(
        got[2] <= LINE,
        "the worst Aply passes 500 ms: {} T-states",
        got[2]
    );
}

fn zip3(got: [u32; 3], pin: [u32; 3]) -> [(&'static str, u32, u32); 3] {
    [
        ("median", got[0], pin[0]),
        ("99th percentile", got[1], pin[1]),
        ("worst", got[2], pin[2]),
    ]
}

/// The sample of the steps of ring's proofs the cost test takes, picked by the same stride.
fn sample(all: &[crate::try_prefixes::Prefix]) -> Vec<&crate::try_prefixes::Prefix> {
    let apply: Vec<usize> = (0..all.len()).filter(|&i| all[i].next.1 < 0x4000).collect();
    let stride = (apply.len() / 150).max(1);
    apply.iter().step_by(stride).map(|&i| &all[i]).collect()
}

/// The same sample with every theorem marked checked in the app's table and the model's, so that the model takes the rows
/// the app takes: each Aply on the proof's own next assertion is compared with the model, the frame it draws and the scan
/// of the goal it lands on.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn aply_frames_over_ring_s_own_proofs_with_every_theorem_checked() {
    let sweep = Sweep::shipped("ring");
    let all = prefixes(&sweep);
    let picked = sample(&all);
    let lib = lib_of(sweep.built);
    let (mut taken, mut past_list) = (0usize, 0usize);
    each_prefix_opened(
        &sweep,
        true,
        &picked,
        &crate::try_marked::opened_checked,
        &mut |w, p| {
            let n = p.close.theorem;
            let what = format!("{} step {}", p.label, p.close.step);
            plant_prefix(w, &p.close);
            w.list.ui.press(Key::F4);
            w.list.log.push(Key::F4);
            let want = w.list.shown();
            w.tap(F4);
            settled_phases_of(w, &want, &what, &|k| lib.label(k).to_string());
            let list = app_list(w);
            let model: Vec<String> = w.list.ui.candidates().into_iter().map(|c| c.0).collect();
            let labels: Vec<&str> = list.iter().map(|&a| lib.label(usize::from(a))).collect();
            assert_eq!(labels, model, "{what}: the app's list is the model's");
            match list.iter().position(|&a| a == p.next.1) {
                None => past_list += 1,
                Some(at) => {
                    put_cursor(w, at);
                    for _ in 0..at {
                        w.list.ui.press(Key::Down);
                    }
                    model_aply(w);
                    let want = w.list.shown();
                    tap_counting(&mut w.list, ENTER);
                    let frame = next_try_blit(&mut w.list);
                    crate::ui_support::same_frame(&format!("{what}: Aply"), &frame, &want);
                    follow_scan(&mut w.list, &format!("{what}: the new goal's list"));
                    taken += 1;
                }
            }
            w.list.run.shell.forget_model();
            w.list.ui.press(Key::Clear);
            w.list.log.push(Key::Clear);
            w.tap(CLEAR);
            w.list.run.run(600_000);
            assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}: CLEAR leaves");
            w.list.run.shell.at_rest();
            delete_log(w, n);
        },
    );
    println!("Aply frames over ring: {taken} steps applied, {past_list} not in the list");
    assert_eq!(
        (taken, past_list),
        (130, 21),
        "steps applied, and steps not in the list"
    );
}
