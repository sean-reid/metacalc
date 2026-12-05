use crate::cand_survey::spread;
use crate::library::shipped;
use crate::mirror::Mirror;
use crate::rig::*;
use crate::scanlib::*;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive_with;
use mcemu::Reached;
use mcpack::mm::{self, Grammar};

/// T-states from the start of the driver to the instruction at `label`, for one call of lib_scan.
fn until(eg: &mut Eg, block: [u16; 4], term: &[u8], label: &str) -> u32 {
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
    let at = k(label) as u16;
    let page = mcemu::FLASH_TEST_PAGE;
    assert_eq!(
        eg.rig.m.run_to(page, at, 50_000_000),
        Reached::Target,
        "{label}"
    );
    let t = eg.rig.m.clock() - start;
    // finish the call so the machine is left halted
    eg.rig.m.resume(50_000_000);
    t
}

pub fn pin(what: &str, measured: u32, pinned: u32) {
    let (lo, hi) = (u64::from(pinned) * 98 / 100, u64::from(pinned) * 102 / 100);
    println!("{what}: {measured} T-states (pinned {pinned})");
    if pinned == 0 {
        return;
    }
    assert!(
        (lo..=hi).contains(&u64::from(measured)),
        "{what}: {measured} is not within 2 percent of {pinned}"
    );
}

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

    // what one entry costs by its class, on calls of budget 1, which look at the entry at the place
    // and nothing else: the loop's own span, from LSC_LOOP to LSC_LEAVE_BLK
    let span = |eg: &mut Eg, goal: &[u8], k: u16, bound: u16| -> u32 {
        let block = [k, bound, 1, eg.place().arities];
        until(eg, block, goal, "LSC_LEAVE_BLK") - until(eg, block, goal, "LSC_LOOP")
    };
    let (mut skipped, mut refused, mut rejected, mut found, mut bare) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (goal, bound) in [(&median_goal, median_bound), (&worst_goal, worst_bound)] {
        let bound = bound as u16;
        let walk = host.walk(goal);
        let run = host.starts[usize::from(goal[0]) + 1] - host.starts[usize::from(goal[0])];
        for k in (0..walk.len()).step_by(37) {
            let k = k as u16;
            if walk[usize::from(k)] >= bound {
                continue;
            }
            let s = eg.scan_once(goal, k, bound, 8);
            let compared = s.next == k + 1 && s.budget == 0;
            let class = match (compared, s.status == 0, k >= run) {
                (false, _, _) => &mut refused,
                (true, true, false) => &mut found,
                (true, false, false) => &mut rejected,
                (true, _, true) => &mut bare,
            };
            let cost = span(&mut eg, goal, k, bound);
            class.push(cost);
            skipped.push(span(&mut eg, goal, k, 0));
        }
    }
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
    assert!(
        [&skipped, &refused, &rejected, &found, &bare]
            .iter()
            .all(|c| c.len() >= 10),
        "{} {} {} {} {}",
        skipped.len(),
        refused.len(),
        rejected.len(),
        found.len(),
        bare.len()
    );
    let (fixed_goal, fixed_bound) = (&median_goal, median_bound as u16);
    let fixed = {
        let block = [0, fixed_bound, 1, place.arities];
        let one = eg.scan_once(fixed_goal, 0, fixed_bound, 1).out.tstates - base;
        one - (until(&mut eg, block, fixed_goal, "LSC_LEAVE_BLK")
            - until(&mut eg, block, fixed_goal, "LSC_LOOP"))
    };
    println!("the call's fixed part: {fixed} T-states");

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
    pin("setup before the DI", t_di, 0);
    pin("goal copy of 7 bytes", t_zero - t_copy, 218);
    pin("goal copy of 192 bytes", big_copy as u32, 4_658);
    pin("packed arities copied, 64 bytes", t_packed - t_zero, 1_570);
    pin("lib_pack, 123 syntax axioms", pack_cost, 12_284);
    for budget in [32u16, 128, 256] {
        let m = whole(&median_goal, median_bound as u16, budget);
        let w = whole(&worst_goal, worst_bound as u16, budget);
        println!(
            "budget {budget}: median goal {m:?}, the 3,325 assertions {w:?} (total, longest call, calls, hits)"
        );
    }
}
