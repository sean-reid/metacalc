use crate::cand::*;
use crate::cand_cost::pin;
use crate::cand_libs::{CAPPED, NAMED};
use crate::library::shipped;
use crate::mirror::Mirror;
use crate::oracle::{Both, status_of};
use crate::rig::*;
use crate::scanlib::Host;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::proof_tree;
use mcpack::mm::{self, Grammar};
use std::collections::BTreeMap;

pub fn at(sorted: &[u32], per_cent: usize) -> u32 {
    sorted[(sorted.len() * per_cent / 100).min(sorted.len() - 1)]
}

/// median, p90, p99, worst of a set of costs.
pub fn spread(costs: &[u32]) -> [u32; 4] {
    let mut v = costs.to_vec();
    v.sort_unstable();
    [at(&v, 50), at(&v, 90), at(&v, 99), *v.last().unwrap()]
}

/// What one sampled goal's list cost, in T-states less the driver's own.
#[derive(Debug, Clone)]
pub struct Listed {
    pub label: String,
    pub step: usize,
    pub total: u32,
    pub to_first: Option<u32>,
    pub to_fourth: Option<u32>,
    pub hits: usize,
    pub tries: usize,
    pub longest_scan: u32,
    pub longest_try: u32,
    pub calls: usize,
}

#[derive(Debug, Default)]
pub struct Survey {
    pub lists: Vec<Listed>,
    pub hit: Vec<u32>,
    pub cap: Vec<u32>,
    pub miss: BTreeMap<u8, Vec<u32>>,
    pub committed_hit: Vec<u32>,
    /// The assertion of each of `committed_hit`.
    pub committed_of: Vec<u16>,
    /// Listed assertions whose committed step the model refuses for distinct variables, as the
    /// dry step that listed them does not check those.
    pub committed_distinct: Vec<u32>,
    pub committed_miss: BTreeMap<u8, Vec<u32>>,
    pub paired_hit: Vec<(u32, u32)>,
    pub scan_calls: Vec<u32>,
    pub depths: BTreeMap<String, usize>,
    /// Inclusive T-states by routine, summed over the tries that were profiled, and their total.
    pub profile: BTreeMap<String, u64>,
    pub profiled_total: u64,
    pub profiled_tries: usize,
}

/// The list the screen's idle slices will build for one goal, driven from here: scan, try, append,
/// until the bound or `limit` hits. The T-states of each call are the call's less the driver's.
#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub term: &'a [u8],
    pub theorem: u16,
    pub goal: u8,
    pub limit: usize,
    pub budget: u16,
    /// The driver's own T-states in every call, taken off.
    pub base: u32,
}

/// The list, its cost and every assertion tried with the status the try gave.
pub type Made = (Vec<(u16, u8)>, Listed, Vec<(u16, u8)>);

pub fn list_goal(eg: &mut Eg, ask: &Ask, survey: &mut Survey) -> Made {
    let Ask {
        term,
        theorem,
        goal,
        limit,
        budget,
        base,
    } = *ask;
    let mut list = Vec::new();
    let (mut next, mut total, mut calls) = (0u16, 0u32, 0usize);
    let mut shape = Listed {
        label: String::new(),
        step: 0,
        total: 0,
        to_first: None,
        to_fourth: None,
        hits: 0,
        tries: 0,
        longest_scan: 0,
        longest_try: 0,
        calls: 0,
    };
    let mut tried: Vec<(u16, u8)> = Vec::new();
    'scan: loop {
        let s = eg.scan_once(term, next, theorem, budget);
        let spent = s.out.tstates - base;
        total += spent;
        calls += 1;
        shape.longest_scan = shape.longest_scan.max(spent);
        survey.scan_calls.push(spent);
        match s.status {
            11 => next = s.next,
            12 => break 'scan,
            0 => {
                next = s.next;
                let profiling = !tried.is_empty() && tried.len().is_multiple_of(101);
                if profiling {
                    eg.profile = Some(crate::profile::Profile::new("try"));
                }
                let out = eg.try_apply(goal, usize::from(s.hl));
                if profiling {
                    for p in eg.profiled.drain(..) {
                        survey.profiled_total += p.total;
                        survey.profiled_tries += 1;
                        for (name, row) in &p.rows {
                            *survey.profile.entry(name.clone()).or_default() += row.inclusive;
                        }
                    }
                }
                let cost = out.tstates - base;
                total += cost;
                calls += 1;
                shape.tries += 1;
                shape.longest_try = shape.longest_try.max(cost);
                let status = out.status();
                tried.push((s.hl, status));
                if status == OK {
                    survey.hit.push(cost);
                } else if is_cap(status) {
                    survey.cap.push(cost);
                } else {
                    survey.miss.entry(status).or_default().push(cost);
                }
                if status == OK || is_cap(status) {
                    list.push((s.hl, out.de as u8));
                    if list.len() == 1 {
                        shape.to_first = Some(total);
                    }
                    if list.len() == 4 {
                        shape.to_fourth = Some(total);
                    }
                    if list.len() == limit {
                        break 'scan;
                    }
                }
            }
            other => panic!("lib_scan status {other}"),
        }
    }
    shape.total = total;
    shape.hits = list.len();
    shape.calls = calls;
    (list, shape, tried)
}

/// The reader keeps the record of the last assertion it read and a second call for it costs nothing,
/// so each measured call is preceded by a read of another.
fn flush_record(eg: &mut Eg) {
    let regs = Regs {
        hl: 0,
        ..Regs::default()
    };
    assert_eq!(eg.rig.call("LIB_RECORD", regs).status(), OK);
}

/// The committed step for the first `hits` listed and for every refused assertion of `tried`.
pub fn committed_beside(
    both: &mut Both,
    goal: u32,
    tried: &[(u16, u8)],
    hits: usize,
    base: u32,
    survey: &mut Survey,
) {
    let mut hit_seen = 0;
    for &(n, status) in tried {
        let listed = status == OK || is_cap(status);
        if listed && (status != OK || hit_seen >= hits) {
            continue;
        }
        let mut want = OK;
        if status == OK {
            hit_seen += 1;
            let stmt = both.mirror.catalog.assertion(usize::from(n)).unwrap();
            let mark = both.trial.mark();
            let model = both.trial.apply(goal, stmt);
            both.trial.rollback(mark);
            want = model.as_ref().map_or_else(status_of, |_| OK);
            assert!(
                want == OK || want == DISTINCT,
                "the model refuses a listed assertion with {want}"
            );
            if want == OK {
                assert_eq!(both.eg.save().status(), OK);
            }
        }
        flush_record(&mut both.eg);
        let try_cost = both.eg.try_apply(goal as u8, usize::from(n)).tstates - base;
        flush_record(&mut both.eg);
        let out = both.eg.apply(goal as u8, usize::from(n));
        let cost = out.tstates - base;
        if status == OK {
            assert_eq!(
                out.status(),
                want,
                "the committed step of a listed assertion {n}"
            );
            if want == OK {
                survey.committed_hit.push(cost);
                survey.committed_of.push(n);
                survey.paired_hit.push((try_cost, cost));
                assert_eq!(both.eg.log_append(LOG_AT, goal as u8 | 0x80, n), OK);
                assert_eq!(both.eg.restore(LOG_AT).status(), OK);
            } else {
                survey.committed_distinct.push(cost);
            }
        } else {
            assert!(out.status() != OK, "a refused try is a refused step");
            survey
                .committed_miss
                .entry(out.status())
                .or_default()
                .push(cost);
        }
    }
}

/// Every ring theorem driven through its proof on both sides, the list built at the sampled goals.
pub fn survey_ring(every: usize, named: &[(&str, usize)], budget: u16, committed: usize) -> Survey {
    let (src, bytes) = shipped("ring");
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog, &bytes);
    let mut eg = Eg::new(&bytes, WS_BELOW);
    eg.watch = false;
    eg.rig.sp = STACK_TOP;
    let base = eg.rig.call("CALL_NOP", Regs::default()).tstates;
    let mut survey = Survey::default();
    let mut machine = Some(eg);
    let mut index = 0usize;
    let mut depths_on = 0usize;
    for theorem in db.theorems() {
        let label = db.stmt(theorem).label.clone();
        let Ok(root) = proof_tree(&db, theorem) else {
            continue;
        };
        let mut both = Both::start_in(machine.take().unwrap(), &mirror, &label)
            .unwrap_or_else(|| panic!("{label} does not start"));
        both.quiet = true;
        both.thorough = false;
        let number = mirror.number(&label) as u16;
        drive(&mut both, &db, root, |both, goal, step| {
            let gi = index;
            index += 1;
            let wanted = named.iter().any(|&(l, s)| l == label && s == step);
            if !gi.is_multiple_of(every) && !wanted {
                return;
            }
            let ctx = format!("{label} step {step}");
            let term = both.eg.goal_term(goal as u8);
            let model: Vec<(u16, u8)> = model_list(both, goal)
                .into_iter()
                .take(200)
                .map(|(n, k)| (n, k as u8))
                .collect();
            let before = kept(&mut both.eg);
            let probing = depths_on.is_multiple_of(8);
            depths_on += 1;
            if probing {
                both.eg.depths = Some(std::mem::take(&mut survey.depths));
            }
            let ask = Ask {
                term: &term,
                theorem: number,
                goal: goal as u8,
                limit: 200,
                budget,
                base,
            };
            let (list, mut shape, tried) = list_goal(&mut both.eg, &ask, &mut survey);
            if probing {
                survey.depths = both.eg.depths.take().unwrap();
            }
            assert_eq!(
                list, model,
                "{ctx}: the list is the model's, in database order"
            );
            shape.label = label.clone();
            shape.step = step;
            assert!(
                kept(&mut both.eg) == before,
                "{ctx}: the list left the session as it was"
            );
            // the committed step beside the tries of this goal, on the tries the list just made
            let tried = &tried[..tried.len().min(60)];
            committed_beside(both, goal, tried, committed, base, &mut survey);
            assert!(
                kept(&mut both.eg) == before,
                "{ctx}: after the committed steps"
            );
            survey.lists.push(shape);
        });
        machine = Some(both.eg);
    }
    survey
}

pub fn print(survey: &Survey) {
    let totals: Vec<u32> = survey.lists.iter().map(|l| l.total).collect();
    println!(
        "goals {}, list T-states median/p90/p99/worst {:?}",
        survey.lists.len(),
        spread(&totals)
    );
    let firsts: Vec<u32> = survey.lists.iter().filter_map(|l| l.to_first).collect();
    let fourths: Vec<u32> = survey.lists.iter().filter_map(|l| l.to_fourth).collect();
    println!(
        "to the first hit {:?} ({} goals), to the fourth {:?} ({} goals)",
        spread(&firsts),
        firsts.len(),
        spread(&fourths),
        fourths.len()
    );
    println!(
        "scan calls {:?} over {}, longest {}",
        spread(&survey.scan_calls),
        survey.scan_calls.len(),
        survey.scan_calls.iter().max().unwrap()
    );
    println!(
        "tries: hit {:?} over {}",
        spread(&survey.hit),
        survey.hit.len()
    );
    if !survey.cap.is_empty() {
        println!(
            "tries: cap {:?} over {}",
            spread(&survey.cap),
            survey.cap.len()
        );
    }
    for (status, v) in &survey.miss {
        println!("tries: miss {status} {:?} over {}", spread(v), v.len());
    }
    println!(
        "committed beside: hit {:?} over {}",
        spread(&survey.committed_hit),
        survey.committed_hit.len()
    );
    println!(
        "committed beside: a hit the model refuses for distinct variables {:?} over {}",
        survey.committed_distinct.iter().max(),
        survey.committed_distinct.len()
    );
    for (status, v) in &survey.committed_miss {
        println!(
            "committed beside: miss {status} {:?} over {}",
            spread(v),
            v.len()
        );
    }
    let t: u64 = survey.paired_hit.iter().map(|p| u64::from(p.0)).sum();
    let c: u64 = survey.paired_hit.iter().map(|p| u64::from(p.1)).sum();
    println!(
        "a try is {:.1} percent of the committed step on the same {} hits",
        100.0 * t as f64 / c as f64,
        survey.paired_hit.len()
    );
    println!(
        "longest try {}, longest scan {}",
        survey.lists.iter().map(|l| l.longest_try).max().unwrap(),
        survey.lists.iter().map(|l| l.longest_scan).max().unwrap()
    );
    println!(
        "hits per list {:?}",
        spread(
            &survey
                .lists
                .iter()
                .map(|l| l.hits as u32)
                .collect::<Vec<_>>()
        )
    );
    println!("depths {:?}", survey.depths);
    let share = |name: &str| {
        100.0 * survey.profile.get(name).copied().unwrap_or(0) as f64 / survey.profiled_total as f64
    };
    println!(
        "profile of {} tries: lib_record {:.1}%, eg_pass_copy {:.1}%, eg_uni {:.1}%, eg_close_equal {:.1}%, eg_rollback {:.1}%, eg_pass_headed {:.1}%, eg_marks {:.1}%",
        survey.profiled_tries,
        share("eg_lib_record"),
        share("eg_pass_copy"),
        share("eg_uni"),
        share("eg_close_equal"),
        share("eg_rollback"),
        share("eg_pass_headed"),
        share("eg_marks")
    );
    let mut rows: Vec<_> = survey.profile.iter().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(*r.1));
    println!("by inclusive: {:?}", &rows[..rows.len().min(14)]);
    let raleqbi = survey
        .lists
        .iter()
        .find(|l| l.label == "raleqbi1dv" && l.step == 1);
    println!("raleqbi1dv step 1: {raleqbi:?}");
    for (label, step) in CAPPED {
        let l = survey
            .lists
            .iter()
            .find(|l| l.label == label && l.step == step)
            .unwrap();
        println!(
            "at the heap cap: {label} step {step}: {} hits of {} tries, {} T-states",
            l.hits, l.tries, l.total
        );
    }
    for (label, step) in NAMED {
        let l = survey
            .lists
            .iter()
            .find(|l| l.label == label && l.step == step)
            .unwrap();
        println!(
            "named: {label} step {step}: {} hits of {} tries, {} T-states, to the first {:?}",
            l.hits, l.tries, l.total, l.to_first
        );
    }
}

#[test]
#[ignore = "needs the built libraries and takes minutes: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_list_of_a_sample_of_ring_goals_is_the_models_and_costs_what_the_figures_say() {
    let mut named: Vec<(&str, usize)> = NAMED.to_vec();
    named.extend(CAPPED);
    let survey = survey_ring(100, &named, BUDGET, 3);
    print(&survey);
    let totals: Vec<u32> = survey.lists.iter().map(|l| l.total).collect();
    let [median, p90, p99, worst] = spread(&totals);
    // Main's totals were 16,604,305, 27,560,256, 38,464,015 and 44,944,860, raleqbi1dv step 1's 17,231,368: the same hits
    // are tried, so the walk is the difference. Of raleqbi1dv's 1,817,451, the 140 tries and the commits are the same
    // work; the entries a call skips or refuses (1,864 of the 2,010 on the walk, at 101 and 187) replace main's compares.
    pin("list, median", median, 16_005_227);
    pin("list, p90", p90, 26_544_641);
    pin("list, p99", p99, 38_343_087);
    pin("list, worst", worst, 40_469_410);
    let raleq = survey
        .lists
        .iter()
        .find(|l| l.label == "raleqbi1dv" && l.step == 1)
        .unwrap();
    pin("list of raleqbi1dv step 1", raleq.total, 15_413_917);
    let firsts: Vec<u32> = survey.lists.iter().filter_map(|l| l.to_first).collect();
    let fourths: Vec<u32> = survey.lists.iter().filter_map(|l| l.to_fourth).collect();
    // Main's first hit came in the first call (80,431 at the median, about the try's 77,539). The first hit is now
    // after the walk of the root's run: raleqbi1dv step 1's is 591,605, the 280,227 of its 944 skipped, 836 refused and 7
    // compared entries (cand_cost), 15 calls of 13,650 at 128 units (204,750), and 106,628 for the hit's try.
    pin("to the first hit, median", spread(&firsts)[0], 261_342);
    pin("to the fourth hit, median", spread(&fourths)[0], 778_037);
    // The tries rose 1.4 to 2.7 percent from main's 77,539, 37,065, 57,363 and 47,879 because a list of 200 is capped and the
    // order puts different assertions in it: larger conclusions are tried first.
    pin("a try that hits, median", spread(&survey.hit)[0], 78_988);
    pin("a try that hits, worst", spread(&survey.hit)[3], 414_254);
    pin(
        "a try that meets a cap, median",
        spread(&survey.cap)[0],
        37_880,
    );
    pin(
        "a try refused for the constructor, median",
        spread(&survey.miss[&90])[0],
        58_920,
    );
    pin(
        "a try refused by the occurs check, median",
        spread(&survey.miss[&91])[0],
        48_551,
    );
    let (_, bytes) = shipped("ring");
    let host = Host::of(&bytes);
    let bare = |n: u16| {
        host.conclusions[usize::from(n)]
            .as_ref()
            .is_some_and(|c| c.len() == 1)
    };
    let (mut bare_cost, mut run_cost) = (Vec::new(), Vec::new());
    for (&n, &cost) in survey.committed_of.iter().zip(&survey.committed_hit) {
        if bare(n) {
            &mut bare_cost
        } else {
            &mut run_cost
        }
        .push(cost);
    }
    // Main's first three hits of a goal were mostly bare-conclusion rules (ax-mp and its kin, lowest numbers); the first
    // three now are entries of the root's run, whose larger conclusions cost more to commit: main's median was 71,427.
    assert_eq!(
        (bare_cost.len(), run_cost.len()),
        (8, 629),
        "the committed hits by kind"
    );
    pin(
        "the committed step beside a bare conclusion, median",
        spread(&bare_cost)[0],
        66_237,
    );
    pin(
        "the committed step beside a run's entry, median",
        spread(&run_cost)[0],
        85_605,
    );
    pin(
        "the committed step beside a hit, median",
        spread(&survey.committed_hit)[0],
        84_881,
    );
    // Main's longest call, at 16 assertions, was 164,707: 22,026 more. Each call reads the run starts, 5,305 of it; the
    // other 16,721 is not found.
    pin(
        "the longest scan call at 128 units",
        *survey.scan_calls.iter().max().unwrap(),
        186_733,
    );
    assert_eq!(survey.depths["EG_TRY"], 14);
    assert_eq!(survey.lists.len(), 220, "the goals of the sample");
    for (label, step) in CAPPED {
        assert!(
            survey
                .lists
                .iter()
                .any(|l| l.label == label && l.step == step),
            "{label} {step}"
        );
    }
}
