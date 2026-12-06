use crate::cand_libs::{CAPPED, NAMED};
use crate::cand_survey::{spread, survey_ring};
use crate::library::shipped;
use crate::mirror::Mirror;
use crate::rig::*;
use crate::scanlib::*;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive_with;
use mcemu::Reached;
use mcpack::mm::{self, Grammar};

/// T-states from the start of the driver to the instruction at the last of `labels`, which the call
/// reaches one after the other, for one call of lib_scan.
fn until_via(eg: &mut Eg, block: [u16; 4], term: &[u8], labels: &[&str]) -> u32 {
    let place = eg.place();
    let mut bytes = Vec::new();
    for w in block {
        bytes.extend(w.to_le_bytes());
    }
    eg.rig.poke(place.block, &bytes);
    eg.rig.poke(place.goal, term);
    let regs = Regs {
        a: 0xA5,
        bc: term.len() as u16,
        de: place.goal,
        hl: place.block,
        ..Regs::default()
    };
    eg.rig.prepare("LIB_SCAN", regs);
    let start = eg.rig.m.clock();
    eg.rig.m.run(eg.rig.label("CALL_ENTRY"), 1);
    let page = mcemu::FLASH_TEST_PAGE;
    for label in labels {
        let at = k(label) as u16;
        assert_eq!(
            eg.rig.m.run_to(page, at, 50_000_000),
            Reached::Target,
            "{label}"
        );
    }
    let t = eg.rig.m.clock() - start;
    // finish the call so the machine is left halted
    eg.rig.m.resume(50_000_000);
    t
}

fn until(eg: &mut Eg, block: [u16; 4], term: &[u8], label: &str) -> u32 {
    until_via(eg, block, term, &[label])
}

pub fn pin(what: &str, measured: u32, pinned: u32) {
    let (lo, hi) = (u64::from(pinned) * 98 / 100, u64::from(pinned) * 102 / 100);
    println!("{what}: {measured} T-states (pinned {pinned})");
    assert!(
        (lo..=hi).contains(&u64::from(measured)),
        "{what}: {measured} is not within 2 percent of {pinned}"
    );
}

/// The bound on a call. At the screen's budget a call takes what its 32 compares take. The rule that holds for the
/// screen is that a key waits at most one idle call, whose worst is pinned on the reference ROM in
/// app_pages/try_scan_cost.rs (LONGEST_OVER_LIST). Here the fixed part of a call for a goal of 192 bytes and the
/// worst compare over the ring's assertions are pinned, so the ceiling built from them and the worst entry is fixed
/// by the pins; the longest calls measured must be at or under it.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn what_a_scan_of_ring_costs_by_assertion_copy_and_whole() {
    let (src, bytes) = shipped("ring");
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let host = Host::of(&bytes);
    let mut eg = Eg::new(&bytes, WS_BELOW);
    eg.watch = false;
    eg.rig.sp = STACK_TOP;
    let base = eg.rig.call("CALL_NOP", Regs::default()).tstates;
    let place = eg.place();
    let mut table = host.arities.clone();
    table.resize(128, 0);
    eg.rig.poke(eg.base + k("EG_ARITY") as u16, &table);
    eg.pack_arities();
    let goal_of = |label: &str, at: usize| -> (Vec<u8>, usize) {
        let theorem = db.find(label).unwrap();
        let (mut got, taken) = (None, std::cell::Cell::new(0usize));
        let _ = drive_with(&catalog, theorem, |t, goal| {
            let step = taken.replace(taken.get() + 1);
            if step == at && got.is_none() {
                let mut term = Vec::new();
                mirror.resolved(
                    t.session().store(),
                    t.session().goal(goal).unwrap().term,
                    &mut term,
                );
                got = Some(term);
            }
        });
        (got.expect("the goal"), catalog.number(theorem).unwrap())
    };
    let (median_goal, median_bound) = goal_of("raleqbi1dv", 1);
    let last = catalog.assertion(host.conclusions.len() - 1).unwrap();
    let (worst_goal, worst_bound) = goal_of(&db.stmt(last).label, 0);
    println!("median goal {median_goal:02X?}, bound {median_bound}; worst bound {worst_bound}");
    assert_eq!(median_goal.len(), 7);
    assert_eq!(
        worst_bound, 3325,
        "the longest range the scan can be asked for"
    );

    // what one entry costs by its class, on calls that look at the entry at the place and nothing
    // else (budget 1; the bound 0 skips it). `leave` is the whole of such a call from the top of
    // the loop to the block's write.
    let leave = |eg: &mut Eg, goal: &[u8], k: u16, bound: u16, budget: u16| -> u32 {
        let block = [k, bound, budget, eg.place().arities];
        until(eg, block, goal, "LSC_LEAVE_BLK") - until(eg, block, goal, "LSC_LOOP")
    };
    // the loop skips entries one by one inside a stretch: 16 more of them cost 16 entries
    const MORE: u16 = 16;
    let (mut skipped, mut refused, mut rejected, mut found, mut bare) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (goal, bound) in [(&median_goal, median_bound), (&worst_goal, worst_bound)] {
        let bound = bound as u16;
        let walk = host.walk(goal);
        let run = host.starts[usize::from(goal[0]) + 1] - host.starts[usize::from(goal[0])];
        for k in (0..walk.len()).step_by(5) {
            let k = k as u16;
            if walk[usize::from(k)] >= bound {
                continue;
            }
            let s = eg.scan_once(goal, k, bound, 8);
            let compared = s.next == k + 1 && s.budget == 0;
            assert_eq!(
                host.class(goal, usize::from(bound), usize::from(k)),
                if compared {
                    Class::Compared
                } else {
                    Class::Refused
                },
                "place {k} of the walk of {goal:02X?}"
            );
            let alone = leave(&mut eg, goal, k, 0, 1);
            let skip = (leave(&mut eg, goal, k, 0, 1 + MORE) - alone) / u32::from(MORE);
            skipped.push(skip);
            if !compared {
                refused.push(skip + leave(&mut eg, goal, k, bound, 1) - alone);
                continue;
            }
            let block = [k, bound, 1, eg.place().arities];
            let top = until(&mut eg, block, goal, "LSC_LOOP");
            let cost = if s.status == 0 {
                until(&mut eg, block, goal, "LSC_LEAVE_BLK") - top
            } else {
                until_via(&mut eg, block, goal, &["LSC_ADV", "LSC_LOOP"]) - top
            };
            match (s.status == 0, k >= run) {
                (true, false) => found.push(cost),
                (false, false) => rejected.push(cost),
                (_, true) => bare.push(cost),
            }
        }
    }
    // the median goal's walk by class, from the model: before its first hit and whole
    let hits = model_hits(&catalog, &mirror.syntax, &median_goal, median_bound);
    let first = usize::from(host.place(&median_goal, usize::from(hits[0])));
    let all: Vec<Class> = (0..host.walk(&median_goal).len())
        .map(|p| host.class(&median_goal, median_bound, p))
        .collect();
    let by_class = |classes: &[Class]| {
        [Class::Skipped, Class::Refused, Class::Compared]
            .map(|c| classes.iter().filter(|&&x| x == c).count())
    };
    println!(
        "the median goal: first hit {} at place {first}; before it and in the whole walk (skipped, refused, compared) {:?} and {:?}, {} hits",
        hits[0],
        by_class(&all[..=first]),
        by_class(&all),
        hits.len()
    );
    // calls to the first hit by the header's budget rule: an entry costs 1 unit, or 8 compared, and a call
    // looks at its first entry whatever is left
    let calls_to_first = |budget: usize| {
        let (mut calls, mut left) = (1, budget);
        for (at, class) in all[..=first].iter().enumerate() {
            let cost = if *class == Class::Compared { 8 } else { 1 };
            if at > 0 && left < cost {
                calls += 1;
                left = budget;
            }
            left = left.saturating_sub(cost);
        }
        calls
    };
    println!(
        "the first hit comes in call {} at 256 units and {} at 128",
        calls_to_first(256),
        calls_to_first(128)
    );
    assert_eq!(
        calls_to_first(256),
        8,
        "the idle calls to the first row on the screen"
    );
    assert_eq!(
        by_class(&all[..=first]),
        [944, 836, 7],
        "before the first hit"
    );
    assert_eq!(by_class(&all), [998, 866, 146], "the whole walk");
    println!(
        "cases: {} skipped, {} refused, {} rejected, {} found, {} bare",
        skipped.len(),
        refused.len(),
        rejected.len(),
        found.len(),
        bare.len()
    );
    assert_eq!(
        [
            skipped.len(),
            refused.len(),
            rejected.len(),
            found.len(),
            bare.len()
        ],
        [605, 533, 14, 46, 12],
        "the cases of each class in every fifth place of the two walks"
    );
    let medians: Vec<u32> = [&skipped, &refused, &rejected, &found, &bare]
        .iter()
        .map(|costs| spread(costs)[0])
        .collect();
    for (what, costs) in [
        ("skipped for the bound", &skipped),
        ("refused by its bytes", &refused),
        ("compared and rejected", &rejected),
        ("compared and found", &found),
        ("a bare entry compared", &bare),
    ] {
        println!(
            "{what}: {:?} over {} (median, 90th, 99th, longest)",
            spread(costs),
            costs.len()
        );
    }
    for (what, median, pinned) in [
        ("an entry skipped for the bound", medians[0], 101),
        ("an entry refused by its bytes", medians[1], 187),
        ("an entry compared and rejected", medians[2], 3_962),
        ("an entry compared and found", medians[3], 4_779),
        ("a bare entry compared", medians[4], 4_625),
    ] {
        pin(what, median, pinned);
    }
    assert!(
        medians[0] <= 300,
        "an entry skipped for the bound: {}",
        medians[0]
    );
    assert!(
        medians[1] <= 400,
        "an entry refused by its bytes: {}",
        medians[1]
    );
    let (fixed_goal, fixed_bound) = (&median_goal, median_bound as u16);
    let fixed = {
        let one = eg.scan_once(fixed_goal, 0, 0, 1).out.tstates - base;
        one - leave(&mut eg, fixed_goal, 0, 0, 1)
    };
    let block = [0, fixed_bound, 1, place.arities];
    let mut last = 0;
    let mut stages = Vec::new();
    for label in [
        "LSC_START",
        "LSC_VEND",
        "LSC_RUNS",
        "LSC_RTOPS",
        "LSC_INWALK",
        "LSC_CUR",
        "LSC_KDONE",
        "LSC_DI",
        "LSC_LOOP",
    ] {
        let t = until(&mut eg, block, fixed_goal, label);
        stages.push((label, t - last));
        last = t;
    }
    println!("the call's fixed part: {fixed} T-states; setup by stage {stages:?}");
    pin("the call's fixed part", fixed, 13_650);

    // the copies, the setup before them and the stretch with interrupts off
    let bound = median_bound as u16;
    let block = [0, bound, 1, place.arities];
    let t_di = until(&mut eg, block, &median_goal, "LSC_DI") - base;
    let t_copy = until(&mut eg, block, &median_goal, "LSC_COPY");
    let t_zero = until(&mut eg, block, &median_goal, "LSC_ZERO");
    let t_packed = until(&mut eg, block, &median_goal, "LSC_PACKED");
    let t_loop = until(&mut eg, block, &median_goal, "LSC_LOOP");
    let big: Vec<u8> = {
        let mut g = vec![0u8; 190];
        g.extend([0xFF, 3]);
        g
    };
    let big_copy =
        (until(&mut eg, block, &big, "LSC_ZERO") - until(&mut eg, block, &big, "LSC_COPY")) as i64;
    println!(
        "setup to the DI {t_di}; goal copy of 7 bytes {}, of 192 bytes {big_copy}; the packed arities copied {}; to the loop {}",
        t_zero - t_copy,
        t_packed - t_zero,
        t_loop - t_copy
    );
    let pack_cost = eg.pack_arities().tstates - base;
    let mut whole = |goal: &[u8], bound: u16, budget: u16| -> (u32, u32, u32, usize) {
        let (mut next, mut total, mut calls, mut longest, mut found) =
            (0u16, 0u32, 0usize, 0u32, 0usize);
        loop {
            assert!(
                calls <= 2 * usize::from(bound) + 4,
                "lib_scan did not reach its end below {bound}: next is {next}"
            );
            let s = eg.scan_once(goal, next, bound, budget);
            total += s.out.tstates - base;
            longest = longest.max(s.out.tstates - base);
            calls += 1;
            match s.status {
                0 => {
                    found += 1;
                    next = s.next;
                }
                11 => next = s.next,
                12 => return (total, longest, calls as u32, found),
                other => panic!("status {other}"),
            }
        }
    };
    pin("setup before the DI", t_di, 11_179);
    pin("goal copy of 7 bytes", t_zero - t_copy, 218);
    pin("goal copy of 192 bytes", big_copy as u32, 4_658);
    pin("packed arities copied, 64 bytes", t_packed - t_zero, 1_570);
    pin("lib_pack, 123 syntax axioms", pack_cost, 12_284);
    let longest_run = (0..host.arities.len())
        .max_by_key(|&s| host.starts[s + 1] - host.starts[s])
        .unwrap();
    let label = &db
        .stmt(
            catalog
                .assertion(usize::from(host.syntax[longest_run]))
                .unwrap(),
        )
        .label;
    assert_eq!(label, "wi", "the syntax axiom with the longest run");
    let mut run_goal = vec![longest_run as u8];
    for id in 0..host.arities[longest_run] {
        run_goal.extend([0xFF, id]);
    }
    let run = host.starts[longest_run + 1] - host.starts[longest_run];
    let mut longest_walk = 0;
    for budget in [32u16, 128, 256] {
        let m = whole(&median_goal, median_bound as u16, budget);
        let r = whole(&run_goal, worst_bound as u16, budget);
        println!(
            "budget {budget}: median goal {m:?}, the longest run ({run} entries) with the bound at {worst_bound} {r:?} (total, longest call, calls, hits)"
        );
        if budget == 256 {
            pin("whole walk of the median goal at 256 units", m.0, 2_928_352);
            pin(
                "whole walk of the longest run at 256 units",
                r.0,
                34_821_003,
            );
            longest_walk = m.1.max(r.1);
            pin("the longest call at 256 units", longest_walk, 66_366);
        }
    }

    // The ceiling of a call is the fixed part of a goal of 192 bytes plus the larger of 256 refused entries at
    // the worst cost of one and 32 compares at the worst compare. A compare that fits runs the whole tree, so
    // the worst compare is the longest one over every assertion of ring taken as the goal that is its own
    // conclusion.
    let fixed_192 = {
        let one = eg.scan_once(&big, 0, 0, 1).out.tstates - base;
        one - leave(&mut eg, &big, 0, 0, 1)
    };
    let mut own = Vec::new();
    for (m, conclusion) in host.conclusions.iter().enumerate() {
        let Some(goal) = conclusion else { continue };
        let last = m + 1 == host.conclusions.len();
        if last || !goal_ok(&host, goal) || !host.walk(goal).contains(&(m as u16)) {
            continue;
        }
        let (k, bound) = (host.place(goal, m), m as u16 + 1);
        let found = eg.scan_once(goal, k, bound, 1);
        assert_eq!((found.status, found.hl), (0, m as u16), "assertion {m}");
        let block = [k, bound, 1, place.arities];
        own.push(
            until(&mut eg, block, goal, "LSC_LEAVE_BLK") - until(&mut eg, block, goal, "LSC_LOOP"),
        );
    }
    assert!(own.len() >= 3_000, "{} assertions compared", own.len());
    let worst = |costs: &[u32]| spread(costs)[3];
    let entry = worst(&skipped).max(worst(&refused));
    pin("the call's fixed part for 192 bytes", fixed_192, 82_954);
    pin(
        "the worst compare over the ring's assertions",
        worst(&own),
        26_058,
    );
    let compare = worst(&own)
        .max(worst(&rejected))
        .max(worst(&found))
        .max(worst(&bare));
    let ceiling = fixed_192 + (256 * entry).max(32 * compare);
    println!(
        "{} own conclusions compared, the worst {}; worst entry {entry}, worst compare {compare}, fixed part for 192 bytes {fixed_192}: a call at 256 units costs {ceiling} T-states at most, {} ms at 6 MHz",
        own.len(),
        worst(&own),
        ceiling / 6_000
    );
    let mut named: Vec<(&str, usize)> = NAMED.to_vec();
    named.extend(CAPPED);
    let survey = survey_ring(100, &named, 256, 3);
    let longest_survey = *survey.scan_calls.iter().max().unwrap();
    println!(
        "the longest call at 256 units: {longest_survey} over the survey's {} goals and {} calls, {longest_walk} over the walks of the median goal and of the run of wi",
        survey.lists.len(),
        survey.scan_calls.len()
    );
    pin(
        "the longest call at 256 units over the survey",
        longest_survey,
        330_460,
    );
    assert!(
        longest_survey.max(longest_walk) <= ceiling,
        "a call at 256 units cost {} T-states, past the {ceiling} 256 units can buy",
        longest_survey.max(longest_walk)
    );
}
