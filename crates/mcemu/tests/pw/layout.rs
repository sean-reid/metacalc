//! Where the walk's tables lie, and that each cap's table is filled to its last byte at the cap and
//! not written past it one over: with every byte of the spare page primed, the bytes between and
//! around the tables are the neighbours the walk may not write (caps.rs), and the first bytes of
//! the table after a full one are compared here.

use crate::caps::{Case, boundary, fanout};
use crate::guard::pattern;
use crate::host::*;
use crate::limits::{chain, deep, hypotheses, one, references};
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcpack::library::decode;

#[test]
fn the_tables_lie_in_the_ranges_fm_leaves_alone_and_end_where_their_neighbours_begin() {
    let rig = Rig::with_image(PW);
    let l = |name: &str| rig.label(name);
    let (low, tokens) = (l("FM_LOW"), l("FM_TOKENS"));
    assert_eq!(
        (l("FM_KEEP_LOW"), l("FM_KEEP_LOW_SIZE")),
        (low + 0x100, 0x500)
    );
    assert_eq!((l("FM_SYMS"), l("FM_SYMS_SIZE")), (low + 0x600, 0x200));
    assert_eq!(
        (l("FM_KEEP_HIGH"), l("FM_KEEP_HIGH_SIZE")),
        (low + 0x800, 0x600)
    );
    assert_eq!(l("FM_TOKENS_SIZE"), 0xC00);
    let end = |name: &str, size: &str| l(name) + l(size);

    assert_eq!(l("PW_VARS"), l("FM_KEEP_LOW"));
    assert_eq!(end("PW_VARS", "PW_VARS_SIZE"), l("PW_STEP"));
    assert_eq!(end("PW_STEP", "PW_STEP_SIZE"), l("PW_BEGIN"));
    assert_eq!(end("PW_BEGIN", "PW_BEGIN_SIZE"), l("PW_HYPK"));
    let kept = l("PW_VARS_SIZE") + l("PW_STEP_SIZE") + l("PW_BEGIN_SIZE") + l("PW_HYPK_SIZE");
    assert_eq!(kept, 1260, "of the 1,280 bytes of FM_KEEP_LOW");
    let room = l("PW_STACK_TOP") - l("PW_STACK_ROOM");
    assert_eq!(end("PW_HYPK", "PW_HYPK_SIZE") + 4, room);
    assert_eq!(l("PW_STACK_TOP"), l("FM_KEEP_LOW") + l("FM_KEEP_LOW_SIZE"));

    assert_eq!(l("PW_BY"), l("FM_SYMS"));
    assert_eq!(
        end("PW_BY", "PW_BY_SIZE") + 2,
        l("FM_SYMS") + l("FM_SYMS_SIZE")
    );

    assert_eq!(l("PW_SAVEB"), l("FM_KEEP_HIGH"));
    assert_eq!(end("PW_SAVEB", "PW_SAVEB_SIZE"), l("PW_FEND"));
    let high = l("FM_KEEP_HIGH") + l("FM_KEEP_HIGH_SIZE");
    assert_eq!(end("PW_FEND", "PW_FEND_SIZE") + 2, high, "1,534 of 1,536");

    assert_eq!(l("PW_ENTRIES"), tokens);
    assert_eq!(end("PW_ENTRIES", "PW_ENTRIES_SIZE"), l("PW_STARTS"));
    assert_eq!(end("PW_STARTS", "PW_STARTS_SIZE"), l("PW_SAVED"));
    assert_eq!(end("PW_SAVED", "PW_SAVED_SIZE"), l("PW_MEMO"));
    assert_eq!(end("PW_MEMO", "PW_MEMO_SIZE"), l("PW_MEMO_BITS"));
    assert_eq!(end("PW_MEMO_BITS", "PW_MEMO_BITS_SIZE"), l("PW_SIZES"));
    assert_eq!(end("PW_SIZES", "PW_SIZES_SIZE"), l("PW_LSTART"));
    assert_eq!(end("PW_LSTART", "PW_LSTART_SIZE"), l("PW_LINKS"));
    assert_eq!(
        end("PW_LINKS", "PW_LINKS_SIZE") + 5,
        tokens + l("FM_TOKENS_SIZE"),
        "3,067 of 3,072"
    );
    assert_eq!(usize::from(l("PW_TOKENS_USED")), 3067);
    let sizes = [
        ("PW_ENTRIES_SIZE", 256),
        ("PW_STARTS_SIZE", 512),
        ("PW_SAVED_SIZE", 256),
        ("PW_MEMO_SIZE", 384),
        ("PW_MEMO_BITS_SIZE", 24),
        ("PW_SIZES_SIZE", 765),
        ("PW_LSTART_SIZE", 510),
        ("PW_LINKS_SIZE", 360),
        ("PW_SAVEB_SIZE", 1024),
        ("PW_FEND_SIZE", 510),
        ("PW_BY_SIZE", 510),
        ("PW_HYPK_SIZE", 112),
    ];
    for (name, size) in sizes {
        assert_eq!(usize::from(l(name)), size, "{name}");
    }
}

/// Whether the last `len` bytes of the table at `at` of `size` bytes were written: not one of
/// them is still the primed byte.
fn filled_to_the_end(rig: &mut Rig, what: &str, table: &str, size: &str, len: u16) {
    let (at, size) = (rig.label(table), rig.label(size));
    let page = Spare::of(rig);
    let from = at + size - len;
    for a in from..at + size {
        assert_ne!(
            page.u8(a),
            pattern(SPARE_PAGE, usize::from(a - 0xC000)),
            "{what}: {table} at {a:#x}, {} bytes from its end",
            at + size - a
        );
    }
}

fn first_step(case: &Case) -> u16 {
    0x8000 | (layout(&case.bytes, usize::from(case.n)).proof & 0x3FFF) as u16
}

fn bytes_at(rig: &mut Rig, table: &str, len: usize) -> Vec<u8> {
    let at = rig.label(table);
    let page = Spare::of(rig);
    (0..len as u16).map(|i| page.u8(at + i)).collect()
}

fn primed_at(rig: &Rig, table: &str, len: usize) -> Vec<u8> {
    let at = usize::from(rig.label(table) - 0xC000);
    (0..len).map(|i| pattern(SPARE_PAGE, at + i)).collect()
}

fn case_of((bytes, n): (Vec<u8>, u16)) -> Case {
    Case { bytes, n }
}

#[test]
fn a_walk_at_each_cap_fills_its_table_to_the_last_byte() {
    let cap = |name: &str| usize::from(Rig::with_image(PW).label(name));
    let (_, mut rig) = boundary(&case_of(chain(127, false)), ST_OK);
    for table in ["PW_STEP", "PW_BEGIN", "PW_BY", "PW_FEND", "PW_LSTART"] {
        filled_to_the_end(&mut rig, "255 goals", table, &format!("{table}_SIZE"), 2);
    }
    filled_to_the_end(&mut rig, "255 goals", "PW_SIZES", "PW_SIZES_SIZE", 3);

    let links = cap("PW_MAX_LINKS");
    let mut arities = vec![31; links / 31];
    arities.insert(0, links % 31);
    let (_, mut rig) = boundary(&fanout(&arities), ST_OK);
    filled_to_the_end(&mut rig, "360 links", "PW_LINKS", "PW_LINKS_SIZE", 4);

    let mut proof = vec![Num(1)];
    proof.extend(vec![Save; cap("PW_MAX_SAVED")]);
    let (_, mut rig) = boundary(&case_of(one(&[], &proof)), ST_OK);
    filled_to_the_end(&mut rig, "256 save markers", "PW_SAVED", "PW_SAVED_SIZE", 4);
    filled_to_the_end(&mut rig, "256 save markers", "PW_SAVEB", "PW_SAVEB_SIZE", 4);

    let (_, mut rig) = boundary(&case_of(references(cap("PW_MAX_REFS"))), ST_OK);
    filled_to_the_end(&mut rig, "192 references", "PW_MEMO", "PW_MEMO_SIZE", 2);
    filled_to_the_end(
        &mut rig,
        "192 references",
        "PW_MEMO_BITS",
        "PW_MEMO_BITS_SIZE",
        1,
    );

    let (_, mut rig) = boundary(&case_of(deep(cap("PW_MAX_ENTRIES"))), ST_OK);
    filled_to_the_end(&mut rig, "256 entries", "PW_ENTRIES", "PW_ENTRIES_SIZE", 4);
    filled_to_the_end(&mut rig, "256 entries", "PW_STARTS", "PW_STARTS_SIZE", 4);

    let (_, mut rig) = boundary(&case_of(hypotheses(cap("PW_MAX_HYPS") - 28)), ST_OK);
    filled_to_the_end(&mut rig, "112 hypotheses", "PW_HYPK", "PW_HYPK_SIZE", 4);
}

#[test]
fn a_walk_one_over_a_cap_writes_nothing_in_the_table_after_the_full_one() {
    let cap = |name: &str| usize::from(Rig::with_image(PW).label(name));

    let case = case_of(deep(cap("PW_MAX_ENTRIES") + 1));
    let (_, mut rig) = boundary(&case, STACK);
    assert_eq!(
        bytes_at(&mut rig, "PW_STARTS", 2),
        first_step(&case).to_le_bytes()
    );
    assert_eq!(
        bytes_at(&mut rig, "PW_SAVED", 8),
        primed_at(&rig, "PW_SAVED", 8)
    );

    let mut proof = vec![Num(1)];
    proof.extend(vec![Save; cap("PW_MAX_SAVED") + 1]);
    let case = case_of(one(&[], &proof));
    let (_, mut rig) = boundary(&case, SAVED);
    assert_eq!(
        bytes_at(&mut rig, "PW_MEMO", 8),
        primed_at(&rig, "PW_MEMO", 8)
    );
    assert_eq!(
        bytes_at(&mut rig, "PW_FEND", 2),
        first_step(&case).to_le_bytes()
    );

    let case = case_of(chain(128, true));
    let (_, mut rig) = boundary(&case, GOALS);
    let library = decode(&case.bytes).unwrap();
    let host = mirror(&library, &case.bytes, usize::from(case.n)).unwrap();
    let z = read_table(&mut rig);
    assert_eq!(z.rows.len(), cap("PW_MAX_GOALS"));
    for (g, (got, want)) in z.rows.iter().zip(&host.rows).enumerate() {
        let (a, b) = if g + 1 < z.rows.len() {
            (got.clone(), want.clone())
        } else {
            let keep = |r: &Row| Row {
                subgoals: Vec::new(),
                ..r.clone()
            };
            (keep(got), keep(want))
        };
        assert_eq!(a, b, "goal {g}");
    }
}
