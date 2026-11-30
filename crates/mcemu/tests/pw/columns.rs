//! The walk's two columns, PW_SAVEB and PW_FEND, and the memo they depend on, against the host: the
//! decode of the stored proof (host.rs) and the statement builder's float end (statement.rs).

use crate::host::*;
use crate::libs::{LIBRARIES, shipped};
use crate::needsteps::Steps;
use crate::proofs::*;
use crate::rig::*;
use crate::slices::mark_borrowed;
use crate::sources::{equality_source, syntax_source};
use crate::statement::Context;
use crate::support::*;
use mcpack::library::{Hypothesis, Reference, Step, decode};
use std::collections::BTreeMap;

/// Theorems with no variable in their statements, so that an axiom's goal has no float: one that
/// takes an essential hypothesis, and one that takes nothing.
pub fn floatless_source() -> String {
    let mut src = String::from(BASE);
    src += "${\n  a1 $e |- ( ) $.\n  ax1 $a |- ( ) $.\n$}\nax0 $a |- ( ) $.\n";
    src += &theorem(
        "nf",
        &[("h", "|- ( )")],
        "|- ( )",
        &["ax1", "ax0"],
        &[Num(0), Num(1)],
    );
    src += &theorem("nf0", &[], "|- ( )", &["ax0"], &[Num(0)]);
    src
}

/// How a goal's step takes entries, from the floats and the hypotheses of the record it applies.
fn kind(floats: usize, take: usize) -> &'static str {
    match (floats, take) {
        (_, 0) => "takes nothing",
        (0, _) => "no float",
        (f, t) if f == t => "floats only",
        _ => "floats then essentials",
    }
}

/// What a walk of every theorem of one library showed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub theorems: usize,
    pub goals: usize,
    pub markers: usize,
    pub hypothesis_goals: usize,
    pub by_kind: BTreeMap<&'static str, usize>,
}

/// Walks every theorem of `bytes` with the borrowed bytes marked, and compares both columns with
/// the decode and with the builder's float end.
pub fn columns_of(name: &str, bytes: &[u8]) -> Seen {
    let library = decode(bytes).expect("it decodes");
    let ctx = Context::new(&library);
    let tc = provable(bytes).expect("the provable typecode");
    let mut rig = opened(bytes);
    let mut seen = Seen::default();
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        let Some(host) = mirror(&library, bytes, n) else {
            continue;
        };
        mark_borrowed(&mut rig);
        rig.seed_result();
        let out = rig.shape(n as u16, tc);
        assert_eq!(out.status(), ST_OK, "{name}: {}", a.label);
        let z = read_table(&mut rig);
        assert_eq!(z, host, "{name}: {}: the table", a.label);
        let proof = ctx.proof(bytes, n, &host);
        let steps = Steps::new(&proof, a);
        let markers: Vec<(u16, u16)> = proof
            .saved
            .iter()
            .map(|s| (steps.addr[s.start], steps.addr[s.marker]))
            .collect();
        assert_eq!(z.saved, markers, "{name}: {}: the save columns", a.label);
        for (g, row) in z.rows.iter().enumerate() {
            let at = format!("{name}: {} goal {g}", a.label);
            if row.by & 0x8000 != 0 {
                assert_eq!(row.fend, row.step, "{at}: a hypothesis");
                seen.hypothesis_goals += 1;
                continue;
            }
            let record = &library.assertions[usize::from(row.by)];
            let floats = ctx.floats(usize::from(row.by)).len();
            let (from, to) = (proof.index(row.begin), proof.index(row.step));
            let end = ctx.float_end(&proof, from, to, floats, record.hypotheses.len());
            let first = (end..=to)
                .find(|&i| matches!(proof.steps[i], Step::Number(_)))
                .expect("a step at or after the end");
            assert_eq!(row.fend, steps.addr[first], "{at}: the float end");
            *seen
                .by_kind
                .entry(kind(floats, record.hypotheses.len()))
                .or_default() += 1;
        }
        seen.theorems += 1;
        seen.goals += z.rows.len();
        seen.markers += z.saved.len();
    }
    seen
}

/// The memo of every theorem's references against the records: hypothesis count, float count and
/// the provable bit; a dummy variable gives 0, 0 and a clear bit. Returns the references read and
/// how many had their bit set.
pub fn memo_of(name: &str, bytes: &[u8]) -> (usize, usize) {
    let library = decode(bytes).expect("it decodes");
    let tc = provable(bytes).expect("the provable typecode");
    let mut rig = opened(bytes);
    let (mut read, mut set) = (0, 0);
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        if mirror(&library, bytes, n).is_none() {
            continue;
        }
        mark_borrowed(&mut rig);
        assert_eq!(
            rig.shape(n as u16, tc).status(),
            ST_OK,
            "{name}: {}",
            a.label
        );
        let s = Spare::of(&mut rig);
        let (memo, bits) = (rig.label("PW_MEMO"), rig.label("PW_MEMO_BITS"));
        let mut mask = vec![0u8; a.references.len().div_ceil(8)];
        for (r, reference) in a.references.iter().enumerate() {
            let (take, floats, provable) = match reference {
                Reference::Assertion(j) => {
                    let record = &library.assertions[*j];
                    let floats = record
                        .hypotheses
                        .iter()
                        .filter(|h| matches!(h, Hypothesis::Float { .. }))
                        .count();
                    (
                        record.hypotheses.len(),
                        floats,
                        record.conclusion[0] == "|-",
                    )
                }
                _ => (0, 0, false),
            };
            let at = format!("{name}: {} reference {r}", a.label);
            let word = memo + 2 * r as u16;
            assert_eq!(usize::from(s.u8(word)), take, "{at}: hypotheses");
            assert_eq!(usize::from(s.u8(word + 1)), floats, "{at}: floats");
            let bit = s.u8(bits + (r / 8) as u16) >> (r % 8) & 1;
            assert_eq!(bit == 1, provable, "{at}: the provable bit");
            read += 1;
            set += usize::from(provable);
            mask[r / 8] |= u8::from(provable) << (r % 8);
        }
        let used = a.references.len().div_ceil(8);
        for (i, &want) in mask.iter().enumerate() {
            let at = format!("{name}: {} bits byte {i}", a.label);
            assert_eq!(s.u8(bits + i as u16), want, "{at}: the whole byte");
        }
        let size = usize::from(rig.label("PW_MEMO_BITS_SIZE"));
        assert!(
            (used..size).all(|i| s.u8(bits + i as u16) == MARK),
            "{name}: {}: the bits past the references are left as they were",
            a.label
        );
    }
    (read, set)
}

fn fixtures() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("fixture", fixture()),
        ("syntax", packed(&syntax_source())),
        ("equality", packed(&equality_source())),
        ("floats", packed(&crate::shape::floats_source())),
        ("floatless", packed(&floatless_source())),
        ("multi", packed(&multi_source(300))),
    ]
}

#[test]
fn the_columns_of_every_theorem_of_the_fixtures_equal_the_hosts_and_the_builders() {
    let mut got = Vec::new();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for (name, bytes) in fixtures() {
        let seen = columns_of(name, &bytes);
        for (k, v) in &seen.by_kind {
            *kinds.entry(k).or_default() += v;
        }
        got.push((
            name,
            seen.theorems,
            seen.goals,
            seen.markers,
            seen.hypothesis_goals,
        ));
    }
    println!("{got:?} {kinds:?}");
    assert_eq!(
        got,
        [
            ("fixture", 8, 22, 5, 12),
            ("syntax", 5, 15, 5, 6),
            ("equality", 4, 6, 3, 1),
            ("floats", 2, 3, 1, 0),
            ("floatless", 2, 3, 0, 1),
            ("multi", 300, 800, 100, 500)
        ]
    );
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [
            ("floats only", 10),
            ("floats then essentials", 317),
            ("no float", 1),
            ("takes nothing", 1)
        ],
        "every kind of goal step is present"
    );
}

#[test]
fn the_memo_holds_each_references_hypotheses_floats_and_provable_bit() {
    let mut got = Vec::new();
    for (name, bytes) in fixtures() {
        got.push((name, memo_of(name, &bytes)));
    }
    println!("{got:?}");
    assert_eq!(
        got,
        [
            ("fixture", (8, 8)),
            ("syntax", (11, 7)),
            ("equality", (11, 5)),
            ("floats", (4, 3)),
            ("floatless", (2, 2)),
            ("multi", (200, 200))
        ]
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_columns_of_every_theorem_of_the_shipped_libraries_equal_the_hosts_and_the_builders() {
    let mut got = Vec::new();
    for name in LIBRARIES {
        let seen = columns_of(name, &shipped(name));
        println!("{name}: {seen:?}");
        got.push((
            name,
            seen.theorems,
            seen.goals,
            seen.markers,
            seen.hypothesis_goals,
        ));
    }
    assert_eq!(
        got,
        [
            ("prop", 756, 2782, 263, 952),
            ("pred", 1125, 4558, 931, 1247),
            ("ring", 3049, 20000, 10978, 3080)
        ]
    );
}
