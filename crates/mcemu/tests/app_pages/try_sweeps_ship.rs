//! The sweeps of try_sweeps.rs over the shipped libraries of `MC_LIBRARIES`: every assertion of prop, pred and ring and every
//! close of their theorems' own proofs, on the reference OS in ranges that each end inside the cap of 90 minutes, and a
//! sample on the stub OS. The counts are the model's and are asserted exactly.

use crate::sweep_rig::*;
use crate::try_sweeps::*;
use std::ops::Range;

const PROP_KINDS: Kinds = kind(23, 0, 0, [756, 571, 185, 3]);
const PRED_KINDS: Kinds = kind(44, 0, 2, [1125, 797, 328, 7]);
/// Ring in four ranges of assertions, each of which ends inside the cap of 90 minutes.
const RING: [Range<usize>; 4] = [0..832, 832..1664, 1664..2496, 2496..3326];
const RING_KINDS: [Kinds; 4] = [
    kind(29, 0, 0, [803, 601, 202, 3]),
    kind(44, 0, 2, [786, 512, 274, 16]),
    kind(76, 0, 0, [756, 384, 372, 35]),
    kind(126, 0, 0, [704, 333, 371, 88]),
];
const RING_TAKEN: [Taken; 4] = [
    taken(663, 391, 0),
    taken(494, 326, 0),
    taken(264, 187, 0),
    taken(679, 242, 0),
];

const PROP_TALLY: Tally = Tally {
    syntax: 0,
    driven: 756,
    undriven: 0,
    with_closes: 372,
    closes: 641,
    past_log: 0,
    in_group: 0,
    leading: 0,
    with_leading: 0,
    longest_run: 0,
    longest_run_theorem: 0,
    steps: 2474,
};
const PRED_TALLY: Tally = Tally {
    syntax: 2,
    driven: 1125,
    undriven: 0,
    with_closes: 484,
    closes: 795,
    steps: 4123,
    ..PROP_TALLY
};
const RING_TALLY: Tally = Tally {
    syntax: 2,
    driven: 3049,
    undriven: 0,
    with_closes: 1146,
    closes: 2100,
    steps: 19600,
    ..PROP_TALLY
};

fn range_of(name: &'static str, real: bool, range: Range<usize>, want: &Kinds) {
    let sweep = Sweep::shipped(name);
    roots(&sweep, real, &range.collect::<Vec<_>>(), want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_roots_real() {
    range_of("prop", true, 0..779, &PROP_KINDS);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_roots_real() {
    range_of("pred", true, 0..1171, &PRED_KINDS);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_roots_real_0() {
    range_of("ring", true, RING[0].clone(), &RING_KINDS[0]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_roots_real_1() {
    range_of("ring", true, RING[1].clone(), &RING_KINDS[1]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_roots_real_2() {
    range_of("ring", true, RING[2].clone(), &RING_KINDS[2]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_roots_real_3() {
    range_of("ring", true, RING[3].clone(), &RING_KINDS[3]);
}

fn closes_in(name: &'static str, real: bool, range: Range<usize>, want: Taken) {
    let sweep = Sweep::shipped(name);
    assert_eq!(closes_of(&sweep, real, range, &|_| true), want, "{name}");
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_closes_real() {
    closes_in("prop", true, 0..779, taken(641, 372, 0));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_closes_real() {
    closes_in("pred", true, 0..1171, taken(795, 484, 0));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_closes_real_0() {
    closes_in("ring", true, RING[0].clone(), RING_TAKEN[0]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_closes_real_1() {
    closes_in("ring", true, RING[1].clone(), RING_TAKEN[1]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_closes_real_2() {
    closes_in("ring", true, RING[2].clone(), RING_TAKEN[2]);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_closes_real_3() {
    closes_in("ring", true, RING[3].clone(), RING_TAKEN[3]);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn shipped_tallies() {
    for (name, want) in [
        ("prop", PROP_TALLY),
        ("pred", PRED_TALLY),
        ("ring", RING_TALLY),
    ] {
        tally(&Sweep::shipped(name), &want);
    }
}

/// Every 11th assertion and every 13th close of each shipped library, on the stub OS.
const SAMPLE_KINDS: [Kinds; 3] = [
    kind(2, 0, 0, [69, 56, 13, 0]),
    kind(3, 0, 0, [104, 77, 27, 0]),
    kind(24, 0, 0, [279, 175, 104, 8]),
];
const SAMPLE_TAKEN: [Taken; 3] = [taken(50, 50, 0), taken(62, 62, 0), taken(162, 160, 0)];

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn shipped_sample_stub() {
    for (i, name) in ["prop", "pred", "ring"].into_iter().enumerate() {
        let sweep = Sweep::shipped(name);
        roots(&sweep, false, &numbers(&sweep, 11), &SAMPLE_KINDS[i]);
        let got = closes_of(&sweep, false, 0..sweep.len(), &|k| k % 13 == 0);
        assert_eq!(got, SAMPLE_TAKEN[i], "{name}");
    }
}
