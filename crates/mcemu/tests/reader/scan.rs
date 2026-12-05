use crate::damaged::offset_of;
use crate::isolation::prime;
use crate::scanlib::*;
use crate::sections::pack_with_sections;
use crate::support::*;
use mcpack::library::{CHUNK, TREES};

/// Expressions over four variables from a seed, as source text.
fn expr(seed: &mut u64, depth: usize) -> String {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let pick = (*seed >> 33) % 8;
    let var = ["p", "q", "r", "s"][((*seed >> 40) % 4) as usize];
    match (pick, depth) {
        (0 | 1, 1..) => format!("( {} -> {} )", expr(seed, depth - 1), expr(seed, depth - 1)),
        (2, 1..) => format!("-. {}", expr(seed, depth - 1)),
        (3, 1..) => format!("( {} & {} )", expr(seed, depth - 1), expr(seed, depth - 1)),
        (4, _) => "T.".to_string(),
        _ => var.to_string(),
    }
}

/// `count` axioms of random shapes and hypotheses, a syntax axiom with its own constant after
/// every 40th and `extra` more at the start, so the table's length and the sections' places move.
pub fn scan_library(count: usize, extra: usize) -> Vec<u8> {
    pack_with_sections(&scan_source(count, extra))
}

/// The source of `scan_library`.
pub fn scan_source(count: usize, extra: usize) -> String {
    let mut src = String::from("$c wff |- ( ) -> & -. T. $.\n$v p q r s $.\n");
    src += "wp $f wff p $.\nwq $f wff q $.\nwr $f wff r $.\nws $f wff s $.\n";
    src += "wn $a wff -. p $.\nwi $a wff ( p -> q ) $.\nwa $a wff ( p & q ) $.\nwt $a wff T. $.\n";
    let mut seed = 12345u64;
    let mut kinds = 0;
    let mut constants = String::new();
    let mut body = String::new();
    for i in 0..count + extra {
        if i < extra || i % 40 == 39 {
            constants += &format!(" K{kinds}");
            body += &format!("wk{kinds} $a wff K{kinds} $.\nax-k{kinds} $a |- K{kinds} $.\n");
            kinds += 1;
            continue;
        }
        let mut hyps = String::new();
        for h in 0..i % 3 {
            hyps += &format!("h{h}-{i} $e |- {} $.\n", expr(&mut seed, 3));
        }
        let depth = 2 + i % 3;
        body += &format!(
            "${{\n{hyps}ax-{i} $a |- {} $.\n$}}\n",
            expr(&mut seed, depth)
        );
    }
    src = src.replacen("$c wff", &format!("$c{constants} wff"), 1);
    src + &body
}

/// The rows of the trees section that cross the end of a chunk: (row number, bytes before the end).
pub fn straddling(bytes: &[u8]) -> Vec<(usize, usize)> {
    let host = Host::of(bytes);
    let at = offset_of(bytes, TREES) as usize + 2 + 3 * host.arities.len();
    (0..host.conclusions.len())
        .filter_map(|m| {
            let row = at + 4 * m;
            let before = CHUNK - row % CHUNK;
            (before < 4).then_some((m, before))
        })
        .collect()
}

#[test]
fn lib_scan_finds_what_the_header_rule_accepts_in_order_over_a_library_that_crosses_chunks() {
    let bytes = scan_library(4300, 0);
    let host = Host::of(&bytes);
    let count = host.conclusions.len();
    assert!(
        count > 4300 && bytes.len() > 4 * CHUNK,
        "{count} {}",
        bytes.len()
    );
    {
        let at = offset_of(&bytes, TREES) as usize + 2 + 3 * host.arities.len();
        let row = |m: usize| {
            u32::from_le_bytes(bytes[at + 4 * m..at + 4 * m + 4].try_into().unwrap()) as usize
        };
        for m in 3488..3493 {
            println!(
                "row {m} = {} chunk {} off {}",
                row(m),
                row(m) / CHUNK,
                row(m) % CHUNK
            );
        }
        println!("table at {at}, section at {}", offset_of(&bytes, TREES));
    }
    let mut rig = Rig::with_library(&bytes);
    rig.open_ok();
    let bound = (count - 1) as u16;
    let mut goals = Vec::new();
    for m in (0..count).step_by(331) {
        if let Some(tree) = &host.conclusions[m] {
            goals.extend(goals_from(&host, tree, 3));
        }
    }
    assert_eq!(goals.len(), 47, "goals of every 331st assertion");
    let mut hits = 0;
    for goal in goals.iter().filter(|g| goal_ok(&host, g)) {
        let want = host.expected(goal, usize::from(bound));
        let (got, _) = rig.scan_all(READER, goal, Some(&host.arities), bound, 700);
        assert_eq!(got, want, "goal {goal:02X?}");
        hits += got.len();
    }
    assert_eq!(hits, 60212, "the candidates the scans find");
}

pub fn primed(bytes: &[u8]) -> Rig {
    let mut rig = Rig::with_library(bytes);
    rig.m.out_port(5, 0);
    prime(&mut rig);
    rig.open_ok();
    rig
}

/// A handful of goals over the library: whole conclusions and conclusions with an unknown.
pub fn some_goals(host: &Host, every: usize) -> Vec<Vec<u8>> {
    let mut goals = Vec::new();
    for m in (0..host.conclusions.len()).step_by(every) {
        if let Some(tree) = &host.conclusions[m] {
            goals.extend(goals_from(host, tree, 3));
        }
    }
    goals.retain(|g| goal_ok(host, g));
    goals
}

/// The goal, the assertion it first fits and the total it fits below `bound`, for a goal with a
/// few hits.
pub fn goal_with_hits(host: &Host, bound: usize, at_least: usize) -> (Vec<u8>, Vec<u16>) {
    for goal in some_goals(host, 7) {
        let want = host.expected(&goal, bound);
        if want.len() >= at_least {
            return (goal, want);
        }
    }
    panic!("no goal with {at_least} hits");
}

#[test]
fn a_hit_on_the_last_budgeted_entry_is_found_and_one_unit_less_is_more_then_found() {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    let bound = 290u16;
    let mut rig = primed(&bytes);
    let (goal, want) = goal_with_hits(&host, usize::from(bound), 4);
    let walk = host.walk(&goal);
    let place = |n: u16| walk.iter().position(|&w| w == n).unwrap() as u16;
    for from in [
        0u16,
        place(want[0]) + 1,
        place(want[1]) + 1,
        place(want[1]) + 6,
    ] {
        let hit = *want
            .iter()
            .find(|&&h| place(h) >= from)
            .expect("a hit after the start");
        let call = |rig: &mut Rig, budget: u16, table: Option<&[u8]>| {
            rig.scan_call(
                READER,
                [from, bound, budget, ARITIES_AT],
                &goal,
                table,
                None,
            )
        };
        let needed = (1..600u16)
            .find(|&b| call(&mut rig, b, Some(&host.arities)).status == ST_OK)
            .expect("the hit is found within 600 units");
        let on = call(&mut rig, needed, None);
        assert_eq!(
            (on.status, on.hl, on.next, on.budget),
            (ST_OK, hit, place(hit) + 1, 0),
            "budget {needed}"
        );
        if needed == 1 {
            assert_eq!(
                place(hit),
                from,
                "only the first entry is looked at on 1 unit"
            );
        } else {
            assert!(
                needed >= LSC_COMPARE + place(hit) - from,
                "a compared entry takes 8 and every one before it at least 1: {needed}"
            );
        }
        if needed > 1 {
            let short = call(&mut rig, needed - 1, None);
            assert_eq!(
                (short.status, short.next, short.budget),
                (ST_MORE, place(hit), LSC_COMPARE - 1),
                "budget {}",
                needed - 1
            );
        }
        let after = rig.scan_call(
            READER,
            [place(hit), bound, 1, ARITIES_AT],
            &goal,
            None,
            None,
        );
        assert_eq!(
            (after.status, after.hl),
            (ST_OK, hit),
            "the next call finds it"
        );
        let spare = call(&mut rig, needed + 40, None);
        let cost = if needed == 1 { LSC_COMPARE } else { needed };
        assert_eq!(
            (spare.status, spare.budget),
            (ST_OK, needed + 40 - cost),
            "the block keeps the budget left"
        );
    }
}

/// What a compared entry costs in units of budget.
pub const LSC_COMPARE: u16 = 8;

pub const ARITIES_AT: u16 = READER.arities;

#[test]
fn the_bound_is_not_looked_at_and_a_scan_to_it_ends() {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    let mut rig = primed(&bytes);
    let (goal, want) = goal_with_hits(&host, 290, 3);
    let hit = *want.iter().max().unwrap();
    let to =
        |rig: &mut Rig, bound: u16| rig.scan_all(READER, &goal, Some(&host.arities), bound, 9).0;
    let below: Vec<u16> = want.iter().copied().filter(|&n| n < hit).collect();
    assert_eq!(to(&mut rig, hit), below, "a hit at the bound is not found");
    assert_eq!(to(&mut rig, hit + 1), want, "one past it is");
    assert_eq!(to(&mut rig, 0), Vec::<u16>::new(), "every entry is skipped");
    let sum = host.walk(&goal).len() as u16;
    let end = rig.scan_call(READER, [sum, 290, 5, ARITIES_AT], &goal, None, None);
    assert_eq!(
        (end.status, end.next, end.budget),
        (ST_END, sum, 5),
        "next at the end of the walk ends at once"
    );
}

#[test]
fn every_syntax_axiom_that_passes_the_structural_rule_is_rejected_by_number() {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    let mut rig = primed(&bytes);
    let bound = (host.conclusions.len() - 1) as u16;
    let mut passed = 0;
    for &n in &host.syntax {
        let tree = host.conclusions[usize::from(n)]
            .clone()
            .expect("a syntax axiom has a tree");
        assert!(
            goal_ok(&host, &tree) && host.fits(&tree, &tree),
            "syntax axiom {n}"
        );
        let (found, _) = rig.scan_all(READER, &tree, Some(&host.arities), bound, 400);
        assert!(!found.contains(&n), "syntax axiom {n} is found");
        assert_eq!(found, host.expected(&tree, usize::from(bound)));
        passed += 1;
    }
    assert_eq!(passed, 11, "syntax axioms that pass the structural rule");
    let unusable = host
        .conclusions
        .iter()
        .take(usize::from(bound))
        .filter(|c| c.is_none())
        .count();
    assert_eq!(unusable, 0, "every statement of this library has a tree");
}
