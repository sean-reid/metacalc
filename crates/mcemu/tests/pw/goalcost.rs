//! What pw_goal costs and how deep its stacks go.

use crate::goal::*;
use crate::guard::{pattern, prime};
use crate::host::mirror;
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcpack::library::decode;

/// Caller's and private stack bytes of the calls of a build of `g`, a start and each continue.
fn depths(bytes: &[u8], n: usize, g: u8, budget: u16, block: u16) -> (usize, usize) {
    let (mut caller, mut private) = (0, 0);
    for flip in [0u8, 0xFF] {
        let mut rig = Rig::with_image(PW);
        prime(&mut rig);
        rig.load(bytes);
        rig.open_ok();
        let tc = provable(bytes).unwrap();
        assert_eq!(rig.sliced(n as u16, tc, 0).0, 0);
        order(&mut rig);
        let top = usize::from(rig.label("PW_STACK_TOP") - 0xC000);
        let floor = top - usize::from(rig.label("PW_STACK_ROOM"));
        let mut out = {
            fill(&mut rig, flip, floor, top);
            rig.call(
                GOAL,
                Regs {
                    de: block,
                    ..goal_regs(g, budget)
                },
            )
        };
        loop {
            let (c, p) = used(&mut rig, flip, floor, top);
            caller = caller.max(c);
            private = private.max(p);
            if out.status() != MORE {
                assert_eq!(out.status(), 0);
                break;
            }
            fill(&mut rig, flip, floor, top);
            out = rig.call(
                GOAL_MORE,
                Regs {
                    de: block,
                    ..more_regs(budget)
                },
            );
        }
    }
    (caller, private)
}

fn fill(rig: &mut Rig, flip: u8, floor: usize, top: usize) {
    let page = rig.m.ram_page(OS_PAGE);
    for (at, byte) in page.iter_mut().enumerate() {
        *byte = pattern(OS_PAGE, at) ^ flip;
    }
    let page = rig.m.ram_page(SPARE_PAGE);
    for (at, byte) in page.iter_mut().enumerate().take(top).skip(floor) {
        *byte = pattern(SPARE_PAGE, at) ^ flip;
    }
}

fn used(rig: &mut Rig, flip: u8, floor: usize, top: usize) -> (usize, usize) {
    let page = rig.m.ram_page(OS_PAGE).to_vec();
    let lowest = (0..page.len())
        .find(|&at| page[at] != pattern(OS_PAGE, at) ^ flip)
        .unwrap_or(page.len());
    let spare = rig.m.ram_page(SPARE_PAGE).to_vec();
    let low = (floor..top)
        .find(|&at| spare[at] != pattern(SPARE_PAGE, at) ^ flip)
        .unwrap_or(top);
    (page.len() - lowest, top - low)
}

#[test]
fn the_stacks_of_a_build_go_as_deep_as_the_header_says() {
    let bytes = fixture();
    let library = decode(&bytes).unwrap();
    let mut worst = (0, 0);
    for label in ["mp2s", "use2", "chain"] {
        let Some(n) = library.assertions.iter().position(|a| a.label == label) else {
            continue;
        };
        let table = mirror(&library, &bytes, n).unwrap();
        for g in 0..table.rows.len() {
            for (budget, block) in [(0, BLOCK), (1, BLOCK), (1, 0x9700)] {
                let d = depths(&bytes, n, g as u8, budget, block);
                worst = (worst.0.max(d.0), worst.1.max(d.1));
            }
        }
    }
    println!("stack bytes, caller and private: {worst:?}");
    assert_eq!(worst, (CALLER, PRIVATE));
}

pub const CALLER: usize = 6;
pub const PRIVATE: usize = 8;

/// T-states a call took beyond the driver's own.
fn spent(rig: &mut Rig, base: u32, out: &Out) -> u32 {
    let _ = rig;
    out.tstates - base
}

/// What the build of every goal of a library costs on the stub OS, 6 MHz.
#[derive(Debug, Default)]
pub struct Costs {
    /// Uncut cost of each replaced goal, and its units, by (theorem, goal).
    pub uncut: Vec<(u32, usize, String)>,
    pub stored: Vec<u32>,
    pub views: Vec<(u32, u32)>,
    pub walks: Vec<u32>,
    pub slice_worst: Vec<(u16, u32)>,
}

pub fn costs(bytes: &[u8], every: usize, budgets: &[u16]) -> Costs {
    use crate::statement::Context;
    let library = decode(bytes).unwrap();
    let ctx = Context::new(&library);
    let mut rig = opened(bytes);
    let tc = provable(bytes).unwrap();
    let base = rig.call("CALL_NOP", Regs::default()).tstates;
    let mut c = Costs {
        slice_worst: budgets.iter().map(|&b| (b, 0)).collect(),
        ..Costs::default()
    };
    let mut seen = 0usize;
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, x)| x.theorem)
    {
        let Some(table) = mirror(&library, bytes, n) else {
            continue;
        };
        let walk = rig.call(SHAPE, regs(n as u16, tc));
        assert_eq!(walk.status(), 0);
        c.walks.push(walk.tstates - base);
        order(&mut rig);
        let proof = ctx.proof(bytes, n, &table);
        let mut of = Vec::new();
        for g in 0..table.rows.len() {
            let want = wanted_in(&ctx, &proof, n, &table, g, &library).unwrap();
            rig.poke(BLOCK, &[NOT_FOUND; 255]);
            let out = rig.call(GOAL, goal_regs(g as u8, 0));
            assert_eq!(out.status(), 0);
            let t = spent(&mut rig, base, &out);
            of.push(t);
            if want.kind == 0 {
                c.uncut.push((t, want.units, format!("{} {g}", a.label)));
            } else {
                c.stored.push(t);
            }
            seen += 1;
            if seen.is_multiple_of(every) {
                for (i, &b) in budgets.iter().enumerate() {
                    let mut out = rig.call(GOAL, goal_regs(g as u8, b));
                    loop {
                        let t = spent(&mut rig, base, &out);
                        c.slice_worst[i].1 = c.slice_worst[i].1.max(t);
                        if out.status() != MORE {
                            break;
                        }
                        out = rig.call(GOAL_MORE, more_regs(b));
                    }
                }
            }
        }
        for (g, row) in table.rows.iter().enumerate() {
            let sum: u32 = of[g]
                + row
                    .subgoals
                    .iter()
                    .map(|&s| of[usize::from(s)])
                    .sum::<u32>();
            c.views.push((sum, walk.tstates - base));
        }
    }
    c
}

fn median<T: Copy + Ord>(v: &mut [T]) -> T {
    v.sort_unstable();
    v[v.len() / 2]
}

fn within_two_percent(what: &str, got: u32, pin: u32) {
    let slack = pin / 50;
    assert!(
        got.abs_diff(pin) <= slack,
        "{what}: {got} T-states, pinned at {pin}"
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn what_the_goal_builds_of_ring_cost_on_the_stub() {
    let bytes = crate::libs::shipped("ring");
    let mut c = costs(&bytes, 1, &[1, 2]);
    let mut uncut: Vec<u32> = c.uncut.iter().map(|x| x.0).collect();
    let (med, worst) = (median(&mut uncut), c.uncut.iter().max().unwrap().clone());
    let total: u64 = c.uncut.iter().map(|x| u64::from(x.0)).sum();
    let units: usize = c.uncut.iter().map(|x| x.1).sum();
    let all = (total / units as u64) as u32;
    let mut stored = c.stored.clone();
    let (stored_med, stored_worst) = (median(&mut stored), *c.stored.iter().max().unwrap());
    let mut views: Vec<u32> = c.views.iter().map(|v| v.0).collect();
    let worst_view = *c.views.iter().max().unwrap();
    let view_med = median(&mut views);
    println!("uncut goals: median {med}, worst {worst:?}");
    println!("a unit all over all: {all} T-states");
    println!("stored statement: median {stored_med}, worst {stored_worst}");
    println!("worst slice by budget: {:?}", c.slice_worst);
    println!("a view's goals: median {view_med}, worst {worst_view:?}");
    println!("walk median {}", median(&mut c.walks));
    assert_eq!(worst.2, "ringrng 12");
    assert_eq!(worst.1, 265);
    within_two_percent("median goal", med, MEDIAN_GOAL);
    within_two_percent("worst goal", worst.0, WORST_GOAL);
    within_two_percent("a unit all over all", all, UNIT_ALL);
    within_two_percent("stored statement, median", stored_med, STORED_MEDIAN);
    within_two_percent("stored statement, worst", stored_worst, STORED_WORST);
    within_two_percent("worst slice at budget 1", c.slice_worst[0].1, SLICE_WORST);
    within_two_percent("median view", view_med, VIEW_MEDIAN);
    within_two_percent("worst view", worst_view.0, VIEW_WORST);
}

pub const MEDIAN_GOAL: u32 = 62_554;
pub const WORST_GOAL: u32 = 1_676_838;
pub const UNIT_ALL: u32 = 6_321;
pub const STORED_MEDIAN: u32 = 15_144;
pub const STORED_WORST: u32 = 30_530;
pub const SLICE_WORST: u32 = 108_687;
pub const VIEW_MEDIAN: u32 = 60_174;
pub const VIEW_WORST: u32 = 4_694_301;

fn percentile(sorted: &[u64], per: usize) -> u64 {
    sorted[(sorted.len() - 1) * per / 100]
}

/// The distribution over every view of a library: the goals' part alone, and the walk, a find
/// (bounded by ring's dearest on the stub) and the goals.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_views_of_each_library_cost_this_much_on_the_stub() {
    const FIND_BOUND: u64 = 46_000;
    for name in ["prop", "pred", "ring"] {
        let c = costs(&crate::libs::shipped(name), usize::MAX, &[]);
        for (what, extra) in [("goals only", false), ("walk, find and goals", true)] {
            let mut v: Vec<u64> = c
                .views
                .iter()
                .map(|&(g, w)| u64::from(g) + if extra { u64::from(w) + FIND_BOUND } else { 0 })
                .collect();
            v.sort_unstable();
            let over = |limit: u64| v.iter().filter(|&&x| x > limit).count();
            println!(
                "{name} {what}: {} views, median {}, p90 {}, p99 {}, worst {}, over 1.8M {}, over 6M {}",
                v.len(),
                percentile(&v, 50),
                percentile(&v, 90),
                percentile(&v, 99),
                v[v.len() - 1],
                over(1_800_000),
                over(6_000_000)
            );
        }
    }
}
