//! pw_goal and pw_goal_more through their far entries on the reference OS with the shipped
//! libraries, ignored in the default run: what a goal's statement costs uncut, a unit, a slice at
//! the budget, a stored statement, and the sum over a view, printed and pinned.

use crate::app::*;
use crate::list_real::RING;
use crate::list_rig::Lister;
use crate::proof_calls::{drop_walk, find, open};
use crate::pw_rom::*;
use crate::support::SPARE_PAGE;

/// PW_GOAL_BUDGET and the tick's worth of T-states a slice may take: a tenth of 100,000.
const SLICE_CEILING: u32 = 110_600;
const VIEW_LIMITS: [u64; 2] = [1_800_000, 6_000_000];

fn get(app: &mut App, label: &str, len: usize) -> Vec<u8> {
    let at = usize::from(app.label(label) - 0xC000);
    app.m.ram_page(SPARE_PAGE)[at..at + len].to_vec()
}

fn word(app: &mut App, label: &str) -> usize {
    let b = get(app, label, 2);
    usize::from(b[0]) | usize::from(b[1]) << 8
}

fn goal(app: &mut App, g: u8, budget: u16) -> Done {
    app.poke(BLOCK_AT, &[MARK; 255]);
    let input = In {
        a: g,
        bc: budget,
        de: BLOCK_AT,
        f: 0xFF,
        ..In::default()
    };
    call(app, "far_pw_goal", input)
}

fn goal_more(app: &mut App, budget: u16) -> Done {
    let input = In {
        a: 0x55,
        bc: budget,
        de: BLOCK_AT,
        f: 0xFF,
        ..In::default()
    };
    call(app, "far_pw_goal_more", input)
}

#[derive(Default)]
struct Survey {
    /// Uncut cost, units, kind and name of every goal, in library order.
    goals: Vec<(u32, usize, u8, String)>,
    /// Views: the goal's own cost, with its subgoals', and the theorem's walk.
    views: Vec<(u64, u64, String, usize)>,
    /// The worst slice of a start and of a continue at budget 1, and the goals cut.
    start: (u32, String),
    more: (u32, String),
    cut: usize,
    /// The same at the screen's budget, over every goal.
    start_screen: (u32, String),
    more_screen: (u32, String),
}

/// The goal budget the proof screen runs a build slice at.
const SCREEN_BUDGET: u16 = 4;

fn percentile(sorted: &[u64], per: usize) -> u64 {
    sorted[(sorted.len() - 1) * per / 100]
}

fn survey(stage: usize, every: usize) -> Survey {
    let mut list = Lister::on_rom(stage);
    let bytes = list.built.library.clone().unwrap();
    let ring = Ring::of(&bytes);
    let tc = provable(&bytes);
    let app = &mut list.run.shell.app;
    let mut s = Survey::default();
    for &n in &ring.theorems {
        open(app);
        let walk = shape(app, tc, n as u16, 0);
        if walk.status() == SYNTAX {
            continue;
        }
        assert_eq!(walk.status(), 0, "{}", ring.labels[n]);
        assert_eq!(find(app).status(), 0, "{}: find", ring.labels[n]);
        assert_eq!(drop_walk(app).status(), 0, "{}: fm_drop", ring.labels[n]);
        let goals = get(app, "pv_goals", 1)[0] as usize;
        let links = word(app, "pv_links");
        let starts: Vec<usize> = get(app, "pw_lstart", 2 * goals)
            .chunks(2)
            .map(|c| usize::from(c[0]) | usize::from(c[1]) << 8)
            .collect();
        let linked = get(app, "pw_links", links);
        let name = |g: usize| format!("{} {g}", ring.labels[n]);
        let mut cost = Vec::new();
        for g in 0..goals {
            let done = goal(app, g as u8, 0);
            assert_eq!(done.status(), 0, "{}", name(g));
            let kind = (done.regs.bc & 0xFF) as u8;
            let units = if kind == 0 {
                let big = goal(app, g as u8, 60_000);
                assert_eq!(big.status(), 0);
                60_000 - word(app, "pv_left")
            } else {
                1
            };
            cost.push(done.tstates);
            s.goals.push((done.tstates, units, kind, name(g)));
        }
        for g in 0..goals {
            let end = starts.get(g + 1).copied().unwrap_or(links);
            let own = u64::from(cost[g]);
            let subs: u64 = linked[starts[g]..end]
                .iter()
                .map(|&x| u64::from(cost[usize::from(x)]))
                .sum();
            s.views
                .push((own + subs, u64::from(walk.tstates), name(g), n));
        }
        // every goal's slices, for the library's every-th goals and the dearest
        for g in (0..goals).filter(|&g| (s.goals.len() - goals + g).is_multiple_of(every)) {
            s.cut += 1;
            let mut out = goal(app, g as u8, 1);
            if out.tstates > s.start.0 {
                s.start = (out.tstates, name(g));
            }
            let mut calls = 0;
            while out.status() == MORE {
                calls += 1;
                assert!(
                    calls <= 1_000,
                    "{}: still at status {MORE} after 1,000 continues",
                    name(g)
                );
                out = goal_more(app, 1);
                if out.tstates > s.more.0 {
                    s.more = (out.tstates, name(g));
                }
            }
            assert_eq!(out.status(), 0);
        }
        for g in 0..goals {
            let mut out = goal(app, g as u8, SCREEN_BUDGET);
            if out.tstates > s.start_screen.0 {
                s.start_screen = (out.tstates, name(g));
            }
            let mut calls = 0;
            while out.status() == MORE {
                calls += 1;
                assert!(
                    calls <= 1_000,
                    "{}: still at status {MORE} after 1,000 continues",
                    name(g)
                );
                out = goal_more(app, SCREEN_BUDGET);
                if out.tstates > s.more_screen.0 {
                    s.more_screen = (out.tstates, name(g));
                }
            }
            assert_eq!(out.status(), 0);
        }
    }
    s
}

fn within(what: &str, got: u32, pin: u32) {
    assert!(
        got.abs_diff(pin) <= pin / 50,
        "{what}: {got}, pinned at {pin}"
    );
}

/// Prints what the survey found, the goals' figures only for the whole library, and the views of
/// the theorems below `below`.
fn report(name: &str, s: &Survey, below: usize) {
    if below != usize::MAX {
        return report_views(name, s, below);
    }
    let mut replaced: Vec<&(u32, usize, u8, String)> =
        s.goals.iter().filter(|g| g.2 == 0).collect();
    replaced.sort_by_key(|g| g.0);
    let (med, worst) = (replaced[replaced.len() / 2], replaced.last().unwrap());
    let (t, u): (u64, usize) = replaced
        .iter()
        .fold((0, 0), |(t, u), g| (t + u64::from(g.0), u + g.1));
    println!(
        "{name}: {} goals, {} replaced; uncut replaced median {} ({}), worst {} ({}, {} units)",
        s.goals.len(),
        replaced.len(),
        med.0,
        med.3,
        worst.0,
        worst.3,
        worst.1
    );
    println!("{name}: a unit all over all {}", t / u as u64);
    for kind in [1u8, 2] {
        let mut v: Vec<u32> = s
            .goals
            .iter()
            .filter(|g| g.2 == kind)
            .map(|g| g.0)
            .collect();
        v.sort_unstable();
        println!(
            "{name}: kind {kind}: {} goals, median {}, worst {}",
            v.len(),
            v[v.len() / 2],
            v[v.len() - 1]
        );
    }
    println!(
        "{name}: slices at budget 1 over {} goals: worst start {} ({}), worst continue {} ({})",
        s.cut, s.start.0, s.start.1, s.more.0, s.more.1
    );
    println!(
        "{name}: slices at budget {SCREEN_BUDGET} over every goal: worst start {} ({}), worst continue {} ({})",
        s.start_screen.0, s.start_screen.1, s.more_screen.0, s.more_screen.1
    );
    within("median goal", med.0, 63_281);
    within("worst goal", worst.0, 1_685_218);
    within("a unit all over all", (t / u as u64) as u32, 6_369);
    within("worst start", s.start.0, 30_880);
    within("worst continue", s.more.0, 110_470);
    within(
        "worst start at the screen's budget",
        s.start_screen.0,
        61_811,
    );
    within(
        "worst continue at the screen's budget",
        s.more_screen.0,
        121_429,
    );
    report_views(name, s, below);
}

fn report_views(name: &str, s: &Survey, below: usize) {
    for (what, pick) in [("goals only", false), ("walk + find + goals", true)] {
        let mut v: Vec<u64> = s
            .views
            .iter()
            .filter(|x| x.3 < below)
            .map(|x| {
                x.0 + if pick {
                    x.1 + u64::from(FIND_DEEPEST)
                } else {
                    0
                }
            })
            .collect();
        v.sort_unstable();
        let worst = s
            .views
            .iter()
            .filter(|x| x.3 < below)
            .max_by_key(|x| x.0)
            .unwrap();
        let over: Vec<usize> = VIEW_LIMITS
            .iter()
            .map(|&l| v.iter().filter(|&&x| x > l).count())
            .collect();
        println!(
            "{name}: {} views, {what}: median {}, p90 {}, p99 {}, worst {} ({}), over 1.8M {}, over 6M {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 90),
            percentile(&v, 99),
            v[v.len() - 1],
            worst.2,
            over[0],
            over[1]
        );
    }
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn what_the_goal_builds_cost_through_their_far_entries_on_the_reference_os_are_printed() {
    let dir = std::env::var("MC_LIBRARIES").unwrap();
    let end = |name: &str| {
        let b = std::fs::read(format!("{dir}/{name}.mclib")).unwrap();
        usize::from(u16::from_le_bytes([b[14], b[15]]))
    };
    let s = survey(RING, 7);
    for (name, below, goals) in [
        ("prop", end("prop"), 2782),
        ("pred", end("pred"), 4558),
        ("ring", usize::MAX, 20000),
    ] {
        let in_stage = s.views.iter().filter(|v| v.3 < below).count();
        assert_eq!(in_stage, goals, "{name}: the stage's goals");
        report(name, &s, below);
    }
    assert!(s.start.0 < SLICE_CEILING && s.more.0 < SLICE_CEILING);
    assert!(s.start_screen.0.max(s.more_screen.0) < 600_000);
}
