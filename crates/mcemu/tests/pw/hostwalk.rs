//! The host walk in mcpack against the Z80's: the same status for every proof the tests build
//! to be refused, for every theorem of the fixtures and of the shipped libraries, and for proofs
//! that have two faults, where the order of the header decides.

use crate::host::*;
use crate::libs::{LIBRARIES, shipped};
use crate::limits::{hypotheses, one, references};
use crate::proofs::*;
use crate::rig::*;
use crate::state::exits;
use crate::support::*;
use mcpack::library::{decode, walk};
use std::collections::BTreeMap;

/// The host walk's status: 0 for a table.
fn host_status(bytes: &[u8], n: usize, tc: u8) -> u8 {
    match walk(bytes, n, tc) {
        Ok(_) => 0,
        Err(refusal) => refusal.status(),
    }
}

/// What the Z80 and the host answer for theorem `n` of `bytes`, with `tc` as the provable
/// typecode: both statuses, and for a walk that ends in a table, both tables.
fn both(bytes: &[u8], n: u16, tc: u8) -> (u8, u8) {
    let mut rig = opened(bytes);
    rig.seed_result();
    let out = rig.shape(n, tc);
    let host = host_status(bytes, usize::from(n), tc);
    if out.status() == ST_OK {
        let z = read_table(&mut rig);
        let h = walk(bytes, usize::from(n), tc).expect("a table");
        assert_eq!(z, h, "theorem {n}: the table");
        assert_eq!(
            rig.result(),
            Counts {
                steps: h.steps,
                goals: h.rows.len() as u8,
                links: h.links,
                total: h.total
            },
            "theorem {n}: the block"
        );
    }
    (out.status(), host)
}

/// The statuses of `exits()` that a proof does not decide: the reader refuses a closed library or
/// a block in the wrong place whatever the proof is.
const BY_THE_CALL: [u8; 2] = [2, 4];

#[test]
fn the_host_walk_answers_the_status_of_every_proof_built_to_be_refused() {
    let mut covered: BTreeMap<u8, usize> = BTreeMap::new();
    for e in exits() {
        if BY_THE_CALL.contains(&e.status) {
            continue;
        }
        let tc = provable(&e.bytes).unwrap();
        let (z, h) = both(&e.bytes, e.n, tc);
        assert_eq!(z, e.status, "{}: the Z80", e.name);
        assert_eq!(h, e.status, "{}: the host walk", e.name);
        *covered.entry(e.status).or_default() += 1;
    }
    let (bytes, n) = hypotheses(112 - 28 + 1);
    let tc = provable(&bytes).unwrap();
    assert_eq!(both(&bytes, n, tc), (HYPS, HYPS), "113 hypotheses");
    *covered.entry(HYPS).or_default() += 1;

    let mut statuses: Vec<u8> = covered.keys().copied().collect();
    statuses.sort_unstable();
    let want: Vec<u8> = [0, 3, 5, 9]
        .into_iter()
        .chain(32..=44)
        .chain([49, 50, 51])
        .collect();
    assert_eq!(statuses, want);
    let counts: Vec<usize> = covered.values().copied().collect();
    assert_eq!(counts.iter().sum::<usize>(), 28, "the proofs compared");
    assert_eq!(covered[&3], 7);

    let mut named = 0;
    for line in PW.labels.lines() {
        let Some((name, value)) = line.split_once(" = ") else {
            continue;
        };
        let value = u32::from_str_radix(&value[1..], 16).unwrap_or(0) as u8;
        let own = name.starts_with("PW_ERR_") && (32..=51).contains(&value);
        let entry = [NO_WALK, PLACE, NO_TABLE].contains(&value);
        if own && !entry {
            assert!(
                covered.contains_key(&value),
                "{name} = {value} is not covered"
            );
            named += 1;
        }
    }
    assert_eq!(
        named, 16,
        "the walk's refusals of pw/ram.inc: 32 to 44 and 49 to 51"
    );
    for refusal in mcpack::library::Refusal::ALL {
        assert!(covered.contains_key(&refusal.status()), "{refusal:?}");
    }
}

fn forward(proof: &[Token]) -> (Vec<u8>, u16) {
    let mut src = String::from(BASE);
    src += &theorem("one", &[("h", "|- p")], "|- p", &[], &[Num(1)]);
    src += &theorem("tgt", &[("h", "|- p")], "|- p", &["one"], proof);
    let bytes = packed(&src);
    let n = number_of(&bytes, "tgt");
    let l = layout(&bytes, usize::from(n));
    let at = l.refs_count + 2;
    let bytes = edited(&bytes, |b| b[at..at + 2].copy_from_slice(&n.to_le_bytes()));
    (bytes, n)
}

#[test]
fn a_proof_with_two_faults_is_refused_with_the_one_the_header_lists_first() {
    let mut pairs = 0;
    let mut check = |what: &str, (bytes, n): (Vec<u8>, u16), tc: Option<u8>, first: u8| {
        let tc = tc.unwrap_or_else(|| provable(&bytes).unwrap());
        assert_eq!(both(&bytes, n, tc), (first, first), "{what}");
        pairs += 1;
    };
    check(
        "a forward reference and an underflow",
        forward(&[Num(2)]),
        None,
        FORWARD,
    );
    let (bytes, n) = references(193);
    let l = layout(&bytes, usize::from(n));
    let at = l.refs_count + 2;
    let late = edited(&bytes, |b| b[at..at + 2].copy_from_slice(&n.to_le_bytes()));
    check(
        "193 references and a forward reference",
        (late, n),
        None,
        REFS,
    );
    let tc = provable(&bytes).unwrap();
    check(
        "193 references and another typecode",
        (bytes, n),
        Some(tc + 1),
        SYNTAX,
    );
    check(
        "113 hypotheses and another typecode",
        {
            let (bytes, n) = hypotheses(112 - 28 + 1);
            (bytes, n)
        },
        Some(0xFF),
        SYNTAX,
    );
    check(
        "a save on nothing, then a bad reference",
        one(&[], &[Save, Num(7)]),
        None,
        SAVE_EMPTY,
    );
    check(
        "a bad reference, then a save on nothing",
        one(&[], &[Num(7), Save]),
        None,
        BAD_REF,
    );
    check(
        "an underflow, then no entry",
        one(&["ax-mp"], &[Num(2)]),
        None,
        UNDERFLOW,
    );
    check(
        "two entries, then a bad reference",
        one(&[], &[Num(1), Num(1), Num(9)]),
        None,
        BAD_REF,
    );
    assert_eq!(pairs, 8);
}

/// Every theorem of `bytes`: the Z80's status and the host walk's, the same. Returns how many
/// theorems gave each status.
fn every_theorem(name: &str, bytes: &[u8]) -> BTreeMap<u8, usize> {
    let library = decode(bytes).expect("it decodes");
    let tc = provable(bytes).expect("the library has the provable typecode");
    let mut rig = opened(bytes);
    let mut seen = BTreeMap::new();
    for (n, a) in library.assertions.iter().enumerate() {
        rig.seed_result();
        let out = rig.shape(n as u16, tc);
        let host = walk(bytes, n, tc);
        let status = host.as_ref().map_or_else(|r| r.status(), |_| 0);
        assert_eq!(out.status(), status, "{name}: {n} {}", a.label);
        if let Ok(h) = &host {
            assert_eq!(
                read_table(&mut rig),
                *h,
                "{name}: {n} {}: the table",
                a.label
            );
            assert_eq!(rig.result().goals as usize, h.rows.len(), "{name}: {n}");
            assert_eq!(rig.result().total, h.total, "{name}: {n}");
        }
        *seen.entry(status).or_default() += 1;
    }
    seen
}

#[test]
fn the_host_walk_answers_the_status_of_every_theorem_of_the_fixtures() {
    let statuses = |seen: BTreeMap<u8, usize>| seen.into_iter().collect::<Vec<_>>();
    assert_eq!(
        statuses(every_theorem("fixture", &fixture())),
        [(0, 8), (NONE, 6), (SYNTAX, 1)]
    );
    assert_eq!(
        statuses(every_theorem("multi", &packed(&multi_source(1500)))),
        [(0, 1500), (NONE, 6)]
    );
    let mut all = BTreeMap::new();
    for name in ["anatomy.mm", "demo0.mm", "miu.mm", "big-unifier.mm"] {
        let bytes = pack_all(&corpus(name));
        if provable(&bytes).is_none() {
            continue;
        }
        for (status, count) in every_theorem(name, &bytes) {
            *all.entry(status).or_default() += count;
        }
    }
    assert_eq!(statuses(all), [(0, 4), (NONE, 21)]);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_host_walk_answers_the_status_of_every_theorem_of_the_shipped_libraries() {
    let mut got = Vec::new();
    for name in LIBRARIES {
        let seen = every_theorem(name, &shipped(name));
        got.push((name, seen.into_iter().collect::<Vec<_>>()));
    }
    assert_eq!(
        got,
        [
            ("prop", vec![(0, 756), (NONE, 23)]),
            ("pred", vec![(0, 1125), (NONE, 44), (SYNTAX, 2)]),
            ("ring", vec![(0, 3049), (NONE, 275), (SYNTAX, 2)]),
        ]
    );
}
