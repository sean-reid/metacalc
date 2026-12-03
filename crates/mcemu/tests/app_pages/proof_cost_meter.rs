//! What the cost walks of the proof screen measure and print: an open's parts and totals, the moves by case, the
//! pops, and the figures every library's walk reports.

use crate::proof_calls::Spent;
use crate::proof_cost_parts::{OpenParts, print_parts};
use std::collections::BTreeMap;

pub const MOVE_BUDGET: u32 = 300_000;
pub const OPEN_BUDGET: u32 = 1_800_000;
/// 200 ms at 6 MHz.
pub const LINE: u64 = 1_200_000;
/// The slow line, 100 ms at 6 MHz.
pub const SLOW_LINE: u64 = 600_000;

/// What one open cost and showed.
pub struct Open {
    pub total: u64,
    pub marked: bool,
    /// The pending frame was drawn before the settled one.
    pub slowed: bool,
    pub account: u16,
    pub theorem: usize,
    pub place: u32,
    pub goal: u16,
    pub parts: Vec<(&'static str, u32)>,
}

#[derive(Default)]
pub struct Meter {
    pub theorems: usize,
    pub nodes: usize,
    pub opens: Vec<Open>,
    pub moves: BTreeMap<String, Vec<u32>>,
    /// Per phase: the T-states of each idle call.
    pub calls: BTreeMap<u8, Vec<u32>>,
    pub pops: Vec<u32>,
    pub marks_drawn: usize,
    /// The same theorems' views as proof_view.rs's sequence costs them.
    pub views: BTreeMap<(usize, usize), Spent>,
    /// The labels of the library by statement number, for the worst open.
    pub names: Vec<String>,
}

pub fn percentile(sorted: &[u64], per: usize) -> u64 {
    sorted[(sorted.len() - 1) * per / 100]
}

pub fn report(m: &Meter) {
    println!(
        "theorems {}, nodes {}, opens {}, moves {}, pops {}",
        m.theorems,
        m.nodes,
        m.opens.len(),
        m.moves.values().map(Vec::len).sum::<usize>(),
        m.pops.len()
    );
    let parts: Vec<OpenParts> = m
        .opens
        .iter()
        .map(|o| (o.theorem, o.goal, o.parts.as_slice()))
        .collect();
    if parts.iter().all(|p| !p.2.is_empty()) {
        print_parts(&parts, &m.views);
    }
    let mut all: Vec<u64> = m.opens.iter().map(|o| o.total).collect();
    all.sort_unstable();
    let worst = m.opens.iter().max_by_key(|o| o.total).unwrap();
    let slow = all.iter().filter(|&&t| t > u64::from(OPEN_BUDGET)).count();
    println!(
        "opens, key to settled frame: median {}, p90 {}, p99 {}, worst {} (theorem {}, place {}), over {OPEN_BUDGET} {slow}, with the mark {}",
        percentile(&all, 50),
        percentile(&all, 90),
        percentile(&all, 99),
        worst.total,
        m.names
            .get(worst.theorem)
            .map_or(worst.theorem.to_string(), Clone::clone),
        worst.place + 1,
        m.opens.iter().filter(|o| o.marked).count()
    );
    println!(
        "opens with no pending frame {} of {}, over {SLOW_LINE} with no pending frame {}, under it with one {}",
        m.opens.iter().filter(|o| !o.slowed).count(),
        m.opens.len(),
        m.opens
            .iter()
            .filter(|o| o.total > SLOW_LINE && !o.slowed)
            .count(),
        m.opens
            .iter()
            .filter(|o| o.total <= SLOW_LINE && o.slowed)
            .count()
    );
    let missed = m
        .opens
        .iter()
        .filter(|o| o.total > LINE && !o.marked)
        .count();
    let false_alarm = m
        .opens
        .iter()
        .filter(|o| o.total <= LINE && o.marked)
        .count();
    println!("over {LINE} with no mark {missed}, under it with the mark {false_alarm}");
    let line_account = u16::try_from(LINE / 256).unwrap();
    println!(
        "accounts over the line without the mark {}",
        m.opens
            .iter()
            .filter(|o| o.account > line_account && !o.marked)
            .count()
    );
    for (case, v) in &m.moves {
        let mut v: Vec<u64> = v.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        println!(
            "move {case}: {} median {}, p99 {}, worst {}, over {MOVE_BUDGET} {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 99),
            v[v.len() - 1],
            v.iter().filter(|&&x| x > u64::from(MOVE_BUDGET)).count()
        );
    }
    for (phase, v) in &m.calls {
        let mut v: Vec<u64> = v.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        let mean = v.iter().sum::<u64>() / v.len() as u64;
        println!(
            "phase {phase}: {} calls, mean {mean}, median {}, p99 {}, worst {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 99),
            v[v.len() - 1]
        );
    }
    if !m.pops.is_empty() {
        let mut v: Vec<u64> = m.pops.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        println!(
            "pop to the theorem screen's frame: {} median {}, p99 {}, worst {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 99),
            v[v.len() - 1]
        );
    }
}
