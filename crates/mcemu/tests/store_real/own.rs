//! store_get_own on the reference OS: the value of each number in a table whose neighbours hold other values, and each
//! status the OS's own table gives it. The probe loads A and B with values no status or table value takes, so a routine
//! that returns at once logs them. The store target has the same cases on the stub.

use crate::harness::*;
use crate::layout::{self, Table};
use crate::pair::Pair;
use crate::rig::*;

const SIZE: u16 = 842;

/// The numbers the table is written with and what each holds: each of 0 to 3 at two places in its byte, spaced so no
/// two share a neighbour, and the last number.
fn cases() -> Vec<(u16, u8)> {
    let mut cases: Vec<(u16, u8)> = [
        (0, 0),
        (1, 1),
        (2, 2),
        (3, 3),
        (0, 2),
        (1, 3),
        (2, 0),
        (3, 1),
    ]
    .iter()
    .enumerate()
    .map(|(i, &(v, place))| (16 * i as u16 + 4 + place, v))
    .collect();
    cases.push((COUNT - 1, 2));
    cases
}

fn written() -> (Table, Vec<Cmd>) {
    let mut t = Table::new(CRC, COUNT);
    let mut script = vec![Cmd::Open(CRC, COUNT)];
    for (n, v) in cases() {
        for (at, value) in [(n - 1, (v + 1) & 3), (n, v), (n + 1, (v + 2) & 3)] {
            if at < COUNT {
                t.values[usize::from(at)] = value;
                script.push(Cmd::Set(at, value));
            }
        }
    }
    (t, script)
}

fn identity(crc: u32, count: u16) -> Vec<u8> {
    [&count.to_le_bytes()[..], &crc.to_le_bytes()].concat()
}

#[test]
#[ignore = "needs the reference ROM image"]
fn every_value_and_every_status_of_a_table_in_ram_is_stated() {
    let (t, mut script) = written();
    let places: Vec<u16> = cases().iter().map(|c| c.0 % 4).collect();
    assert_eq!(
        places,
        [0, 1, 2, 3, 2, 3, 0, 1, 1],
        "the place of each case in its byte"
    );
    let first = script.len();
    script.extend(cases().iter().map(|&(n, _)| Cmd::GetOwn(n, CRC, COUNT)));
    let others = script.len();
    script.extend((0..4).map(|k| Cmd::GetOwn(cases()[0].0, CRC ^ (0x5A << (8 * k)), COUNT)));
    script.extend((0..2).map(|k| Cmd::GetOwn(cases()[0].0, CRC, COUNT ^ (0x5A << (8 * k)))));
    let ranges = script.len();
    script.extend([COUNT - 1, COUNT, COUNT + 1, u16::MAX].map(|n| Cmd::GetOwn(n, CRC, COUNT)));
    let mut p = Pair::boot();
    let log = p.launch(&script);
    assert_eq!(log.len(), script.len());
    for (rec, &(n, v)) in log[first..others].iter().zip(&cases()) {
        assert_eq!((rec.a, rec.b()), (ST_OK, v), "number {n}");
        assert_eq!(rec.identity(), identity(CRC, COUNT), "number {n}: identity");
    }
    for (i, rec) in log[others..ranges].iter().enumerate() {
        assert_eq!(rec.a, ST_OTHER_LIBRARY, "identity byte {i}");
    }
    let statuses: Vec<u8> = log[ranges..].iter().map(|r| r.a).collect();
    assert_eq!(statuses, [ST_OK, ST_RANGE, ST_RANGE, ST_RANGE]);
    assert_eq!(log[ranges].b(), 2, "the last number");
    assert_eq!(
        p.only_the_table("read", SIZE),
        layout::encode(&t),
        "reading writes nothing"
    );
    p.leave();
    p.finish("get_own, values");
}

#[test]
#[ignore = "needs the reference ROM image"]
fn no_table_and_a_damaged_one_are_statuses() {
    let (n, v) = cases()[1];
    assert_ne!(v, 0, "a value a bare return would not give");
    let ask = Cmd::GetOwn(n, CRC, COUNT);
    let mut p = Pair::boot();
    let log = p.launch(&[ask]);
    assert_eq!(log[0].a, ST_ABSENT);
    assert!(table(&mut p.os).is_none(), "no table was created");
    p.leave();
    let (t, script) = written();
    p.launch(&script);
    p.leave();
    let good = layout::encode(&t);
    assert_eq!(table(&mut p.os), Some((good.clone(), false)));
    for (what, offset, byte, want) in [
        ("magic", 0, 0x4E, ST_BAD_MAGIC),
        ("version", 1, 2, ST_BAD_MAGIC),
    ] {
        poke_table(&mut p.os, offset, &[byte]);
        let log = p.launch(&[ask]);
        assert_eq!(log[0].a, want, "{what}");
        p.leave();
        poke_table(&mut p.os, offset, &[good[offset]]);
    }
    let at = find(&mut p.os, APPVAR, VAR).unwrap().addr;
    poke(&mut p.os, at, &(SIZE - 1).to_le_bytes());
    let log = p.launch(&[ask]);
    assert_eq!(log[0].a, ST_BAD_SIZE, "size");
    p.leave();
    poke(&mut p.os, at, &SIZE.to_le_bytes());
    let log = p.launch(&[ask]);
    assert_eq!((log[0].a, log[0].b()), (ST_OK, v), "mended");
    p.leave();
    p.finish("get_own, damaged");
}

/// The table of `count` assertions the host's encoder writes: the last two numbers and number 256 hold 2, 3 and 1, and the
/// other numbers of each of their bytes hold values that differ from theirs and from each other where the byte has room.
fn residue_table(count: u16) -> Table {
    let mut t = Table::new(CRC, count);
    let pinned = [(count - 1, 2u8), (count - 2, 3), (256, 1)];
    for &(n, v) in &pinned {
        t.values[usize::from(n)] = v;
    }
    for &(n, _) in &pinned {
        let base = usize::from(n) & !3;
        let held: Vec<u8> = pinned
            .iter()
            .filter(|p| usize::from(p.0) & !3 == base)
            .map(|p| p.1)
            .collect();
        let mut free = (0..4u8).filter(|v| !held.contains(v)).cycle();
        for (at, value) in t.values.iter_mut().enumerate().skip(base).take(4) {
            if !pinned.iter().any(|p| usize::from(p.0) == at) {
                *value = free.next().unwrap();
            }
        }
    }
    t
}

/// The last number, the count, the number past it, the last number plus 256 and number 256, for a count of each residue mod
/// 4, in the table the OS creates for it with the host's bytes written over it, so a wrong shift in store_locate is not
/// matched by the same shift in the store that placed the values.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_last_number_and_the_ones_past_it_for_a_count_of_every_residue() {
    let counts: Vec<u16> = (COUNT - 2..COUNT + 2).collect();
    let residues: Vec<u16> = counts.iter().map(|c| c % 4).collect();
    assert_eq!(residues, [0, 1, 2, 3], "a count of each residue");
    let mut p = Pair::boot();
    for &count in &counts {
        let t = residue_table(count);
        assert_ne!(
            t.values[256], t.values[0],
            "{count}: number 256 and number 0 hold different values"
        );
        let log = p.launch(&[Cmd::Open(CRC, count)]);
        assert_eq!(log.len(), 1);
        p.leave();
        poke_table(&mut p.os, 0, &layout::encode(&t));
        let asked = [count - 1, count, count + 1, count - 1 + 256, 256];
        assert!(
            asked[3] & 0xFF < count & 0xFF && asked[3] > count,
            "{count}: the last number plus 256 is past the count with a low byte under the count's"
        );
        let log = p.launch(&asked.map(|n| Cmd::GetOwn(n, CRC, count)));
        let answers: Vec<(u8, u8)> = log.iter().map(|r| (r.a, r.b())).collect();
        assert_eq!(answers.len(), asked.len(), "{count}: one record each");
        assert_eq!(answers[0], (ST_OK, 2), "{count}: the last number");
        assert_eq!(answers[4], (ST_OK, 1), "{count}: number 256");
        for (n, answer) in asked.iter().zip(&answers).take(4).skip(1) {
            assert_eq!(answer.0, ST_RANGE, "count {count}: number {n}");
        }
        p.leave();
    }
    p.finish("get_own, residues");
}
