//! The headers of one group in lib_scan's window: the walk must end on the group's next row, so a zero header byte inside
//! a group, a group that runs past its chunk and padding that is not zero are bad bytes, while the zero padding that fills
//! a group out to the end of its chunk is stepped over.

use crate::scan::*;
use crate::scan_edges::{goal_of, primed_rig, row_at, row_value};
use crate::scanlib::*;
use crate::support::*;

const ST_BAD: u8 = 3;

/// The size of a tree's bytes in a group, its header included.
fn size(t: &Option<mcpack::library::Tree>) -> usize {
    1 + t
        .as_ref()
        .map_or(0, |t| t.nodes.len() + 2 * usize::from(t.nodes.len() > 253))
}

/// The place of assertion `m` in the walk of `goal`.
fn place_of(host: &Host, m: usize, goal: &[u8]) -> u16 {
    host.walk(goal)
        .iter()
        .position(|&n| usize::from(n) == m)
        .expect("the assertion is in the goal's walk") as u16
}

/// The status of a scan that looks at assertion `m` alone in the library `bytes`, the places the
/// block's next moved and the budget left.
fn status_at(bytes: &[u8], host: &Host, m: usize, goal: &[u8]) -> (u8, u16, u16) {
    let mut rig = primed_rig(bytes);
    let place = place_of(host, m, goal);
    let s = rig.scan_call(
        READER,
        [place, (m + 1) as u16, 1, READER.arities],
        goal,
        Some(&host.arities),
        None,
    );
    (s.status, s.next - place, s.budget)
}

#[test]
fn a_zero_header_byte_inside_a_group_is_bad_bytes_and_the_group_is_not_read_to_it() {
    let good = scan_library(300, 0);
    let host = Host::of(&good);
    let lib = decoded(&good).sections.unwrap().trees.unwrap();
    let at = row_at(&good, &host);
    let with_hyps: Vec<usize> = (0..lib.items.len() - 1)
        .filter(|&m| lib.items[m].len() >= 3)
        .collect();
    assert!(
        with_hyps.len() >= 10,
        "{} groups of 3 trees",
        with_hyps.len()
    );
    let mut bad = 0;
    for &m in with_hyps.iter().take(10) {
        let goal = goal_of(&host, m, 3);
        let before = status_at(&good, &host, m, &goal);
        assert_ne!(before.0, ST_BAD, "group {m} is good");
        let second = row_value(&good, at, m) as usize + size(&lib.items[m][0]);
        assert_ne!(good[second], 0);
        let mut bytes = good.clone();
        bytes[second] = 0;
        let got = status_at(&bytes, &host, m, &goal);
        assert_eq!(
            got,
            (ST_BAD, 0, 1),
            "group {m}: a 0 where the second header is"
        );
        bad += 1;
    }
    assert_eq!(bad, 10);
}

/// A group that the packer padded to the end of its chunk: the library, the group, its last header, its tree's length and
/// the padding that follows it.
struct Padded {
    bytes: Vec<u8>,
    host: Host,
    m: usize,
    header: usize,
    own: usize,
    room: usize,
    at: usize,
}

fn padded(min_room: usize) -> Padded {
    let bytes = scan_library(4300, 0);
    let host = Host::of(&bytes);
    let lib = decoded(&bytes).sections.unwrap().trees.unwrap();
    let at = row_at(&bytes, &host);
    for (m, item) in lib.items.iter().enumerate().take(lib.items.len() - 1) {
        let own: usize = item.iter().map(size).sum();
        let span = (row_value(&bytes, at, m + 1) - row_value(&bytes, at, m)) as usize;
        if span <= own {
            continue;
        }
        let last = own - size(item.last().unwrap());
        let header = row_value(&bytes, at, m) as usize + last;
        let tree = bytes[header] as usize;
        let room = span - own;
        if room >= min_room && tree + room <= 253 && item.last().unwrap().is_some() {
            return Padded {
                bytes,
                host,
                m,
                header,
                own: tree,
                room,
                at,
            };
        }
    }
    panic!("no group padded by {min_room} bytes or more");
}

#[test]
fn a_group_whose_headers_end_at_its_chunk_but_whose_row_lies_beyond_is_bad_bytes() {
    let p = padded(1);
    let goal = goal_of(&p.host, p.m, 3);
    let mut filled = p.bytes.clone();
    filled[p.header] = (p.own + p.room) as u8;
    let same = status_at(&filled, &p.host, p.m, &goal);
    assert_ne!(
        same.0, ST_BAD,
        "a tree that fills the chunk exactly is read"
    );
    let next = p.at + 4 * (p.m + 1);
    for more in [1u32, 8] {
        let mut bytes = filled.clone();
        let row = row_value(&bytes, p.at, p.m + 1) + more;
        bytes[next..next + 3].copy_from_slice(&row.to_le_bytes()[..3]);
        let got = status_at(&bytes, &p.host, p.m, &goal);
        assert_eq!(
            got,
            (ST_BAD, p.m as u16, 1),
            "the next row {more} past the chunk's end"
        );
    }
}

#[test]
fn zero_padding_to_the_end_of_a_chunk_is_stepped_over_and_other_bytes_in_it_are_bad() {
    let p = padded(3);
    let goal = goal_of(&p.host, p.m, 3);
    let good = status_at(&p.bytes, &p.host, p.m, &goal);
    assert_ne!(good.0, ST_BAD, "the padded group as packed");
    let pad = p.header + 1 + p.own;
    assert!(p.bytes[pad..pad + p.room].iter().all(|&b| b == 0));
    for (what, offset) in [("the second", 1), ("the last", p.room - 1)] {
        let mut bytes = p.bytes.clone();
        bytes[pad + offset] = 1;
        let got = status_at(&bytes, &p.host, p.m, &goal);
        assert_eq!(got, (ST_BAD, 0, 1), "{what} padding byte is 1");
    }
}

/// A long header (FFh and a length word) at the last or the one before the last byte of a chunk has its length word read from
/// the spare page that bank C holds while the window is open, whatever it holds there. Every such length lands the next
/// header past the group's end, so the answer is 3 for all of them.
#[test]
fn a_long_header_whose_length_word_runs_past_its_chunk_is_bad_bytes_whatever_the_spare_page_holds()
{
    let p = padded(1);
    let end = row_value(&p.bytes, p.at, p.m + 1) as usize;
    assert_eq!(
        end % 0x4000,
        0,
        "the padded group's next row is a chunk's start"
    );
    let goal = goal_of(&p.host, p.m, 3);
    let row = p.at + 4 * p.m;
    for tail in [1usize, 2] {
        let mut bytes = p.bytes.clone();
        bytes[row..row + 3].copy_from_slice(&((end - tail) as u32).to_le_bytes()[..3]);
        bytes[end - tail] = 0xFF;
        for seed in [
            [0u8, 0],
            [1, 0],
            [0xFD, 0xFF],
            [0xFE, 0xFF],
            [0xFF, 0xFF],
            [0x34, 0x12],
        ] {
            let mut rig = primed_rig(&bytes);
            rig.m.ram_page(SPARE_PAGE)[..2].copy_from_slice(&seed);
            let place = place_of(&p.host, p.m, &goal);
            let s = rig.scan_call(
                READER,
                [place, (p.m + 1) as u16, 1, READER.arities],
                &goal,
                Some(&p.host.arities),
                None,
            );
            assert_eq!(
                (s.status, s.next, s.budget),
                (ST_BAD, place, 1),
                "the length word at {tail} bytes from the chunk's end, the spare page holding {seed:?}"
            );
        }
    }
}

/// A group of one tree that stores no tree for its conclusion (a header of FEh, which the packer writes for a statement with
/// none) is skipped, whatever the byte after it is: here that byte, the next group's first header, names a syntax axiom of
/// no arguments, and a goal of that axiom alone would fit if the byte were read as a node.
#[test]
fn an_assertion_with_no_tree_is_skipped_and_the_next_groups_header_is_not_read_as_its_node() {
    let good = scan_library(300, 0);
    let host = Host::of(&good);
    let lib = decoded(&good).sections.unwrap().trees.unwrap();
    let at = row_at(&good, &host);
    let mut tried = 0;
    for (m, item) in lib.items.iter().enumerate().take(lib.items.len() - 2) {
        if item.len() != 1 || item[0].is_none() {
            continue;
        }
        let start = row_value(&good, at, m) as usize;
        let end = row_value(&good, at, m + 1) as usize;
        if end - start != size(&item[0]) {
            continue;
        }
        let next = usize::from(good[end]);
        if next >= host.arities.len() || host.arities[next] != 0 {
            continue;
        }
        let goal = vec![next as u8];
        if !host.walk(&goal).contains(&(m as u16)) {
            continue;
        }
        let mut bytes = good.clone();
        bytes[start..end].fill(0xFE);
        let got = status_at(&bytes, &host, m, &goal);
        assert!(
            matches!(got.0, 11 | 12) && got.1 == 1,
            "group {m} with no tree is looked at and passed: {got:?}"
        );
        tried += 1;
    }
    assert!(tried >= 3, "{tried} groups tried");
}
