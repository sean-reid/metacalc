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
        eg.watch = false;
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

/// The figures of one kind of call over a sweep, with where the worst was.
struct Dist {
    median: u32,
    p90: u32,
    p99: u32,
    worst: u32,
    at: (String, usize),
}

fn figures(what: &str, costs: &[(u32, String, usize)]) -> Dist {
    let mut sorted: Vec<u32> = costs.iter().map(|c| c.0).collect();
    sorted.sort_unstable();
    let worst = costs.iter().max_by_key(|c| c.0).unwrap();
    let d = Dist {
        median: percentile(&sorted, 50),
        p90: percentile(&sorted, 90),
        p99: percentile(&sorted, 99),
        worst: worst.0,
        at: (worst.1.clone(), worst.2),
    };
    let at_median = costs.iter().find(|c| c.0 == d.median).unwrap();
    println!("{what}: the median is {} step {}", at_median.1, at_median.2);
    println!(
        "{what}: {} calls, median {}, p90 {}, p99 {}, worst {} ({} step {}), T-states",
        costs.len(),
        d.median,
        d.p90,
        d.p99,
        d.worst,
        d.at.0,
        d.at.1
    );
    d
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

/// The median, p90, p99 and worst a kind of call is pinned at, and where the worst is.
type Pin = ([u32; 4], &'static str, usize);

fn pin_dist(what: &str, d: &Dist, pin: &Pin) {
    for (name, got, want) in [
        ("median", d.median, pin.0[0]),
        ("p90", d.p90, pin.0[1]),
        ("p99", d.p99, pin.0[2]),
        ("worst", d.worst, pin.0[3]),
    ] {
        pinned(&format!("{what} {name}"), got, want);
    }
    assert_eq!(
        (d.at.0.as_str(), d.at.1),
        (pin.1, pin.2),
        "{what}: the worst"
    );
}

/// How many of the replays pass each bound, out of how many.
fn over(replays: &[(u32, String, usize)], bound: u32) -> usize {
    replays.iter().filter(|r| r.0 > bound).count()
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
    let passing: Vec<usize> = [300_000, 1_800_000, 6_000_000]
        .iter()
        .map(|&b| over(&t.replay_costs, b))
        .collect();
    println!(
        "replays over 300,000 / 1,800,000 / 6,000,000 T-states: {passing:?} of {}",
        t.replay_costs.len()
    );
    println!("longest call {} T-states", t.longest);
    println!("stack depths over ring: {:?}", t.depths);
    against("apply median", apply.median, 25_000);
    against("apply p99", apply.p99, 76_000);
    against("apply worst", apply.worst, 100_000);
    against("close median", close.median, 3_000);
    against("start", start.median, 30_000);
    against("replay median", replays.median, 130_000);
    against("replay worst", replays.worst, 2_600_000);
    println!(
        "at 6 MHz: apply median {:.1} ms, p99 {:.1} ms, worst {:.1} ms; replay median {:.1} ms, worst {:.1} ms; longest slice {:.1} ms",
        f64::from(apply.median) / 6000.0,
        f64::from(apply.p99) / 6000.0,
        f64::from(apply.worst) / 6000.0,
        f64::from(replays.median) / 6000.0,
        f64::from(replays.worst) / 6000.0,
        f64::from(t.longest) / 6000.0
    );
    pin_dist("apply", &apply, &RING_APPLY);
    pin_dist("close", &close, &RING_CLOSE);
    pin_dist("start", &start, &RING_START);
    pin_dist("replay", &replays, &RING_REPLAY);
    assert_eq!(passing, RING_REPLAYS_OVER);
    pinned("longest call", t.longest, RING_LONGEST);
    let depths: Vec<(&str, usize)> = t.depths.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    assert_eq!(depths, RING_DEPTHS);
}

const RING_APPLY: Pin = ([80_327, 132_879, 247_738, 771_251], "isring", 56);
const RING_CLOSE: Pin = ([16_985, 64_498, 260_155, 572_966], "tfrlem3a", 14);
const RING_START: Pin = ([142_912, 164_201, 200_143, 291_787], "rglcom4d", 0);
const RING_REPLAY: Pin = ([409_900, 1_207_681, 5_636_659, 12_691_127], "grpinva", 51);
const RING_REPLAYS_OVER: [usize; 3] = [2551, 179, 26];
const RING_LONGEST: u32 = 772_023;
const RING_DEPTHS: [(&str, usize); 8] = [
    ("EG_APPLY", 12),
    ("EG_CLOSE", 12),
    ("EG_LOG_APPEND", 2),
    ("EG_LOG_SCREEN", 2),
    ("EG_LOG_START", 6),
    ("EG_OPEN", 16),
    ("EG_REPLAY", 18),
    ("EG_START", 12),
];

/// The same figures over prop and pred, pinned: the median and the worst of each kind of call.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn what_a_step_a_start_and_a_replay_cost_over_prop_and_pred() {
    let mut got = Vec::new();
    for (name, base) in [("prop", WS_BELOW), ("pred", WS_ACROSS)] {
        let t = crate::library::sweep(name, base, 0..usize::MAX, 1, true);
        let starts: Vec<_> = t
            .start_costs
            .iter()
            .map(|c| (c.0, c.1.clone(), 0))
            .collect();
        for (what, costs) in [
            ("apply", &t.apply_costs),
            ("close", &t.close_costs),
            ("start", &starts),
            ("replay", &t.replay_costs),
        ] {
            let d = figures(&format!("{name} {what}"), costs);
            got.push((format!("{name} {what}"), d));
        }
    }
    for ((what, d), pin) in got.iter().zip(SMALL) {
        println!("{what}: pinned median {} worst {}", pin.0, pin.1);
        pinned(&format!("{what} median"), d.median, pin.0);
        pinned(&format!("{what} worst"), d.worst, pin.1);
    }
}

/// Median and worst for prop then pred: apply, close, start, replay.
const SMALL: [(u32, u32); 8] = [
    (74_052, 309_154),
    (14_400, 34_855),
    (54_899, 107_137),
    (243_314, 1_037_666),
    (75_589, 382_311),
    (14_553, 151_296),
    (55_163, 128_930),
    (255_992, 6_426_049),
];
