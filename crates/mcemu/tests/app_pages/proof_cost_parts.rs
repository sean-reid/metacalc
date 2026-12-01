//! Where an open's T-states go on the reference OS: each phase of the screen's open, summed per open, beside the
//! calls of the same view made from a test (proof_view.rs's sequence), over the same opens.

use crate::app::*;
use crate::proof_calls::Spent;
use crate::realos::BASE;
use mcemu::Regs;
use std::collections::BTreeMap;

pub fn phase_name(phase: u8) -> &'static str {
    match phase {
        0 => "ready",
        1 => "FM",
        2 => "OPEN",
        3 => "WALK0",
        4 => "WALK",
        5 => "FIND",
        6 => "DROP",
        7 => "BUILD",
        8 => "NODES",
        9 => "FIT",
        _ => panic!("phase {phase}"),
    }
}

const ORDER: [&str; 18] = [
    "key or enter",
    "pending draw",
    "pending blit",
    "FM",
    "OPEN",
    "WALK0",
    "WALK",
    "WALK0+WALK",
    "FIND",
    "DROP",
    "BUILD",
    "NODES",
    "FIT",
    "ready",
    "mark draw",
    "mark blit",
    "settled draw",
    "settled blit",
];

/// The view's calls, by the screen's phases they correspond to.
fn view_side(s: &Spent, label: &str) -> Option<u64> {
    match label {
        "WALK0+WALK" => Some(s.walk),
        "FIND" => Some(s.find),
        "DROP" => Some(s.drop),
        "BUILD" => Some(s.goals + s.puts),
        "NODES" => Some(s.nodes + s.trims),
        "FIT" => Some(s.fit),
        "settled draw" => Some(s.draw),
        _ => None,
    }
}

fn stats(v: &mut [u64]) -> (u64, u64, u64) {
    v.sort_unstable();
    let mean = v.iter().sum::<u64>() / v.len() as u64;
    (v[(v.len() - 1) / 2], mean, v[v.len() - 1])
}

/// The median over `opens` of the T-states a part took in an open, 0 where it did not run.
pub fn median_of(opens: &[OpenParts], label: &str) -> u64 {
    let mut v: Vec<u64> = opens
        .iter()
        .map(|o| {
            o.2.iter()
                .filter(|p| p.0 == label)
                .map(|p| u64::from(p.1))
                .sum()
        })
        .collect();
    v.sort_unstable();
    v[(v.len() - 1) / 2]
}

pub type OpenParts<'a> = (usize, u16, &'a [(&'static str, u32)]);

/// Prints, for each part, the screen's T-states per open (median, mean and worst over all opens, 0 where the
/// part did not run, and the mean number of calls) and the view's.
pub fn print_parts(opens: &[OpenParts], views: &BTreeMap<(usize, usize), Spent>) {
    println!("part: screen median/mean/worst, calls an open | view median/mean/worst");
    for label in ORDER {
        let mut screen = Vec::new();
        let mut calls = 0usize;
        let mut view = Vec::new();
        for &(theorem, goal, parts) in opens {
            let mine: Vec<u32> = parts
                .iter()
                .filter(|p| {
                    p.0 == label || (label == "WALK0+WALK" && matches!(p.0, "WALK0" | "WALK"))
                })
                .map(|p| p.1)
                .collect();
            calls += mine.len();
            screen.push(mine.iter().map(|&x| u64::from(x)).sum::<u64>());
            if let Some(s) = views.get(&(theorem, usize::from(goal)))
                && let Some(v) = view_side(s, label)
            {
                view.push(v);
            }
        }
        let (sm, sa, sw) = stats(&mut screen);
        let side = if view.is_empty() {
            "-".to_string()
        } else {
            let (m, a, w) = stats(&mut view);
            format!("{m}/{a}/{w}")
        };
        println!(
            "{label:13} {sm}/{sa}/{sw}, {:.2} | {side}",
            calls as f64 / opens.len() as f64
        );
    }
    let mut screen: Vec<u64> = opens
        .iter()
        .map(|o| o.2.iter().map(|p| u64::from(p.1)).sum())
        .collect();
    let mut view: Vec<u64> = opens
        .iter()
        .map(|o| views.get(&(o.0, usize::from(o.1))).map_or(0, Spent::all))
        .collect();
    let (sm, sa, sw) = stats(&mut screen);
    let (vm, va, vw) = stats(&mut view);
    println!("all calls     {sm}/{sa}/{sw} | {vm}/{va}/{vw}");
}

/// The names of the build's labels by address, the first of those sharing one.
fn names_of(app: &App) -> BTreeMap<u16, String> {
    let mut out = BTreeMap::new();
    for line in app.built.labels.lines() {
        if let Some((key, value)) = line.split_once(" = ")
            && let Ok(at) = u16::from_str_radix(&value[1..], 16)
        {
            out.entry(at).or_insert_with(|| key.to_lowercase());
        }
    }
    out
}

/// Runs `target` as a call and returns the T-states of every call it makes, to `depth` levels, inclusive,
/// as (path, T-states, calls). The app's own labels name the targets; far calls are named by their entry.
pub fn profile(app: &mut App, target: u16, input: In, depth: usize) -> Vec<(String, u32, usize)> {
    let names = names_of(app);
    let stop = app.label("screen_ret");
    let [lo, hi] = target.to_le_bytes();
    let [slo, shi] = stop.to_le_bytes();
    app.poke(app.driver, &[0xCD, lo, hi, 0xC3, slo, shi]);
    app.m.out_port(0x06, BASE);
    app.m.set_regs(&Regs {
        af: u16::from(input.a) << 8 | u16::from(input.f),
        bc: input.bc,
        de: input.de,
        hl: input.hl,
        ix: 0x1111,
        iy: 0x89F0,
        sp: app.stack,
        pc: app.driver,
        af2: 0x2222,
        bc2: 0x3333,
        de2: 0x4444,
        hl2: 0x5555,
        i: 0xFF,
        iff1: 1,
        iff2: 1,
        im: 1,
    });
    let mut open: Vec<(String, u32, u16, u16)> = Vec::new();
    let mut sums: BTreeMap<String, (u32, usize)> = BTreeMap::new();
    let start = app.m.clock();
    let mut now = start;
    let mut was = app.m.regs();
    for _ in 0..50_000_000 {
        app.m.resume(1);
        let regs = app.m.regs();
        let clock = app.m.clock();
        if regs.pc == stop && app.m.in_port(0x06) == BASE {
            break;
        }
        if regs.pc != 0x0038 && was.pc != 0x0038 {
            if regs.sp == was.sp.wrapping_sub(2) {
                let b = app.m.read_ram(regs.sp, 2);
                let ret = u16::from_le_bytes([b[0], b[1]]);
                let len = regs.pc.wrapping_sub(was.pc);
                if (ret == was.pc.wrapping_add(3) || ret == was.pc.wrapping_add(1))
                    && len != 1
                    && len != 3
                {
                    let name = names
                        .range(..=regs.pc)
                        .next_back()
                        .map_or("?".to_string(), |(_, n)| n.clone());
                    let name = if names.get(&regs.pc).is_some() {
                        name
                    } else {
                        format!("{name}+")
                    };
                    open.push((name, now, regs.sp, ret));
                }
            } else if let Some(at) = open
                .iter()
                .rposition(|o| regs.sp == o.2.wrapping_add(2) && regs.pc == o.3)
            {
                open.truncate(at + 1);
                let (name, began, _, _) = open.pop().unwrap();
                if open.len() < depth {
                    let path: Vec<&str> = open.iter().map(|o| o.0.as_str()).collect();
                    let path = if path.is_empty() {
                        name
                    } else {
                        format!("{} > {name}", path.join(" > "))
                    };
                    let e = sums.entry(path).or_default();
                    e.0 += clock.wrapping_sub(began);
                    e.1 += 1;
                }
            }
        }
        now = clock;
        was = regs;
    }
    let mut out: Vec<(String, u32, usize)> = sums.into_iter().map(|(k, v)| (k, v.0, v.1)).collect();
    out.sort_by_key(|o| std::cmp::Reverse(o.1));
    println!("{} T-states in all", app.m.clock().wrapping_sub(start));
    out
}
