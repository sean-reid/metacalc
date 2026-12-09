//! What the Try screen's finish costs on the reference OS at 6 MHz, each window less the interrupt handlers and the
//! acceptance of each: a ring theorem's last step by Enter from the key's entry to scr_key to the end of the blit of the
//! finished frame, the key's own window to the first blit, and every idle call of the pending finish from its entry to its
//! return. The short finish of the fixture's nv is the same window with no pending frame.
//! Over ring: 45 finishes in three shards, the recheck of two proofs that bind nothing, and the reopen of a closed proof.

use crate::handled::{Handled, run_counting};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_exact::{Exact, Mark, start_counting};
use crate::try_finish::{FINISHING, at_last, at_last_of};
use crate::try_open::header;
use crate::try_pending::*;
use crate::try_proofs::*;
use crate::try_scan_cost::{mark, through_call};
use crate::try_screen::*;
use crate::try_use::ram_pages;
use crate::try_use::{FRAME_GOAL, built, number, saved};
use mcui::Key;

/// The most one idle call of a pending finish may cost: 300 ms at 6 MHz.
const SLICE_LINE: u32 = 1_800_000;
/// The most a long finish may cost from the key to the end of the finished frame's blit: 10 s at 6 MHz.
const WHOLE_LINE: u32 = 60_000_000;

/// What one Enter that ends a proof cost.
struct Finish {
    key: Exact,
    slices: Vec<Exact>,
    whole: Exact,
}

impl Finish {
    fn dearest(&self) -> Option<(usize, Exact)> {
        self.slices
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.cost)
            .map(|(at, s)| (at, *s))
    }
}

fn finish_costs(w: &mut Walker, what: &str) -> Finish {
    follow_scan(&mut w.list, "before the last step");
    let before = w.list.shown();
    w.list.ui.press(Key::Enter);
    w.list.log.push(Key::Enter);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap_counting(&mut w.list, ENTER);
    let first = start_counting(w);
    let (arm, idle) = {
        let app = &w.list.run.shell.app;
        (app.label("app_arm"), app.label("try_idle_far"))
    };
    let redraw = w.list.run.shell.app.label("SCR_REDRAW") as u8;
    let at = |w: &mut Walker, handled: Handled| Mark {
        clock: w.list.run.m().clock(),
        handled,
        calls: w.list.run.far_calls() - first,
    };
    let entry = Mark::at(entered.clock);
    let mut handled = entered.handled;
    assert!(
        run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
        "{what}: the key's frame was not drawn"
    );
    let mut blit = at(w, handled);
    let key = entry.to(&blit);
    let mut slices = Vec::new();
    for _ in 0..2_000 {
        if live_frame_of(&mut w.list)[PHASE] == SETTLED {
            let whole = entry.to(&blit);
            w.list.run.run(300_000);
            return Finish { key, slices, whole };
        }
        assert!(
            run_counting(w.list.run.m(), idle, 40_000_000, &mut handled),
            "{what}: no idle call came"
        );
        let from = mark(&mut w.list, handled);
        assert_eq!(
            live_frame_of(&mut w.list)[PHASE],
            FINISHING,
            "{what}: the idle call is the finish's"
        );
        let sp = w.list.run.m().regs().sp;
        let back = ram_pages(w.list.run.m(), sp, 2);
        assert!(
            through_call(
                w.list.run.m(),
                u16::from_le_bytes([back[0], back[1]]),
                &mut handled
            ),
            "{what}: the idle call did not return"
        );
        let returned = mark(&mut w.list, handled);
        slices.push(from.to(&returned));
        if (w.list.run.m().regs().af >> 8) as u8 == redraw {
            assert!(
                run_counting(w.list.run.m(), arm, 40_000_000, &mut handled),
                "{what}: the frame was not drawn"
            );
            blit = at(w, handled);
        }
    }
    panic!("{what}: the finish never settled");
}

fn report(name: &str, f: &Finish) {
    let total: u32 = f.slices.iter().map(|s| s.cost).sum();
    let dearest = f.dearest().map_or(0, |(_, s)| s.cost);
    println!(
        "FINISH {name}: key to the first blit {} T-states ({} calls), {} idle calls summing {total}, dearest idle call {dearest}, whole {} T-states with the handlers ({} less them)",
        f.key.cost,
        f.key.calls,
        f.slices.len(),
        f.whole.whole,
        f.whole.cost
    );
}

/// The ring theorem `name`'s last step by Enter: its figures, printed, and held to `pins`: the key's window, the dearest
/// idle call and the whole finish.
fn long_finish(name: &str, pins: [u32; 3]) {
    let (mut w, ..) = at_last(true, name);
    let f = finish_costs(&mut w, name);
    report(name, &f);
    let (_, slice) = f.dearest().expect("an idle call of the pending finish");
    assert!(
        slice.cost <= SLICE_LINE,
        "{name}: an idle call of {} T-states passes 300 ms",
        slice.cost
    );
    assert!(f.whole.cost <= WHOLE_LINE, "{name}: the finish passes 10 s");
    within(&format!("{name}: the key's window"), f.key.cost, pins[0]);
    within(
        &format!("{name}: the dearest idle call"),
        slice.cost,
        pins[1],
    );
    within(&format!("{name}: the whole finish"), f.whole.cost, pins[2]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn grpinva_finish_costs_what_it_prints() {
    long_finish("grpinva", [877_018, 621_572, 12_282_564]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn solin_finish_costs_what_it_prints() {
    long_finish("solin", [808_499, 378_190, 47_085_814]);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_short_finish_of_nv_costs_what_it_prints() {
    let n = number("nv");
    let mut w = opened(built(), true, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::cursor_to(&mut w, "ax-id2");
    let f = finish_costs(&mut w, "nv");
    report("nv", &f);
    assert!(
        f.slices.is_empty(),
        "no pending frame: the key's frame is the finished one"
    );
    within("nv: the key's window", f.key.cost, 411_536);
}

/// The labels of ring's binding finishes taken from the host's ranking by the cost of the work (the unbound walk, the
/// walks, the assigns and the recheck): every 12th rank, the median, the 99th percentile and the three dearest, cheapest
/// first. A shard takes every third.
const SAMPLE: [&str; 45] = [
    "tru",
    "pw0",
    "ssun1",
    "trin",
    "ssdif0",
    "dfun2",
    "nnlim",
    "ssequn1",
    "erref",
    "eldif",
    "iftrue",
    "difeq2",
    "difin0ss",
    "elrabi",
    "ssconb",
    "exel",
    "reldom",
    "xpsspw",
    "opabbid",
    "ax12v2",
    "f1dom3g",
    "mpteq12dva",
    "trom",
    "iunss",
    "dffun6",
    "fr0",
    "po0",
    "elidinxp",
    "dfsb",
    "xpeq2",
    "funssres",
    "breng",
    "isgrp",
    "peano2nn",
    "nfco",
    "funco",
    "frirr",
    "dffun6f",
    "frrlem2",
    "ismnddef",
    "tfrlem9a",
    "rdgseg",
    "isrng",
    "sbth",
    "solin",
];

/// The finishes of the sample's labels that fall to `shard`, each from the key to the end of the finished frame's blit:
/// printed and held to the ceilings of the design, then the median, the 99th percentile and the worst of the whole
/// finish held to `pins`.
fn sample_shard(shard: usize, pins: [u32; 3]) {
    let sweep = Sweep::shipped("ring");
    let all = plans(&sweep, 0..sweep.len());
    let mine: Vec<&str> = SAMPLE
        .iter()
        .enumerate()
        .filter(|(at, _)| at % 3 == shard)
        .map(|(_, label)| *label)
        .collect();
    assert_eq!(mine.len(), 15, "the shard's labels");
    let mut wholes: Vec<(u32, &str)> = Vec::new();
    let mut dearest = (0, "");
    for label in mine {
        let plan = all
            .iter()
            .find(|p| p.label == label)
            .unwrap_or_else(|| panic!("ring has {label}"));
        let (mut w, _) = at_last_of(true, &sweep, plan);
        let f = finish_costs(&mut w, label);
        report(label, &f);
        wholes.push((f.whole.cost, label));
        if let Some((_, slice)) = f.dearest() {
            dearest = dearest.max((slice.cost, label));
        }
    }
    wholes.sort_unstable();
    let at = |p: usize| wholes[(wholes.len() - 1) * p / 100];
    let got = [at(50), at(99), wholes[wholes.len() - 1]];
    println!(
        "SAMPLE shard {shard}: median {} ({}) p99 {} ({}) worst {} ({}) T-states, dearest idle call {} ({})",
        got[0].0, got[0].1, got[1].0, got[1].1, got[2].0, got[2].1, dearest.0, dearest.1
    );
    assert!(dearest.0 <= SLICE_LINE, "an idle call passes 300 ms");
    assert!(got[2].0 <= WHOLE_LINE, "a finish passes 10 s");
    for (part, (got, want)) in ["median", "p99", "worst"].iter().zip(got.iter().zip(pins)) {
        within(
            &format!("shard {shard}: the whole finish's {part}"),
            got.0,
            want,
        );
    }
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_finishes_cost_what_they_print_shard_0() {
    sample_shard(0, [956_848, 4_094_514, 17_842_868]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_finishes_cost_what_they_print_shard_1() {
    sample_shard(1, [903_691, 9_640_494, 41_819_692]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_finishes_cost_what_they_print_shard_2() {
    sample_shard(2, [950_502, 13_000_029, 47_085_875]);
}

/// A proof that binds nothing: the finish is the recheck alone, from the key to the end of the finished frame's blit. Of
/// ring's proofs that bind nothing, these two have the most conditions.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn the_recheck_of_a_proof_that_binds_nothing_costs_what_it_prints() {
    let sweep = Sweep::shipped("ring");
    let all = plans(&sweep, 0..sweep.len());
    let mut got = Vec::new();
    for (label, pin) in [("frrlem1", 1_712_738), ("tfrlem13", 1_480_759)] {
        let plan = all
            .iter()
            .find(|p| p.label == label)
            .unwrap_or_else(|| panic!("ring has {label}"));
        let (mut w, _) = at_last_of(true, &sweep, plan);
        let f = finish_costs(&mut w, label);
        report(label, &f);
        got.push((label, f.whole.cost, pin));
    }
    for (label, cost, pin) in got {
        within(&format!("{label}: the whole finish"), cost, pin);
    }
}

/// Try on a saved proof that is closed, with nothing left to bind: the replay and the finish after it, from the key to the
/// end of the settled frame's blit, and the last slice alone.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_reopen_of_a_closed_proof_with_nothing_to_bind_costs_what_it_prints() {
    let n = number("nv");
    let steps = [
        (0x80, number("rule") as u16),
        (0x81, number("ax-id2") as u16),
    ];
    let bytes = saved(&header(), n, 0xFF, &steps);
    let (mut w, _) = crate::try_open::kept_bytes(true, "nv", &bytes, true);
    let (whole, last) = crate::try_exact::exact_replay(&mut w, F4, Key::F4);
    println!(
        "REOPEN nv: {} T-states, {} engine calls, {} interrupts; last slice {}",
        whole.cost, whole.calls, whole.interrupts, last.cost
    );
    assert_eq!(live_frame(&mut w)[PHASE], SETTLED);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "no goal is open");
    within("the reopen", whole.cost, 648_405);
}
