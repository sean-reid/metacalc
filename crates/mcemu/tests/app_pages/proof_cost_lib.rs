//! What every open, move and pop of the proof screen costs over the whole of prop, pred and ring on the reference
//! OS at 6 MHz, ignored in the default run, through the screen's own routines as proof_cost_rom.rs does. Ring is
//! three tests (a third of its theorems each, about 30 minutes) that write their figures into MC_COST_DIR, and a
//! fourth that reads them and pins the whole library. Not compared on these frames: the routines are called
//! directly, so no frame meets the rig's checks and none is compared with the model's. What is checked is the
//! screen's own contract (the open settles, a key that stays changes nothing, CLEAR pops) and the T-states.

use crate::list_real::RING;
use crate::proof_cost_meter::*;
use crate::proof_cost_rom::walk;
use std::path::PathBuf;

/// The figures of a library's walk: theorems, nodes, opens and pops; each move case's count, median, p99, worst and
/// count over MOVE_BUDGET; an open's median, p90, p99 and worst, how many pass OPEN_BUDGET, show the mark, are over
/// LINE with none, are under it with one; the pop's median, p99 and worst.
pub struct Pin {
    counts: [usize; 4],
    moves: &'static [(&'static str, usize, [u64; 3], usize)],
    open: [u64; 4],
    over: [usize; 4],
    pop: [u64; 3],
}

pub struct Figures {
    counts: [usize; 4],
    moves: Vec<(String, usize, [u64; 3], usize)>,
    open: [u64; 4],
    over: [usize; 4],
    pop: [u64; 3],
}

fn figures(m: &Meter) -> Figures {
    let mut all: Vec<u64> = m.opens.iter().map(|o| o.total).collect();
    all.sort_unstable();
    let count = |f: &dyn Fn(&Open) -> bool| m.opens.iter().filter(|o| f(o)).count();
    let stats = |v: &[u32]| {
        let mut v: Vec<u64> = v.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        (
            [percentile(&v, 50), percentile(&v, 99), v[v.len() - 1]],
            v.iter().filter(|&&x| x > u64::from(MOVE_BUDGET)).count(),
        )
    };
    let mut pops = m.pops.iter().map(|&x| u64::from(x)).collect::<Vec<_>>();
    pops.sort_unstable();
    Figures {
        counts: [m.theorems, m.nodes, m.opens.len(), m.pops.len()],
        moves: m
            .moves
            .iter()
            .map(|(k, v)| {
                let (s, over) = stats(v);
                (k.clone(), v.len(), s, over)
            })
            .collect(),
        open: [
            percentile(&all, 50),
            percentile(&all, 90),
            percentile(&all, 99),
            all[all.len() - 1],
        ],
        over: [
            count(&|o| o.total > u64::from(OPEN_BUDGET)),
            count(&|o| o.marked),
            count(&|o| o.total > LINE && !o.marked),
            count(&|o| o.total <= LINE && o.marked),
        ],
        pop: [
            percentile(&pops, 50),
            percentile(&pops, 99),
            pops[pops.len() - 1],
        ],
    }
}

fn near(what: &str, got: u64, want: u64) {
    assert!(
        got.abs_diff(want) <= want / 50,
        "{what}: {got} against {want} within 2 percent"
    );
}

fn check(name: &str, got: &Figures, want: &Pin) {
    println!("{name} pin: {}", literal(got));
    assert_eq!(
        got.counts, want.counts,
        "{name}: theorems, nodes, opens, pops"
    );
    assert_eq!(
        got.over, want.over,
        "{name}: over the budget, marked, missed, false alarms"
    );
    let seen: Vec<(&str, usize)> = got.moves.iter().map(|m| (m.0.as_str(), m.1)).collect();
    let pinned: Vec<(&str, usize)> = want.moves.iter().map(|m| (m.0, m.1)).collect();
    assert_eq!(seen, pinned, "{name}: the moves of each case");
    for (g, w) in got.moves.iter().zip(want.moves) {
        assert_eq!(g.3, w.3, "{name}: {} over {MOVE_BUDGET}", g.0);
        for (a, b) in g.2.iter().zip(w.2) {
            near(&format!("{name}: {}", g.0), *a, b);
        }
    }
    for (a, b) in got.open.iter().zip(want.open) {
        near(&format!("{name}: open"), *a, b);
    }
    for (a, b) in got.pop.iter().zip(want.pop) {
        near(&format!("{name}: pop"), *a, b);
    }
}

/// The Pin's source for `f`, to paste in PINS.
fn literal(f: &Figures) -> String {
    let moves: Vec<String> = f
        .moves
        .iter()
        .map(|m| format!("({:?}, {}, {:?}, {})", m.0, m.1, m.2, m.3))
        .collect();
    format!(
        "Pin {{ counts: {:?}, moves: &[{}], open: {:?}, over: {:?}, pop: {:?} }}",
        f.counts,
        moves.join(", "),
        f.open,
        f.over,
        f.pop
    )
}

fn path(name: &str) -> Option<PathBuf> {
    std::env::var("MC_COST_DIR")
        .ok()
        .map(|d| PathBuf::from(d).join(format!("{name}.tsv")))
}

fn dump(m: &Meter, name: &str) {
    let Some(at) = path(name) else { return };
    let mut out = format!("t\t{}\t{}\n", m.theorems, m.nodes);
    for o in &m.opens {
        out += &format!(
            "o\t{}\t{}\t{}\t{}\t{}\t{}\n",
            o.total,
            u8::from(o.marked),
            o.account,
            o.theorem,
            o.place,
            o.goal
        );
    }
    for (case, v) in &m.moves {
        for t in v {
            out += &format!("m\t{case}\t{t}\n");
        }
    }
    for t in &m.pops {
        out += &format!("p\t{t}\n");
    }
    std::fs::write(at, out).unwrap();
}

fn load(names: &[&str]) -> Meter {
    let mut m = Meter::default();
    for name in names {
        let text = std::fs::read_to_string(path(name).expect("MC_COST_DIR is set")).unwrap();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[0] {
                "t" => {
                    m.theorems += f[1].parse::<usize>().unwrap();
                    m.nodes += f[2].parse::<usize>().unwrap();
                }
                "o" => m.opens.push(Open {
                    total: f[1].parse().unwrap(),
                    marked: f[2] == "1",
                    account: f[3].parse().unwrap(),
                    theorem: f[4].parse().unwrap(),
                    place: f[5].parse().unwrap(),
                    goal: f[6].parse().unwrap(),
                    parts: Vec::new(),
                }),
                "m" => m
                    .moves
                    .entry(f[1].to_string())
                    .or_default()
                    .push(f[2].parse().unwrap()),
                "p" => m.pops.push(f[1].parse().unwrap()),
                other => panic!("a line of kind {other}"),
            }
        }
    }
    m.names =
        crate::pw_rom::Ring::of(&crate::app::shipped_staged().library.clone().unwrap()).labels;
    m
}

const PINS: [(&str, Pin); 0] = [];

fn pinned(name: &str) -> Option<&'static Pin> {
    PINS.iter().find(|p| p.0 == name).map(|p| &p.1)
}

fn whole(name: &str, stage: usize, start: usize, step: usize) {
    let m = walk(stage, start, step);
    println!("{name}:");
    report(&m);
    dump(&m, name);
    let f = figures(&m);
    println!("{name} pin: {}", literal(&f));
    if let Some(p) = pinned(name) {
        check(name, &f, p);
    }
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_prop_cost_this_much() {
    whole("prop", 0, 0, 1);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_pred_cost_this_much() {
    whole("pred", 1, 0, 1);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_the_theorems_0_of_3_of_ring_cost_this_much() {
    whole("ring0", RING, 0, 3);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_the_theorems_1_of_3_of_ring_cost_this_much() {
    whole("ring1", RING, 1, 3);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_the_theorems_2_of_3_of_ring_cost_this_much() {
    whole("ring2", RING, 2, 3);
}

#[test]
#[ignore = "reads what the three ring tests above wrote into MC_COST_DIR"]
fn on_the_reference_os_the_three_thirds_of_ring_together_cost_this_much() {
    let m = load(&["ring0", "ring1", "ring2"]);
    println!("ring:");
    report(&m);
    let f = figures(&m);
    println!("ring pin: {}", literal(&f));
    if let Some(p) = pinned("ring") {
        check("ring", &f, p);
    }
}
