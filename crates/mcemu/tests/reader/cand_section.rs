use crate::damaged::{both, get32, put32, row_of, rows, with};
use crate::scan_order::WALK;
use crate::secrig::*;
use crate::support::*;
use crate::treelibs::pack_with_sections;
use mcpack::library::{CANDIDATE_ORDER, SHAPES, TREES};

/// WALK with a sixth syntax axiom, so the section's length is two off a multiple of four and has
/// room after it.
fn even() -> Vec<u8> {
    let src = WALK
        .replace("T. Z $.", "T. Z Y $.")
        .replace("wz $a wff Z $.", "wz $a wff Z $.\nwy $a wff Y $.");
    pack_with_sections(&src)
}

const HAVE_CAND: u8 = 128;

fn section(bytes: &[u8]) -> (usize, usize) {
    let row = row_of(bytes, CANDIDATE_ORDER);
    (
        get32(bytes, row + 1) as usize,
        get32(bytes, row + 5) as usize,
    )
}

/// The library with `n` more bytes before the table, for a section that grows.
fn roomy(bytes: &[u8], n: usize) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let (_, first) = rows(bytes);
    out.splice(first..first, vec![0u8; n]);
    out
}

fn put16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn a_library_with_the_section_opens_with_bit_7_and_without_it_with_bit_7_clear() {
    let good = even();
    let (mut rig, status, host) = both(&good);
    assert_eq!((status, host), (ST_OK, true));
    let (at, len) = section(&good);
    assert_eq!(
        (at % 4, len % 4),
        (0, 2),
        "the length is two off a multiple of four"
    );
    assert_eq!(rig.sections().1 & HAVE_CAND, HAVE_CAND);
    let state = rig.section_state();
    assert_eq!(state.have & HAVE_CAND, HAVE_CAND);
    let none = with(&good, |b| {
        let row = row_of(b, CANDIDATE_ORDER);
        b[row] = 0x63;
    });
    let (mut rig, status, _) = both(&none);
    assert_eq!(status, ST_OK);
    assert_eq!(rig.sections().1 & HAVE_CAND, 0);
    assert_eq!(rig.section_state().have & HAVE_CAND, 0);
}

#[test]
fn each_damage_of_the_section_is_refused_at_open_beside_the_undamaged_library() {
    let good = even();
    let (at, len) = section(&good);
    let row = row_of(&good, CANDIDATE_ORDER);
    let count = usize::from(u16::from_le_bytes([good[at], good[at + 1]]));
    let assertions = count + 5;
    let tops = usize::from(u16::from_le_bytes([good[at + 2], good[at + 3]]));
    assert_eq!((tops, count), (6, 11));
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("the undamaged library", good.clone()),
        (
            "a length one short",
            with(&good, |b| put32(b, row + 5, len as u32 - 1)),
        ),
        (
            "a length one long",
            with(&good, |b| put32(b, row + 5, len as u32 + 1)),
        ),
        (
            "a count above the assertion count",
            with(&roomy(&good, 4 * (assertions + 1 - count)), |b| {
                let row = row_of(b, CANDIDATE_ORDER);
                put16(b, at, assertions as u16 + 1);
                put32(b, row + 5, (len + 4 * (assertions + 1 - count)) as u32);
            }),
        ),
        (
            "a count at the assertion count",
            with(&roomy(&good, 4 * (assertions - count)), |b| {
                let row = row_of(b, CANDIDATE_ORDER);
                put16(b, at, assertions as u16);
                put32(b, row + 5, (len + 4 * (assertions - count)) as u32);
            }),
        ),
        (
            "tops one above the trees' count",
            with(&roomy(&good, 2), |b| {
                let row = row_of(b, CANDIDATE_ORDER);
                put16(b, at + 2, tops as u16 + 1);
                put32(b, row + 5, len as u32 + 2);
            }),
        ),
        (
            "tops one below the trees' count",
            with(&good, |b| {
                let row = row_of(b, CANDIDATE_ORDER);
                put16(b, at + 2, tops as u16 - 1);
                put32(b, row + 5, len as u32 - 2);
            }),
        ),
        (
            "no trees section",
            with(&good, |b| {
                for id in [TREES, SHAPES] {
                    let row = row_of(b, id);
                    b[row] = 0x63;
                }
            }),
        ),
    ];
    let mut refused = 0;
    for (what, bytes) in cases {
        let (mut rig, status, _) = both(&bytes);
        let want = match what {
            "the undamaged library" => ST_OK,
            "a count at the assertion count" => ST_OK,
            _ => ST_SECTION,
        };
        assert_eq!(status, want, "{what}");
        if status == ST_OK {
            assert_eq!(rig.sections().1 & HAVE_CAND, HAVE_CAND, "{what}");
        } else {
            refused += 1;
        }
    }
    assert_eq!(refused, 6);
}
