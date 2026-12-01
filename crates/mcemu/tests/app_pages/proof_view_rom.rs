//! Every goal of prop, pred and ring through the app's far entries on the reference OS, as
//! proof_view does on the stub, ignored in the default run: the counts per library and kind, a
//! sample of frames, and what the whole sequence of each view costs at 6 MHz.

use crate::list_real::RING;
use crate::list_rig::Lister;
use crate::proof_view::*;

const LIMITS: [u64; 2] = [1_800_000, 6_000_000];

/// The whole sequence of every view at 6 MHz: median, p90, p99 and worst in T-states, and how many
/// views pass 1,800,000 and 6,000,000, for prop, then pred, then ring.
const COSTS: [([u64; 4], [usize; 2]); 3] = [
    ([198_478, 347_401, 782_026, 1_792_306], [0, 0]),
    ([230_536, 543_560, 1_339_808, 2_374_697], [9, 0]),
    ([443_042, 1_501_538, 3_595_531, 10_578_460], [1320, 19]),
];

/// fm_fit_each, fm_draw of the goal and fm_draw of a subgoal's line over every view, cumulative as
/// the stages are: median, p99 and worst in T-states, for prop, then pred, then ring.
const PARTS: [[[u64; 3]; 3]; 3] = [
    [
        [15_211, 176_419, 757_721],
        [18_313, 53_532, 78_046],
        [18_038, 27_051, 33_824],
    ],
    [
        [16_609, 273_543, 757_721],
        [20_309, 61_024, 82_765],
        [18_558, 27_553, 33_824],
    ],
    [
        [44_673, 897_810, 3_157_826],
        [28_210, 78_628, 98_899],
        [21_005, 32_723, 51_158],
    ],
];

/// What each library's views gave, cumulative as the stages are: prop, then pred with prop's
/// theorems, then ring with both.
const COUNTS: [Counts; 3] = [
    Counts {
        theorems: 756,
        refused: 0,
        views: 2782,
        replaced: 1074,
        hypotheses: 952,
        roots: 756,
        whole: 2782,
        left_out: 0,
        statements_left_out: 0,
        trimmed: 0,
        put_refused: 0,
        tokens: 57387,
        nodes: 29363,
    },
    Counts {
        theorems: 1125,
        refused: 2,
        views: 4558,
        replaced: 2186,
        hypotheses: 1247,
        roots: 1125,
        whole: 4558,
        left_out: 0,
        statements_left_out: 0,
        trimmed: 0,
        put_refused: 0,
        tokens: 107033,
        nodes: 62290,
    },
    Counts {
        theorems: 3049,
        refused: 2,
        views: 20000,
        replaced: 13871,
        hypotheses: 3080,
        roots: 3049,
        whole: 19998,
        left_out: 2,
        statements_left_out: 4,
        trimmed: 2,
        put_refused: 1,
        tokens: 775285,
        nodes: 507560,
    },
];

fn add(a: &Counts, b: &Counts) -> Counts {
    Counts {
        theorems: a.theorems + b.theorems,
        refused: a.refused + b.refused,
        views: a.views + b.views,
        replaced: a.replaced + b.replaced,
        hypotheses: a.hypotheses + b.hypotheses,
        roots: a.roots + b.roots,
        whole: a.whole + b.whole,
        left_out: a.left_out + b.left_out,
        statements_left_out: a.statements_left_out + b.statements_left_out,
        trimmed: a.trimmed + b.trimmed,
        put_refused: a.put_refused + b.put_refused,
        tokens: a.tokens + b.tokens,
        nodes: a.nodes + b.nodes,
    }
}

fn percentile(sorted: &[u64], per: usize) -> u64 {
    sorted[(sorted.len() - 1) * per / 100]
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn every_goal_of_prop_pred_and_ring_is_put_and_built_as_the_model_has_it_and_costs_this_much() {
    let dir = std::env::var("MC_LIBRARIES").unwrap();
    let end = |name: &str| {
        let b = std::fs::read(format!("{dir}/{name}.mclib")).unwrap();
        usize::from(u16::from_le_bytes([b[14], b[15]]))
    };
    let (prop, pred) = (end("prop"), end("pred"));
    let mut list = Lister::on_rom(RING);
    let bytes = list.built.library.clone().unwrap();
    let env = Env::new(&bytes);
    let app = &mut list.run.shell.app;
    let mut total = Counts::default();
    let mut stages = Vec::new();
    let (mut sizes, mut costs) = (Sizes::new(), Costs::default());
    for (stage, (name, range, want)) in [
        ("prop", 0..prop, &COUNTS[0]),
        ("pred", prop..pred, &COUNTS[1]),
        ("ring", pred..usize::MAX, &COUNTS[2]),
    ]
    .into_iter()
    .enumerate()
    {
        let part = every_goal(app, &env, range, &mut sizes, &mut costs);
        total = add(&total, &part);
        println!("{name}: {total:?}");
        stages.push((name, add(&total, &Counts::default()), want));
        let below = |n: usize| match name {
            "prop" => n < prop,
            "pred" => n < pred,
            _ => true,
        };
        let mut picked: Sizes = sizes.iter().copied().filter(|v| below(v.1)).collect();
        let picked = sample(&mut picked);
        let drawn = frames_of(app, &env, &picked);
        println!("{name}: {drawn} sampled views drawn as the model draws them");
        let mut v: Vec<u64> = costs
            .whole
            .iter()
            .filter(|c| below(c.1))
            .map(|c| c.0)
            .collect();
        v.sort_unstable();
        let worst = costs.whole.iter().filter(|c| below(c.1)).max().unwrap();
        let over: Vec<usize> = LIMITS
            .iter()
            .map(|&l| v.iter().filter(|&&x| x > l).count())
            .collect();
        println!(
            "{name}: {} views, whole sequence median {}, p90 {}, p99 {}, worst {} ({} goal {}), over 1.8M {}, over 6M {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 90),
            percentile(&v, 99),
            worst.0,
            env.ring.labels[worst.1],
            worst.2,
            over[0],
            over[1]
        );
        for (what, mut each) in [
            ("fm_drop", costs.drop.clone()),
            ("fm_put, mean per view", costs.puts.clone()),
            ("fm_trim", costs.trims.clone()),
            ("fm_fit_each", costs.fit.clone()),
            ("fm_draw of the goal", costs.goal_draw.clone()),
            ("fm_draw of a subgoal's line", costs.row_draw.clone()),
        ] {
            if each.is_empty() {
                println!("{name} so far: {what}: no calls");
                continue;
            }
            each.sort_unstable();
            println!(
                "{name} so far: {what}: {} calls, median {}, p90 {}, p99 {}, worst {}, over 200,000 {}, over 1,200,000 {}",
                each.len(),
                percentile(&each, 50),
                percentile(&each, 90),
                percentile(&each, 99),
                each[each.len() - 1],
                each.iter().filter(|&&x| x > 200_000).count(),
                each.iter().filter(|&&x| x > 1_200_000).count()
            );
        }
        for (k, (what, each)) in [
            ("fm_fit_each", &costs.fit),
            ("fm_draw of the goal", &costs.goal_draw),
            ("fm_draw of a subgoal's line", &costs.row_draw),
        ]
        .into_iter()
        .enumerate()
        {
            let mut each = each.clone();
            assert!(!each.is_empty(), "{name}: {what} was measured");
            each.sort_unstable();
            let got = [
                percentile(&each, 50),
                percentile(&each, 99),
                each[each.len() - 1],
            ];
            for (g, w) in got.iter().zip(PARTS[stage][k]) {
                assert!(
                    g.abs_diff(w) <= w / 50,
                    "{name}: {what} {g} against {w} within 2 percent"
                );
            }
        }
        let got = [
            percentile(&v, 50),
            percentile(&v, 90),
            percentile(&v, 99),
            worst.0,
        ];
        for (g, w) in got.iter().zip(COSTS[stage].0) {
            assert!(
                g.abs_diff(w) <= w / 50,
                "{name}: {g} against {w} within 2 percent"
            );
        }
        assert_eq!(over[..], COSTS[stage].1, "{name}: views over 1.8M and 6M");
    }
    if let Ok(dump) = std::env::var("MC_COST_DUMP") {
        let mut out = String::new();
        for (t, n, f) in &costs.fits {
            out += &format!("fit,{t},{n},{f}\n");
        }
        for (t, n, f) in &costs.node_calls {
            out += &format!("nodes,{t},{n},{f}\n");
        }
        std::fs::write(dump, out).unwrap();
    }
    for (name, got, want) in stages {
        assert_eq!(&got, want, "{name}: counts up to this stage");
    }
}
