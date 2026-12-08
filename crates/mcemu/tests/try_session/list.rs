//! ts_list against the model at every edge of the model's state tests, each in RAM and archived, on the stub OS and on the
//! reference OS: the rows the Z80 writes are the rows `Ui::listing` gives for the same variables over the same library.

use crate::list_rig::*;
use crate::vars_rig::twin;
use mcui::VarState::{self, *};

/// A variable the model must put in `want`.
struct Case {
    what: &'static str,
    plant: Plant,
    want: VarState,
}

struct Names(usize);

impl Names {
    /// The next theorem's number, a name no other case of the batch has.
    fn next(&mut self) -> u16 {
        self.0 += 1;
        th(self.0)
    }
}

fn flipped(mut bytes: Vec<u8>, at: usize) -> Vec<u8> {
    bytes[at] ^= 0x01;
    bytes
}

fn case(what: &'static str, number: u16, bytes: Vec<u8>, want: VarState) -> Case {
    Case {
        what,
        plant: Plant::new(number, bytes),
        want,
    }
}

fn versioned(c: [u8; 4], t: u16, version: u8) -> Vec<u8> {
    let mut b = head(c, t, 0, 16);
    b[4] = version;
    b
}

fn marked(mut b: Vec<u8>, mark: u8) -> Vec<u8> {
    b[11] = mark;
    b
}

type Batch = fn(&mut Names) -> Vec<Case>;

type Make<'a> = &'a dyn Fn(u16) -> Vec<u8>;

/// The length, the step count, the version and the checksum.
fn lengths_and_headers(n: &mut Names) -> Vec<Case> {
    let c = crc();
    let mut out = Vec::new();
    let mut add = |what, bytes: Make, want| {
        let t = n.next();
        out.push(case(what, t, bytes(t), want));
    };
    add("15 bytes", &|t| head(c, t, 0, 15), Foreign);
    add("16 bytes", &|t| head(c, t, 0, 16), Sound(0));
    add("96 steps in 304", &|t| head(c, t, 96, 304), Sound(0));
    add("97 steps in 307", &|t| head(c, t, 97, 307), Damaged);
    add("97 steps in 304", &|t| head(c, t, 97, 304), Damaged);
    add("5 steps, a byte short", &|t| head(c, t, 5, 30), Damaged);
    add("5 steps in 31", &|t| head(c, t, 5, 31), Sound(0));
    add("5 steps in 32", &|t| head(c, t, 5, 32), Sound(0));
    add("5 steps in 100", &|t| head(c, t, 5, 100), Sound(0));
    add("10 steps in 304", &|t| head(c, t, 10, 304), Sound(0));
    add("10 steps in 305", &|t| head(c, t, 10, 305), Damaged);
    add("0 steps in 400", &|t| head(c, t, 0, 400), Damaged);
    add("96 steps in 303", &|t| head(c, t, 96, 303), Damaged);
    add("256 steps in 16", &|t| head(c, t, 256, 16), Damaged);
    add("352 steps in 304", &|t| head(c, t, 352, 304), Damaged);
    add("version 2", &|t| versioned(c, t, 2), Damaged);
    add("version 0", &|t| versioned(c, t, 0), Damaged);
    add(
        "version 2 and a checksum byte off",
        &|t| flipped(versioned(c, t, 2), 5),
        Damaged,
    );
    add(
        "version 2 and the M off",
        &|t| flipped(versioned(c, t, 2), 0),
        Foreign,
    );
    add("80 steps in 256", &|t| head(c, t, 80, 256), Sound(0));
    add("82 steps in 262", &|t| head(c, t, 82, 262), Sound(0));
    add(
        "checksum byte 0",
        &|t| flipped(head(c, t, 0, 16), 5),
        Changed,
    );
    add(
        "checksum byte 1",
        &|t| flipped(head(c, t, 0, 16), 6),
        Changed,
    );
    add(
        "checksum byte 2",
        &|t| flipped(head(c, t, 0, 16), 7),
        Changed,
    );
    add(
        "checksum byte 3",
        &|t| flipped(head(c, t, 0, 16), 8),
        Changed,
    );
    out
}

/// The number, the magic, the order of the checks and the finished mark.
fn numbers_and_magic(n: &mut Names) -> Vec<Case> {
    let c = crc();
    let last = th(THEOREMS);
    assert_eq!(last, total() - 1, "the last assertion is a theorem");
    let (past, axiom, syntax) = (total(), number("ax-1"), number("wi"));
    let mut out = vec![
        case("the last theorem", last, head(c, last, 0, 16), Sound(0)),
        case("one past the count", past, head(c, past, 0, 16), Damaged),
        case("0FFFFh", 0xFFFF, head(c, 0xFFFF, 0, 16), Damaged),
        case("an axiom", axiom, head(c, axiom, 0, 16), Damaged),
        case("a syntax axiom", syntax, head(c, syntax, 0, 16), Damaged),
    ];
    let mut add = |what, bytes: Make, want| {
        let t = n.next();
        out.push(case(what, t, bytes(t), want));
    };
    add(
        "the next theorem's header",
        &|t| head(c, t + 1, 0, 16),
        Damaged,
    );
    add(
        "the one before's header",
        &|t| head(c, t - 1, 0, 16),
        Damaged,
    );
    add(
        "a number off in the high byte",
        &|t| head(c, t + 0x100, 0, 16),
        Damaged,
    );
    add("letter M", &|t| flipped(head(c, t, 0, 16), 0), Foreign);
    add("letter C", &|t| flipped(head(c, t, 0, 16), 1), Foreign);
    add("letter T", &|t| flipped(head(c, t, 0, 16), 2), Foreign);
    add("letter P", &|t| flipped(head(c, t, 0, 16), 3), Foreign);
    add("no bytes", &|_| Vec::new(), Foreign);
    add(
        "changed over 17 bytes and 5 steps",
        &|t| flipped(head(c, t, 5, 17), 5),
        Changed,
    );
    add(
        "changed over 400 bytes and 200 steps",
        &|t| flipped(head(c, t, 200, 400), 5),
        Changed,
    );
    add(
        "changed over 15 bytes",
        &|t| flipped(head(c, t, 0, 15), 5),
        Foreign,
    );
    add("5 steps in 17", &|t| head(c, t, 5, 17), Damaged);
    add(
        "finished, 4 steps",
        &|t| marked(head(c, t, 4, 28), 0xFE),
        Sound(0),
    );
    add(
        "a mark one off finished",
        &|t| marked(head(c, t, 4, 28), 0xFD),
        Sound(0),
    );
    add(
        "finished and changed",
        &|t| marked(flipped(head(c, t, 4, 28), 6), 0xFE),
        Changed,
    );
    out
}

/// The row of `rows` for `number`.
fn row_of(rows: &[[u8; 4]], number: u16) -> Option<[u8; 4]> {
    rows.iter()
        .copied()
        .find(|r| u16::from_le_bytes([r[0], r[1]]) == number)
}

/// Plants each batch of cases in RAM and then archived, and compares each case's row with the model's.
fn the_rows_are_the_models_at_every_edge(real: bool) {
    let mut hit = std::collections::BTreeMap::new();
    let batches: [(&str, Batch); 2] = [
        ("lengths and headers", lengths_and_headers),
        ("numbers and magic", numbers_and_magic),
    ];
    for (batch, make) in batches {
        for archived in [false, true] {
            let cases = make(&mut Names(0));
            let plants: Vec<Plant> = cases
                .iter()
                .map(|k| {
                    let p = k.plant.clone();
                    if archived { p.archived() } else { p }
                })
                .collect();
            let (listed, held) = model(&plants);
            for k in &cases {
                let row = listed.iter().find(|l| l.number == k.plant.number);
                assert_eq!(
                    row.expect("the model lists it").state,
                    k.want,
                    "{} ({batch}, archived {archived})",
                    k.what
                );
                *hit.entry(format!("{:?}", k.want)).or_insert(0) += 1;
            }
            let mut c = machine(real);
            plant_all(&mut c, real, &plants);
            let got = call(&mut c, false, false);
            assert_eq!(
                got.rows.len(),
                plants.len(),
                "{batch}, archived {archived}: a row each"
            );
            assert_eq!(
                usize::from(got.found),
                held.min(255),
                "{batch}, archived {archived}: the count"
            );
            let want = rows_of(&listed);
            for k in &cases {
                let number = k.plant.number;
                let z80 = row_of(&got.rows, number);
                assert!(
                    z80.is_some(),
                    "{} ({batch}, archived {archived}): the Z80 has a row",
                    k.what
                );
                assert_eq!(
                    z80,
                    row_of(&want, number),
                    "{} ({batch}, archived {archived}): the row",
                    k.what
                );
            }
            assert_eq!(got.rows, want, "{batch}, archived {archived}: the order");
        }
    }
    let count = |state: &str| hit.get(state).copied().unwrap_or(0);
    let counts = [
        count("Sound(0)"),
        count("Damaged"),
        count("Changed"),
        count("Foreign"),
    ];
    assert_eq!(
        counts,
        [22, 38, 14, 16],
        "the cases of each state, in RAM and archived: {hit:?}"
    );
}

twin!(
    the_rows_are_the_models_at_every_edge_on_the_stub,
    on_the_reference_os_the_rows_are_the_models_at_every_edge,
    the_rows_are_the_models_at_every_edge
);
