//! store_get_own: the value of one assertion in the table of this library, and every reason it has none. The probe
//! loads A and B with values no status or table value takes and the carry set, so a routine that returns at once logs
//! them. Each call hands the routine the library's assertion count and CRC; none may write.

use super::layout::{self, Table};
use super::rig::*;

/// The unused bits of the table's last byte are set, so a read at the count would see a value there.
const PADDING: u8 = 0b1111_0000;

/// A table of `count` assertions of `crc` holding a pseudo-random value in each, with the cases' own values placed
/// so that both neighbours of each hold other values.
fn seeded(crc: u32, count: u16, cases: &[(u16, u8)]) -> Table {
    let mut seed = 0x0DD5_EED5;
    let mut t = Table::new(crc, count);
    t.values = (0..count)
        .map(|_| (xorshift(&mut seed) & 3) as u8)
        .collect();
    t.next = 7;
    for &(n, v) in cases {
        let n = usize::from(n);
        t.values[n] = v;
        if n > 0 {
            t.values[n - 1] = (v + 1) & 3;
        }
        if n + 1 < t.values.len() {
            t.values[n + 1] = (v + 2) & 3;
        }
    }
    t
}

fn planted(t: &Table) -> Rig {
    let mut rig = Rig::new();
    rig.m
        .create_var(VAR, &layout::encode_padded(t, PADDING))
        .unwrap();
    rig
}

/// What `GetOwn` logged: the status, the value and the identity words as the routine left them.
fn got(rec: &Rec) -> (u8, u8) {
    (rec.a, rec.b())
}

fn identity(crc: u32, count: u16) -> Vec<u8> {
    [&count.to_le_bytes()[..], &crc.to_le_bytes()].concat()
}

/// The value of every number in a table whose neighbours hold other values: each of 0 to 3 at each place in its byte,
/// the first number and the last.
#[test]
fn every_value_reads_back_at_every_place_in_its_byte() {
    let mut cases: Vec<(u16, u8)> = Vec::new();
    for v in 0..4u8 {
        for k in 0..4u16 {
            cases.push((16 * (u16::from(v) * 4 + k) + 4 + k, v));
        }
    }
    cases.extend([(0, 2), (COUNT - 1, 1)]);
    let places: Vec<usize> = (0..4)
        .map(|k| cases.iter().filter(|c| c.0 % 4 == k).count())
        .collect();
    assert_eq!(places, [5, 5, 4, 4], "the cases at each place in a byte");
    let t = seeded(CRC, COUNT, &cases);
    let mut rig = planted(&t);
    let before = rig.raw();
    let script: Vec<Cmd> = cases
        .iter()
        .map(|&(n, _)| Cmd::GetOwn(n, CRC, COUNT))
        .collect();
    let log = rig.run(&script);
    assert_eq!(log.len(), cases.len(), "one record each");
    for (rec, &(n, v)) in log.iter().zip(&cases) {
        assert_eq!(got(rec), (ST_OK, v), "number {n}");
        assert_eq!(rec.identity(), identity(CRC, COUNT), "number {n}: identity");
        let around = [n.wrapping_sub(1), n + 1].map(|m| t.values.get(usize::from(m)).copied());
        assert!(
            around.iter().flatten().all(|&w| w != v),
            "number {n}: a neighbour holds the same value"
        );
    }
    let values: Vec<usize> = (0..4)
        .map(|v| cases.iter().filter(|c| c.1 == v).count())
        .collect();
    assert_eq!(values, [4, 5, 5, 4], "the cases of each value");
    assert_eq!(rig.raw(), before, "reading writes nothing");
}

/// Every other answer, each from a table that holds a value other than 0 at the number asked.
#[test]
fn every_other_answer_is_a_status_and_names_its_reason() {
    let t = seeded(CRC, COUNT, &[(100, 3), (COUNT - 1, 2)]);
    assert_eq!(
        (
            t.values[100],
            t.values[usize::from(COUNT) - 1],
            t.values[usize::from(COUNT) - 2]
        ),
        (3, 2, 3)
    );
    let good = layout::encode_padded(&t, PADDING);
    let ask = |n: u16| Cmd::GetOwn(n, CRC, COUNT);
    let status_of = |bytes: &[u8], cmd: Cmd| {
        let mut rig = Rig::new();
        rig.m.create_var(VAR, bytes).unwrap();
        let log = rig.run(&[cmd]);
        assert_eq!(rig.raw().unwrap(), bytes, "the variable is as it was");
        log[0].a
    };

    // Absent: nothing was ever created, and nothing is.
    let mut rig = Rig::new();
    let log = rig.run(&[ask(100)]);
    assert_eq!(log[0].a, ST_ABSENT);
    assert!(rig.raw().is_none(), "no table was created");

    // Archived: the table stays where it was.
    let mut rig = planted(&t);
    rig.m.archive_var(VAR);
    let log = rig.run(&[ask(100)]);
    assert_eq!(log[0].a, ST_ARCHIVED);
    assert!(rig.m.read_var(VAR).unwrap().archived, "still archived");

    // The magic and the version.
    let mut magic = good.clone();
    magic[0] = 0x4E;
    assert_eq!(status_of(&magic, ask(100)), ST_BAD_MAGIC, "magic");
    let mut version = good.clone();
    version[1] = 2;
    assert_eq!(status_of(&version, ask(100)), ST_BAD_MAGIC, "version");

    // The size, a byte long and a byte short.
    let long = [good.clone(), vec![0]].concat();
    assert_eq!(status_of(&long, ask(100)), ST_BAD_SIZE, "long");
    let short = good[..good.len() - 1].to_vec();
    assert_eq!(status_of(&short, ask(100)), ST_BAD_SIZE, "short");

    // The identity words, each byte of the CRC and of the count differing from the table's.
    for k in 0..4 {
        let crc = CRC ^ (0x5A << (8 * k));
        assert_eq!(
            status_of(&good, Cmd::GetOwn(100, crc, COUNT)),
            ST_OTHER_LIBRARY,
            "CRC byte {k}"
        );
    }
    for k in 0..2 {
        let count = COUNT ^ (0x5A << (8 * k));
        assert_eq!(
            status_of(&good, Cmd::GetOwn(100, CRC, count)),
            ST_OTHER_LIBRARY,
            "count byte {k}"
        );
    }
    assert_eq!(
        status_of(&good, Cmd::GetOwn(COUNT, CRC ^ 1, COUNT)),
        ST_OTHER_LIBRARY,
        "another library's table is named before the number is judged"
    );

    // The count itself and the number below it.
    let mut rig = planted(&t);
    let log = rig.run(&[
        ask(COUNT - 1),
        ask(COUNT),
        ask(COUNT + 1),
        ask(u16::MAX),
        ask(COUNT - 2),
    ]);
    let all: Vec<(u8, u8)> = log.iter().map(got).collect();
    assert_eq!(all[0], (ST_OK, 2), "the last number");
    assert_eq!(all[1].0, ST_RANGE, "the count");
    assert_eq!(all[2].0, ST_RANGE, "past the count");
    assert_eq!(all[3].0, ST_RANGE, "FFFFh");
    assert_eq!(all[4], (ST_OK, 3), "the number before the last");
}

/// The last number, the count, the number past it, the last number plus 256 and number 256, for a count of each residue mod
/// 4: the last byte of the table holds four, three, two or one values, a read at the count is past the table's end or into
/// the padding, and the last number plus 256 has a low byte under the count's, so a compare of low bytes would let it in.
#[test]
fn the_last_number_and_the_ones_past_it_for_a_count_of_every_residue() {
    let counts: Vec<u16> = (COUNT - 2..COUNT + 2).collect();
    let residues: Vec<u16> = counts.iter().map(|c| c % 4).collect();
    assert_eq!(residues, [0, 1, 2, 3], "a count of each residue");
    for count in counts {
        let t = seeded(CRC, count, &[(count - 1, 2), (256, 1)]);
        assert_eq!(
            (
                t.values[usize::from(count) - 1],
                t.values[usize::from(count) - 2]
            ),
            (2, 3),
            "{count}: the last two values"
        );
        assert_ne!(
            t.values[256], t.values[0],
            "{count}: number 256 and number 0 hold different values"
        );
        let mut rig = planted(&t);
        let before = rig.raw();
        let asked = [count - 1, count, count + 1, count - 1 + 256, 256];
        assert!(
            asked[3] & 0xFF < count & 0xFF && asked[3] > count,
            "{count}: the last number plus 256 is past the count with a low byte under the count's"
        );
        let log = rig.run(&asked.map(|n| Cmd::GetOwn(n, CRC, count)));
        let answers: Vec<(u8, u8)> = log.iter().map(got).collect();
        assert_eq!(answers.len(), asked.len(), "{count}: one record each");
        assert_eq!(answers[0], (ST_OK, 2), "{count}: the last number");
        assert_eq!(answers[4], (ST_OK, 1), "{count}: number 256");
        for (n, answer) in asked.iter().zip(&answers).take(4).skip(1) {
            assert_eq!(answer.0, ST_RANGE, "count {count}: number {n}");
        }
        assert_eq!(rig.raw(), before, "{count}: reading writes nothing");
    }
}

/// The table, the heap, the symbol table and the OS's pointers are what they were, and so are the identity words,
/// for a value, another library, the range, an absent table and an archived one.
#[test]
fn it_writes_nothing_whatever_it_answers() {
    let t = seeded(CRC, COUNT, &[(100, 3), (COUNT - 1, 2)]);
    let script = [
        Cmd::GetOwn(100, CRC, COUNT),
        Cmd::GetOwn(COUNT - 1, CRC, COUNT),
        Cmd::GetOwn(COUNT, CRC, COUNT),
        Cmd::GetOwn(100, CRC ^ 0x100, COUNT),
        Cmd::GetOwn(100, CRC, COUNT + 1),
    ];
    for kept in ["in RAM", "archived", "absent"] {
        let mut rig = planted(&t);
        match kept {
            "archived" => rig.m.archive_var(VAR),
            "absent" => assert!(rig.m.delete_var(VAR)),
            _ => {}
        }
        let raw = rig.raw();
        let (log, before, after) = rig.run_memory(&script);
        assert_eq!(log.len(), script.len(), "{kept}: one record each");
        assert_eq!(
            before.heap.len() > 800,
            kept == "in RAM",
            "{kept}: the heap holds the table's 842 bytes or not"
        );
        assert!(
            !before.symbols.is_empty(),
            "{kept}: the symbol table is read"
        );
        assert_eq!(before, after, "{kept}: the heap, symbols and pointers");
        assert_eq!(rig.raw(), raw, "{kept}: the table");
        for rec in &log {
            assert_eq!(rec.identity().len(), 6);
        }
        let words: Vec<Vec<u8>> = script
            .iter()
            .map(|c| match *c {
                Cmd::GetOwn(_, crc, count) => identity(crc, count),
                _ => unreachable!(),
            })
            .collect();
        for (rec, want) in log.iter().zip(&words) {
            assert_eq!(rec.identity(), want, "{kept}: the identity words");
        }
        let statuses: Vec<u8> = log.iter().map(|r| r.a).collect();
        let want = match kept {
            "in RAM" => [ST_OK, ST_OK, ST_RANGE, ST_OTHER_LIBRARY, ST_OTHER_LIBRARY],
            "archived" => [ST_ARCHIVED; 5],
            _ => [ST_ABSENT; 5],
        };
        assert_eq!(statuses, want, "{kept}");
    }
}
