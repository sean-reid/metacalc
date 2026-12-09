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
        ranks: Vec::new(),
        ..Played::default()
    }
}

/// The run's `soon_*` counts: asked, with room, moved before the landing's scan began, ended before the row; then the last
/// steps that ended in a direct run, those that went pending, and the reopens of a closed proof that went pending.
fn paths(
    mut p: Played,
    [asked, room, moved, ended, direct, pending, reopened]: [usize; 7],
) -> Played {
    (p.soon_asked, p.soon_room, p.soon_moved, p.soon_ended) = (asked, room, moved, ended);
    (p.direct, p.pending, p.reopen_pending) = (direct, pending, reopened);
    p
}

/// The theorems that are not of the provable typecode, which no sweep plays.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn the_unprovable_theorems_are_left_out_of_the_sweeps() {
    for (name, want) in [
        ("prop", &[][..]),
        ("pred", &["weq", "wel"]),
        ("ring", &["weq", "wel"]),
    ] {
        let sweep = Sweep::shipped(name);
        assert_eq!(unprovable(&sweep), want, "{name}");
        assert!(
            plans(&sweep, 0..100_000)
                .iter()
                .all(|p| !want.contains(&p.label.as_str())),
            "{name}: no plan opens on one"
        );
    }
}

/// The rows the Aply steps took, as median, p90, p99 and highest, and the list of them for merging shards.
fn print_ranks(name: &str, ranks: &[usize]) {
    assert!(!ranks.is_empty(), "{name}: no step took a row");
    let mut sorted = ranks.to_vec();
    sorted.sort_unstable();
    let at = |p: usize| sorted[(sorted.len() - 1) * p / 100];
    println!(
        "RANKS {name}: {} steps on a row, median {} p90 {} p99 {} highest {}",
        sorted.len(),
        at(50),
        at(90),
        at(99),
        sorted[sorted.len() - 1]
    );
    println!("RANKLIST {name} {sorted:?}");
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
        visit: None,
        reboot_at: 0,
    };
    let start = Instant::now();
    let mut got = run(&sweep, real, &plans, &rules);
    print_ranks(name, &std::mem::take(&mut got.ranks));
    println!(
        "{name} {range:?} every {sample}: {got:?}, {:?}",
        start.elapsed()
    );
    let ends = plans
        .iter()
        .filter(|p| matches!(p.ending, Ending::Finished | Ending::NotValid))
        .count();
    assert_eq!(
        got.finished, ends,
        "{name}: every proof that ends ends finished"
    );
    assert_eq!(got.not_valid, 0, "{name}: none ends not valid");
    assert!(
        got.direct > 0,
        "{name}: some last step ended in a direct run"
    );
    assert_eq!(
        got.direct + got.pending,
        got.finished,
        "{name}: every last step ended direct or went pending"
    );
    assert!(got.soon > 0, "{name}: some Aply was taken mid-scan");
    assert!(
        got.by_aply > got.soon,
        "{name}: some Aply waited for the settled list"
    );
    assert!(got.past_list > 0, "{name}: some step is past the list");
    assert!(
        got.capped > 0 && got.compared > 0,
        "{name}: full lists were compared"
    );
    assert_eq!(
        got.set > 0,
        !real && every > 1,
        "{name}: cursors set through the frame"
    );
    got
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn prop_stub() {
    let want = paths(
        tally(
            [
                756, 1795, 641, 38, 225, 0, 2474, 2249, 168, 0, 1, 0, 756, 0, 0, 78,
            ],
            &[],
            &[],
        ),
        [448, 419, 0, 194, 756, 0, 0],
    );
    assert_eq!(play("prop", false, 0..100_000, 1, 1), want);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_stub() {
    let want = paths(
        tally(
            [
                1125, 3246, 795, 82, 443, 757, 4123, 3680, 467, 0, 1, 0, 1125, 0, 0, 78,
            ],
            &[],
            &[],
        ),
        [811, 764, 3, 318, 1122, 3, 0],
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
        paths(
            tally(
                [
                    803, 1925, 663, 38, 251, 581, 2626, 2375, 182, 0, 1, 0, 803, 0, 0, 78,
                ],
                &[],
                &[],
            ),
            [481, 450, 0, 199, 803, 0, 0],
        ),
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_1() {
    ring_stub(
        1,
        paths(
            tally(
                [
                    786, 2949, 494, 123, 409, 723, 3566, 3157, 653, 0, 0, 0, 786, 0, 0, 54,
                ],
                &[],
                &[],
            ),
            [737, 719, 15, 295, 781, 5, 0],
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
        paths(
            tally(
                [
                    756, 4575, 264, 301, 567, 1284, 5142, 4575, 1212, 0, 2, 0, 754, 0, 0, 76,
                ],
                &refused,
                &[],
            ),
            [1143, 1130, 39, 524, 724, 30, 0],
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
        paths(
            tally(
                [
                    371, 3223, 250, 386, 348, 1073, 3862, 3514, 1230, 0, 0, 0, 368, 0, 0, 120,
                ],
                &refused,
                &unlisted,
            ),
            [805, 793, 63, 382, 344, 24, 0],
        ),
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_stub_4() {
    let refused = [
        (TOO_LARGE, "tz7.44-2", "Heap"),
        (TOO_LARGE, "00id", "Heap"),
        (TOO_LARGE, "mul02lem1", "Heap"),
        (TOO_LARGE, "addrid", "Goals"),
        (TOO_LARGE, "cnegex", "Heap"),
        (TOO_LARGE, "grprcan", "Heap"),
        (TOO_LARGE, "rglcom4d", "Heap"),
        (TOO_LARGE, "ringcom", "Heap"),
    ];
    let unlisted = [("rnglz", "Goals")];
    ring_stub(
        4,
        paths(
            tally(
                [
                    333, 3543, 429, 437, 343, 1398, 4418, 4075, 1768, 0, 0, 0, 324, 0, 0, 148,
                ],
                &refused,
                &unlisted,
            ),
            [885, 861, 56, 462, 297, 27, 0],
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
    let want = paths(
        tally(
            [
                756, 1795, 641, 38, 225, 0, 2474, 2249, 168, 0, 1, 0, 756, 0, 0, 78,
            ],
            &[],
            &[],
        ),
        [448, 419, 0, 194, 756, 0, 0],
    );
    real("prop", 0..100_000, 1, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_real_0() {
    let want = paths(
        tally(
            [
                588, 1330, 523, 26, 167, 0, 1879, 1712, 101, 0, 1, 0, 588, 0, 0, 78,
            ],
            &[],
            &[],
        ),
        [332, 307, 0, 140, 588, 0, 0],
    );
    real("pred", 0..600, 1, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn pred_real_1() {
    let want = paths(
        tally(
            [
                537, 1916, 272, 56, 252, 0, 2244, 1992, 366, 0, 0, 0, 537, 0, 0, 54,
            ],
            &[],
            &[],
        ),
        [479, 465, 7, 206, 534, 3, 0],
    );
    real("pred", 600..1300, 1, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_real_0() {
    let want = paths(
        tally(
            [
                398, 1193, 279, 33, 150, 0, 1505, 1355, 209, 0, 0, 0, 398, 0, 0, 78,
            ],
            &[],
            &[],
        ),
        [298, 283, 2, 131, 397, 1, 0],
    );
    real("ring", 0..1664, 4, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_real_1() {
    let want = paths(
        tally(
            [
                190, 1210, 62, 82, 141, 0, 1354, 1213, 318, 0, 0, 0, 190, 0, 0, 76,
            ],
            &[],
            &[],
        ),
        [302, 293, 9, 143, 178, 12, 0],
    );
    real("ring", 1664..2500, 4, want);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn ring_real_2() {
    let refused = [(TOO_LARGE, "tfrlem1", "Heap"), (TOO_LARGE, "00id", "Heap")];
    let want = paths(
        tally(
            [
                175, 1514, 140, 168, 169, 0, 1824, 1655, 627, 0, 0, 0, 173, 0, 0, 120,
            ],
            &refused,
            &[],
        ),
        [378, 377, 22, 186, 160, 13, 0],
    );
    real("ring", 2500..3326, 4, want);
}
