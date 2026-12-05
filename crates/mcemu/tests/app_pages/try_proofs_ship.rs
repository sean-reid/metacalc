//! The sweeps of try_proofs_run.rs over the shipped libraries of `MC_LIBRARIES`. On the stub OS every theorem of prop, pred
//! and ring, ring in five shards of assertions that each end inside the cap of 90 minutes (the blit counter the rigs read is
//! 16 bits, so a shard also keeps under 65,535 blits). On the reference OS a sample of each. Every fourth Aply is taken on a
//! row as soon as the scan has found it when the scan is still at its start; the rest wait for the settled list. Prop is
//! moved wholly by keys; in pred and ring every fifth and every fifteenth theorem is, and elsewhere a row from 12 on is set
//! through the frame's bytes.

use crate::sweep_rig::*;
use crate::try_proofs::*;
use crate::try_proofs_run::*;
use std::ops::Range;
use std::time::Instant;

/// The counts of a run in the order of `Played`'s fields, then the refused steps and the unlisted ones.
#[allow(clippy::too_many_arguments)]
fn tally(counts: [usize; 16], refused: &[(&str, &str, &str)], unlisted: &[(&str, &str)]) -> Played {
    let [
        theorems,
        by_aply,
        by_use,
        past_list,
        soon,
        set,
        goals,
        compared,
        capped,
        empty,
        unknown,
        ellipsis,
        finished,
        not_valid,
        rows_over_32_hyps,
        most_tokens,
    ] = counts;
    Played {
        theorems,
        by_aply,
        by_use,
        past_list,
        soon,
        set,
        goals,
        compared,
        capped,
        empty,
        unknown,
        ellipsis,
        finished,
        not_valid,
        refused: refused
            .iter()
            .map(|r| (r.0.to_string(), r.1.to_string(), r.2.to_string()))
            .collect(),
        refused_unlisted: unlisted
            .iter()
            .map(|r| (r.0.to_string(), r.1.to_string()))
            .collect(),
        rows_over_32_hyps,
        most_tokens,
    }
}

fn play(
    name: &'static str,
    real: bool,
    range: Range<usize>,
    every: usize,
    sample: usize,
) -> Played {
    let sweep = Sweep::shipped(name);
    let all = plans(&sweep, range.clone());
    let plans: Vec<Plan> = all.into_iter().step_by(sample).collect();
    let keyed = |t: usize| t.is_multiple_of(every);
    let rules = Rules {
        keyed: &keyed,
        soon: &|k| k % 4 == 3,
    };
    let start = Instant::now();
    let got = run(&sweep, real, &plans, &rules);
    println!(
        "{name} {range:?} every {sample}: {got:?}, {:?}",
        start.elapsed()
    );
    got
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_stub() {
    let want = tally(
        [
            756, 1790, 641, 43, 15, 0, 2474, 2459, 168, 0, 1, 0, 754, 2, 0, 78,
        ],
        &[],
        &[],
    );
    assert_eq!(play("prop", false, 0..100_000, 1, 1), want);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_stub() {
    let want = tally(
        [
            1125, 3126, 795, 202, 22, 2138, 4123, 4101, 467, 0, 1, 0, 1083, 42, 0, 78,
        ],
        &[],
        &[],
    );
    assert_eq!(play("pred", false, 0..100_000, 5, 1), want);
}

const RING: [Range<usize>; 5] = [0..832, 832..1664, 1664..2496, 2496..2900, 2900..3326];

fn ring_stub(shard: usize, want: Played) {
    assert_eq!(play("ring", false, RING[shard].clone(), 15, 1), want);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_0() {
    ring_stub(
        0,
        tally(
            [
                803, 1915, 663, 48, 17, 1470, 2626, 2609, 182, 0, 1, 0, 801, 2, 0, 78,
            ],
            &[],
            &[],
        ),
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_1() {
    ring_stub(
        1,
        tally(
            [
                786, 2792, 494, 280, 18, 2352, 3566, 3548, 653, 0, 0, 0, 697, 89, 0, 54,
            ],
            &[],
            &[],
        ),
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_2() {
    let refused = [
        ("Not known yet", "opabbii", "BareUnknown"),
        ("Not known yet", "relopabi", "BareUnknown"),
    ];
    ring_stub(
        2,
        tally(
            [
                756, 4264, 264, 612, 23, 3662, 5142, 5119, 1212, 0, 2, 0, 538, 216, 0, 76,
            ],
            &refused,
            &[],
        ),
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_3() {
    let refused = [
        (TOO_LARGE, "tfrlem1", "Heap"),
        (TOO_LARGE, "tfrlem11", "Heap"),
    ];
    let unlisted = [("oprabidw", "Heap")];
    ring_stub(
        3,
        tally(
            [
                371, 2919, 250, 690, 10, 2444, 3862, 3852, 1230, 0, 0, 0, 284, 84, 0, 120,
            ],
            &refused,
            &unlisted,
        ),
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_4() {
    let refused = [
        (TOO_LARGE, "tz7.44-2", "Heap"),
        (TOO_LARGE, "00id", "Heap"),
        (TOO_LARGE, "addrid", "Goals"),
        (TOO_LARGE, "cnegex", "Heap"),
        (TOO_LARGE, "grprcan", "Heap"),
        (TOO_LARGE, "rglcom4d", "Heap"),
        (TOO_LARGE, "ringcom", "Heap"),
    ];
    let unlisted = [("mul02lem1", "Heap"), ("rnglz", "Goals")];
    ring_stub(
        4,
        tally(
            [
                333, 2937, 429, 1043, 11, 2460, 4418, 4407, 1768, 0, 0, 0, 238, 86, 0, 148,
            ],
            &refused,
            &unlisted,
        ),
    );
}

/// The reference OS has every key by the app's keys alone: no theorem has its cursor set through the frame's bytes. Prop and
/// pred are whole, in shards that keep under 65,535 blits; ring is every fourth theorem of three ranges, which is as much
/// as fits 40 minutes a target.
fn real(name: &'static str, range: Range<usize>, sample: usize, want: Played) {
    assert_eq!(play(name, true, range, 1, sample), want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_real() {
    let want = tally(
        [
            756, 1790, 641, 43, 15, 0, 2474, 2459, 168, 0, 1, 0, 754, 2, 0, 78,
        ],
        &[],
        &[],
    );
    real("prop", 0..100_000, 1, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_real_0() {
    let want = tally(
        [
            588, 1333, 523, 23, 13, 0, 1879, 1866, 101, 0, 1, 0, 587, 1, 0, 78,
        ],
        &[],
        &[],
    );
    real("pred", 0..600, 1, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_real_1() {
    let want = tally(
        [
            537, 1793, 272, 179, 8, 0, 2244, 2236, 366, 0, 0, 0, 496, 41, 0, 54,
        ],
        &[],
        &[],
    );
    real("pred", 600..1300, 1, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_real_0() {
    let want = tally(
        [
            398, 1140, 279, 86, 8, 0, 1505, 1497, 209, 0, 0, 0, 376, 22, 0, 78,
        ],
        &[],
        &[],
    );
    real("ring", 0..1664, 4, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_real_1() {
    let want = tally(
        [
            190, 1141, 62, 151, 7, 0, 1354, 1347, 318, 0, 0, 0, 129, 61, 0, 76,
        ],
        &[],
        &[],
    );
    real("ring", 1664..2500, 4, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_real_2() {
    let refused = [(TOO_LARGE, "tfrlem1", "Heap"), (TOO_LARGE, "00id", "Heap")];
    let want = tally(
        [
            175, 1334, 140, 348, 9, 0, 1824, 1815, 627, 0, 0, 0, 129, 44, 0, 120,
        ],
        &refused,
        &[],
    );
    real("ring", 2500..3326, 4, want);
}
