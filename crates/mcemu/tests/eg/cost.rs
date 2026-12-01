use crate::mirror::Mirror;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::oracle::drive;
use mcedit::{Act, Catalog};
use mcpack::mm::Grammar;

/// T-states of a start and every step of the fixture proofs with the base loaded from a
/// variable and with the base a constant of the build.
fn total(image: Image) -> (u64, usize) {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let (mut spent, mut calls) = (0u64, 0usize);
    for label in ["a1i", "t1"] {
        let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
        let mut eg = Eg::with_image(image, &library, WS_BELOW);
        let regs = eg.regs(0, mirror.number(label) as u16);
        spent += u64::from(eg.call("EG_START", regs).tstates);
        calls += 1;
        for logged in driven.trial.log() {
            let (entry, hl) = match logged.step.act {
                Act::Apply(a) => ("EG_APPLY", mirror.number(&db.stmt(a).label) as u16),
                Act::Close(h) => {
                    let at = driven.trial.session().hypotheses();
                    (
                        "EG_CLOSE",
                        at.iter().position(|&(s, _)| s == h).unwrap() as u16,
                    )
                }
            };
            let regs = eg.regs(logged.step.goal as u8, hl);
            spent += u64::from(eg.call(entry, regs).tstates);
            calls += 1;
        }
    }
    (spent, calls)
}

#[test]
fn the_base_in_a_variable_costs_less_than_a_fifth_over_the_base_as_a_constant() {
    let (variable, calls) = total(EG);
    let (constant, same) = total(EG_FIXED_IMAGE);
    assert_eq!(calls, same);
    let percent = 100.0 * (variable as f64 - constant as f64) / constant as f64;
    println!(
        "base in a variable {variable} T-states, base a constant {constant}, {percent:.1} percent over, {calls} calls"
    );
    assert!(variable > constant);
    assert!(percent < 20.0, "{percent}");
}

fn percentile(sorted: &[u32], per_cent: usize) -> u32 {
    sorted[(sorted.len() * per_cent / 100).min(sorted.len() - 1)]
}

/// The median, the 99th percentile and the worst of the costs, with where the worst was.
fn figures(what: &str, costs: &[(u32, String, usize)]) -> (u32, u32, u32) {
    let mut sorted: Vec<u32> = costs.iter().map(|c| c.0).collect();
    sorted.sort_unstable();
    let worst = costs.iter().max_by_key(|c| c.0).unwrap();
    let (median, p99) = (percentile(&sorted, 50), percentile(&sorted, 99));
    let at_median = costs.iter().find(|c| c.0 == median).unwrap();
    println!("{what}: the median is {} step {}", at_median.1, at_median.2);
    println!(
        "{what}: {} calls, median {median}, p99 {p99}, worst {} ({} step {}), T-states",
        costs.len(),
        worst.0,
        worst.1,
        worst.2
    );
    (median, p99, worst.0)
}

/// A measured figure inside 2 percent of the pinned one.
fn pinned(what: &str, got: u32, want: u32) {
    let (g, w) = (u64::from(got) * 100, u64::from(want) * 100);
    assert!(
        g >= w * 98 / 100 && g <= w * 102 / 100,
        "{what}: {got} against {want}"
    );
}

/// The design's computed figure and what was measured, listed when they differ by a quarter.
fn against(what: &str, got: u32, design: u32) {
    let ratio = f64::from(got) / f64::from(design);
    let flag = if !(0.75..=1.25).contains(&ratio) {
        "OFF"
    } else {
        "ok"
    };
    println!("{what}: measured {got}, design {design}, {ratio:.1} times, {flag}");
}

/// Costs over every ring theorem on the reference ROM at 6 MHz, the stack the calls used, and the
/// worst steps by name.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn what_a_step_a_start_and_a_replay_cost_over_ring() {
    let t = crate::library::sweep("ring", WS_ABOVE, 0..usize::MAX, 1, true);
    println!("ring: {} theorems, {} steps measured", t.theorems, t.steps);
    let apply = figures("apply", &t.apply_costs);
    let close = figures("close", &t.close_costs);
    let starts: Vec<_> = t
        .start_costs
        .iter()
        .map(|c| (c.0, c.1.clone(), 0))
        .collect();
    let start = figures("start", &starts);
    let replays = figures("open and replay in slices of one step", &t.replay_costs);
    println!("longest call {} T-states", t.longest);
    println!("stack depths over ring: {:?}", t.depths);
    against("apply median", apply.0, 25_000);
    against("apply p99", apply.1, 76_000);
    against("apply worst", apply.2, 100_000);
    against("close median", close.0, 3_000);
    against("start", start.0, 30_000);
    against("replay median", replays.0, 130_000);
    against("replay worst", replays.2, 2_600_000);
    println!(
        "at 6 MHz: apply median {:.1} ms, p99 {:.1} ms, worst {:.1} ms; replay median {:.1} ms, worst {:.1} ms; longest slice {:.1} ms",
        f64::from(apply.0) / 6000.0,
        f64::from(apply.1) / 6000.0,
        f64::from(apply.2) / 6000.0,
        f64::from(replays.0) / 6000.0,
        f64::from(replays.2) / 6000.0,
        f64::from(t.longest) / 6000.0
    );
    let worst = |costs: &[(u32, String, usize)]| {
        let w = costs.iter().max_by_key(|c| c.0).unwrap();
        (w.1.clone(), w.2)
    };
    assert_eq!(worst(&t.apply_costs), ("rglcom4d".to_string(), 47));
    assert_eq!(worst(&t.close_costs), ("grpinva".to_string(), 50));
    pinned("apply median", apply.0, 105_771);
    pinned("apply p99", apply.1, 945_346);
    pinned("apply worst", apply.2, 2_563_649);
    pinned("close median", close.0, 20_828);
    pinned("close p99", close.1, 1_295_176);
    pinned("close worst", close.2, 2_183_981);
    pinned("start median", start.0, 142_257);
    pinned("start worst", start.2, 291_132);
    pinned("replay median", replays.0, 459_571);
    pinned("replay p99", replays.1, 12_462_962);
    pinned("replay worst", replays.2, 80_783_316);
    pinned("longest call", t.longest, 2_564_424);
    let depths: Vec<(&str, usize)> = t.depths.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(
        depths,
        [
            ("EG_APPLY", 14),
            ("EG_CLOSE", 14),
            ("EG_LOG_APPEND", 2),
            ("EG_LOG_SCREEN", 2),
            ("EG_LOG_START", 6),
            ("EG_OPEN", 16),
            ("EG_REPLAY", 20),
            ("EG_START", 12)
        ]
    );
}
