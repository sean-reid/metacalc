use crate::damaged::{offset_of, row_of, with};
use crate::scan::{primed, scan_source};
use crate::scanlib::*;
use crate::support::*;
use crate::treelibs::pack_with_sections;
use mcedit::Catalog;
use mcpack::library::{CANDIDATE_ORDER, CHUNK};
use mcpack::mm::StmtId;
use std::rc::Rc;

/// Syntax axioms wn 0, wi 1, wa 2, wt 3 and wz 4 (no statement has its top), then the provable
/// assertions 5 to 16. The section holds [11, 10] for wn, [6, 7, 8, 9, 5] for wi (2, 2, 2, 2
/// nodes then 1, ties by number), [12] for wa, [13] for wt and the bare run [14, 15, 16].
pub const WALK: &str = "$c wff |- ( ) -> & -. T. Z $.\n$v p q r s $.\n\
    wp $f wff p $.\nwq $f wff q $.\nwr $f wff r $.\nws $f wff s $.\n\
    wn $a wff -. p $.\nwi $a wff ( p -> q ) $.\nwa $a wff ( p & q ) $.\n\
    wt $a wff T. $.\nwz $a wff Z $.\n\
    a5 $a |- ( p -> q ) $.\na6 $a |- ( ( p -> q ) -> r ) $.\n\
    a7 $a |- ( p -> ( q -> r ) ) $.\na8 $a |- ( -. p -> q ) $.\n\
    a9 $a |- ( p -> T. ) $.\na10 $a |- -. p $.\na11 $a |- -. ( p -> q ) $.\n\
    a12 $a |- ( p & q ) $.\na13 $a |- T. $.\na14 $a |- p $.\na15 $a |- q $.\n\
    a16 $a |- q $.\n";

pub const WN: u8 = 0;
pub const WI: u8 = 1;
pub const WA: u8 = 2;
pub const WT: u8 = 3;
pub const WZ: u8 = 4;
pub const P: u8 = 0x80;
pub const Q: u8 = 0x81;
pub const R: u8 = 0x82;
/// The last assertion is never a candidate, since the bound is below the assertion count.
pub const BOUND_MAX: u16 = 16;

pub struct Fixture {
    pub bytes: Vec<u8>,
    pub host: Host,
    pub catalog: Rc<Catalog<'static>>,
    pub syntax: Vec<StmtId>,
}

pub fn fixture(src: &str) -> Fixture {
    let bytes = pack_with_sections(src);
    let host = Host::of(&bytes);
    let catalog = leaked_catalog(src);
    Fixture {
        syntax: syntax_stmts(&catalog, &host),
        catalog,
        host,
        bytes,
    }
}

impl Fixture {
    pub fn walk(&self, goal: &[u8]) -> Vec<u16> {
        self.host.walk(goal)
    }

    /// Where entry `i` of the section lies in the library.
    pub fn entry_at(&self, i: usize) -> usize {
        offset_of(&self.bytes, CANDIDATE_ORDER) as usize + 6 + 2 * self.host.arities.len() + 4 * i
    }

    /// The library with the child bytes of the entry for assertion `number` changed.
    pub fn forged(&self, number: u16, c1: u8, c2: u8) -> Vec<u8> {
        let i = self.host.order.iter().position(|&n| n == number).unwrap();
        let mut bytes = self.bytes.clone();
        let at = self.entry_at(i);
        bytes[at + 2] = c1;
        bytes[at + 3] = c2;
        bytes
    }
}

fn goals() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("wi of variables", vec![WI, P, Q]),
        ("wi, unknown first", vec![WI, 0xFF, 7, Q]),
        ("wi of wi and wi", vec![WI, WI, P, Q, WI, Q, R]),
        ("wi of wn", vec![WI, WN, P, Q]),
        ("wn of a variable", vec![WN, P]),
        ("wn of wi", vec![WN, WI, P, Q]),
        ("wa", vec![WA, P, Q]),
        ("wt", vec![WT]),
        ("wz, a top with no run", vec![WZ]),
        ("a variable of the theorem", vec![P]),
    ]
}

#[test]
fn every_hit_comes_in_the_models_order_through_to_the_end_at_every_budget() {
    let f = fixture(WALK);
    assert_eq!(f.host.order, [11, 10, 6, 7, 8, 9, 5, 12, 13, 14, 15, 16]);
    assert_eq!(f.host.starts, [0, 2, 7, 8, 9, 9]);
    let mut rig = primed(&f.bytes);
    let (mut hits, mut calls_total) = (0, 0);
    for (name, goal) in goals() {
        for bound in [BOUND_MAX, 12, 6, 5, 0] {
            let want = model_hits(&f.catalog, &f.syntax, &goal, usize::from(bound));
            assert_eq!(
                want,
                f.host.expected(&goal, usize::from(bound)),
                "{name}: the model and the section's order"
            );
            for budget in [1, 2, 7, 8, 9, 15, 16, 17, 23, 64, 1000] {
                let (got, calls) =
                    rig.scan_all(READER, &goal, Some(&f.host.arities), bound, budget);
                assert_eq!(got, want, "{name}, bound {bound}, budget {budget}");
                hits += got.len();
                calls_total += calls;
            }
        }
    }
    println!("hits {hits} in {calls_total} calls");
    assert_eq!(
        (hits, calls_total),
        (550, 1420),
        "the model's hits over every goal, bound and budget, and the calls the Z80 made for them"
    );
}

#[test]
fn the_bound_skips_an_entry_at_it_and_looks_at_one_below_it_and_the_place_moves_past_each() {
    let f = fixture(WALK);
    let mut rig = primed(&f.bytes);
    let goal = vec![WI, P, Q];
    let walk = f.walk(&goal);
    let hits = model_hits(&f.catalog, &f.syntax, &goal, 16);
    assert_eq!(hits, [5, 14, 15]);
    for &n in &hits {
        let k = walk.iter().position(|&w| w == n).unwrap() as u16;
        let at = rig.scan_call(
            READER,
            [k, n, 1, READER.arities],
            &goal,
            Some(&f.host.arities),
            None,
        );
        assert_eq!(
            (at.status, at.next, at.budget),
            (ST_MORE, k + 1, 0),
            "bound {n}: the entry is skipped"
        );
        let past = rig.scan_call(READER, [k, n + 1, 1, READER.arities], &goal, None, None);
        assert_eq!(
            (past.status, past.hl, past.next, past.budget),
            (ST_OK, n, k + 1, 0),
            "bound {}: the entry is looked at",
            n + 1
        );
    }
}

/// One call of 8 units at the place of the entry with `number`: whether the entry was compared
/// (it took all 8, so the block says the next place and 0 left) and what was found.
fn one_entry(rig: &mut Rig, f: &Fixture, goal: &[u8], number: u16) -> (bool, Option<u16>) {
    let k = f.walk(goal).iter().position(|&w| w == number).unwrap() as u16;
    let s = rig.scan_call(
        READER,
        [k, BOUND_MAX, 8, READER.arities],
        goal,
        Some(&f.host.arities),
        None,
    );
    let compared = s.next == k + 1 && s.budget == 0;
    assert!(
        matches!(s.status, ST_OK | ST_MORE | ST_END),
        "status {}",
        s.status
    );
    (compared, (s.status == ST_OK).then_some(s.hl))
}

/// (what the case shows, goal, assertion, entry bytes forged (none: as written), compared, found)
type Clause = (&'static str, Vec<u8>, u16, Option<(u8, u8)>, bool, bool);

fn clauses() -> Vec<Clause> {
    let g1 = vec![WI, WI, P, Q, WI, Q, R];
    let unknown = vec![WI, 0xFF, 7, P];
    let equal = vec![WI, WN, P, Q];
    let one_child = vec![WN, P];
    vec![
        (
            "80h passes under a syntax child",
            g1.clone(),
            5,
            None,
            true,
            true,
        ),
        (
            "80h and an equal index pass",
            g1.clone(),
            6,
            None,
            true,
            true,
        ),
        (
            "an unknown child passes any byte",
            unknown.clone(),
            8,
            None,
            true,
            true,
        ),
        (
            "a variable of the theorem refuses a syntax byte",
            unknown,
            7,
            None,
            false,
            false,
        ),
        ("an equal index passes", equal.clone(), 8, None, true, true),
        ("a different index is refused", equal, 6, None, false, false),
        (
            "a root with one child: FFh meets no child",
            one_child.clone(),
            10,
            None,
            true,
            true,
        ),
        (
            "a variable child is refused for a syntax byte",
            one_child.clone(),
            11,
            None,
            false,
            false,
        ),
        (
            "7Fh is refused where the byte is a plain index",
            vec![WI, WI, P, Q, P],
            8,
            None,
            false,
            false,
        ),
        (
            "7Fh passes",
            vec![WI, WI, P, Q, P],
            8,
            Some((0x7F, P)),
            true,
            false,
        ),
        (
            "the bytes are trusted over a tree that fits",
            g1,
            5,
            Some((WN, P)),
            false,
            false,
        ),
        (
            "7Fh does not pass for a variable of the theorem",
            vec![WI, P, Q],
            9,
            Some((P, 0x7F)),
            false,
            false,
        ),
        (
            "7Fh passes for a syntax child",
            vec![WI, P, WN, Q],
            9,
            Some((P, 0x7F)),
            true,
            false,
        ),
        (
            "no child there takes FFh, 80h and 7Fh only",
            one_child,
            10,
            Some((P, WI)),
            false,
            false,
        ),
    ]
}

#[test]
fn each_clause_of_the_filter_decides_and_a_forged_entry_shows_it_runs() {
    let f = fixture(WALK);
    let mut shown = 0;
    for (what, goal, number, forge, compared, found) in clauses() {
        let bytes = match forge {
            Some((c1, c2)) => f.forged(number, c1, c2),
            None => f.bytes.clone(),
        };
        let mut rig = primed(&bytes);
        let got = one_entry(&mut rig, &f, &goal, number);
        let fits = model_hits(&f.catalog, &f.syntax, &goal, 16).contains(&number);
        assert_eq!(got, (compared, found.then_some(number)), "{what}");
        if forge.is_none() {
            assert_eq!(fits, found, "{what}: honest bytes agree with the model");
        } else if what.starts_with("the bytes are trusted") || what.starts_with("no child") {
            assert!(fits, "{what}: the tree fits");
        }
        shown += 1;
    }
    assert_eq!(shown, 14);
}

#[test]
fn each_inequality_of_the_starts_broken_answers_3_with_the_block_as_it_was() {
    let f = fixture(WALK);
    let tops = f.host.arities.len();
    let start_at = |s: usize| offset_of(&f.bytes, CANDIDATE_ORDER) as usize + 4 + 2 * s;
    let cases: [(&str, Vec<u8>, usize, u16); 4] = [
        ("start[root] above start[root + 1]", vec![WI, P, Q], 1, 8),
        ("start[root + 1] above count", vec![WI, P, Q], 2, 13),
        ("start[tops] above count", vec![WI, P, Q], tops, 13),
        (
            "start[tops] above count, a variable root",
            vec![P],
            tops,
            13,
        ),
    ];
    for (what, goal, s, value) in cases {
        let mut bytes = f.bytes.clone();
        bytes[start_at(s)..start_at(s) + 2].copy_from_slice(&value.to_le_bytes());
        let mut rig = primed(&bytes);
        let before = rig.peek(READER.block, 8);
        let s = rig.scan_call(
            READER,
            [3, BOUND_MAX, 9, READER.arities],
            &goal,
            Some(&f.host.arities),
            None,
        );
        assert_eq!(s.status, 3, "{what}");
        let mut block = Vec::new();
        for w in [3u16, BOUND_MAX, 9, READER.arities] {
            block.extend(w.to_le_bytes());
        }
        assert_eq!(rig.peek(READER.block, 8), block, "{what}: the block");
        assert_ne!(before, vec![0; 8]);
    }
    let mut rig = primed(&f.bytes);
    let ok = rig.scan_call(
        READER,
        [3, BOUND_MAX, 9, READER.arities],
        &[WI, P, Q],
        Some(&f.host.arities),
        None,
    );
    assert_ne!(ok.status, 3, "the undamaged library");
}

#[test]
fn a_library_without_the_section_says_9_and_a_next_past_the_walk_says_5() {
    let f = fixture(WALK);
    let none = with(&f.bytes, |b| {
        let row = row_of(b, CANDIDATE_ORDER);
        b[row] = 0x63;
    });
    let mut rig = primed(&none);
    let have = primed(&f.bytes).sections().1;
    assert_eq!(have & 128, 128);
    assert_eq!(rig.sections(), (ST_OK, have & !128));
    let s = rig.scan_call(
        READER,
        [0, BOUND_MAX, 9, READER.arities],
        &[WI, P, Q],
        Some(&f.host.arities),
        None,
    );
    assert_eq!(s.status, 9);
    let mut rig = primed(&f.bytes);
    let goal = vec![WI, P, Q];
    assert_eq!(f.walk(&goal).len(), 8);
    let over = rig.scan_call(
        READER,
        [9, BOUND_MAX, 5, READER.arities],
        &goal,
        Some(&f.host.arities),
        None,
    );
    assert_eq!(over.status, 5);
    assert_eq!(rig.peek(READER.block, 6), [9, 0, 16, 0, 5, 0]);
    let end = rig.scan_call(READER, [8, BOUND_MAX, 5, READER.arities], &goal, None, None);
    assert_eq!((end.status, end.next, end.budget), (ST_END, 8, 5));
    let last = rig.scan_call(READER, [6, BOUND_MAX, 5, READER.arities], &goal, None, None);
    assert_eq!((last.status, last.hl, last.next), (ST_OK, 15, 7));
}

#[test]
fn a_skipped_or_refused_entry_takes_1_unit_and_a_compared_one_8() {
    let f = fixture(WALK);
    let mut rig = primed(&f.bytes);
    let goal = vec![WI, P, Q];
    assert_eq!(
        f.walk(&goal),
        [6, 7, 8, 9, 5, 14, 15, 16],
        "refused, refused, refused, refused, hit, hit, hit, the theorem"
    );
    let call = |rig: &mut Rig, k: u16, bound: u16, budget: u16| {
        let s = rig.scan_call(
            READER,
            [k, bound, budget, READER.arities],
            &goal,
            Some(&f.host.arities),
            None,
        );
        (s.status, s.hl, s.next, s.budget)
    };
    assert_eq!(
        call(&mut rig, 0, BOUND_MAX, 12),
        (ST_OK, 5, 5, 0),
        "4 refused and 1 compared"
    );
    assert_eq!(
        call(&mut rig, 0, BOUND_MAX, 11),
        (ST_MORE, call(&mut rig, 0, BOUND_MAX, 11).1, 4, 7)
    );
    assert_eq!(
        call(&mut rig, 0, BOUND_MAX, 4),
        (ST_MORE, call(&mut rig, 0, BOUND_MAX, 4).1, 4, 0),
        "four refused"
    );
    assert_eq!(
        call(&mut rig, 0, 6, 4),
        (ST_MORE, call(&mut rig, 0, 6, 4).1, 4, 0),
        "four skipped"
    );
    assert_eq!(call(&mut rig, 0, 6, 12), (ST_OK, 5, 5, 0));
    assert_eq!(call(&mut rig, 4, BOUND_MAX, 9), (ST_OK, 5, 5, 1));
    assert_eq!(call(&mut rig, 5, BOUND_MAX, 16), (ST_OK, 14, 6, 8));
    assert_eq!(
        call(&mut rig, 6, BOUND_MAX, 7),
        (ST_OK, 15, 7, 0),
        "below 8 still looks at one entry"
    );
    assert_eq!(call(&mut rig, 5, BOUND_MAX, 12), (ST_OK, 14, 6, 4));
    assert_eq!(
        call(&mut rig, 5, BOUND_MAX, 1),
        (ST_OK, 14, 6, 0),
        "a budget of 1 compares the first entry"
    );
}

/// The assertions whose 8 bytes of rows reach into the next chunk of the library.
fn split_rows(f: &Fixture) -> Vec<usize> {
    let at = offset_of(&f.bytes, mcpack::library::TREES) as usize + 2 + 3 * f.host.arities.len();
    (0..f.host.conclusions.len())
        .filter(|&m| {
            let row = at + 4 * m;
            row % CHUNK > CHUNK - 8
        })
        .collect()
}

#[test]
fn runs_and_rows_that_cross_the_end_of_a_chunk_find_what_the_model_finds() {
    let mut seen = [0usize; 2];
    for (extra, parity) in [(0usize, 1usize), (1, 0)] {
        let f = fixture(&scan_source(4300, extra));
        let tops = f.host.arities.len();
        assert_eq!(tops % 2, parity, "extra {extra}: the syntax axiom count");
        let first = f.entry_at(0);
        let count = f.host.order.len();
        let ends: Vec<usize> = (first / CHUNK + 1..)
            .map(|k| k * CHUNK)
            .take_while(|&e| e < first + 4 * count)
            .filter(|&e| e > first + 8)
            .collect();
        assert!(!ends.is_empty(), "a chunk ends inside the entries");
        let mut rig = primed(&f.bytes);
        let bound = (f.host.conclusions.len() - 1) as u16;
        for &end in &ends {
            assert_eq!(
                (end - first) % 4,
                2 * (1 - parity),
                "the end is in the middle of an entry for an even count of syntax axioms"
            );
            let j = (end - first) / 4;
            let s = (0..tops)
                .find(|&s| {
                    usize::from(f.host.starts[s]) <= j && j < usize::from(f.host.starts[s + 1])
                })
                .unwrap_or(0);
            let mut goal = vec![s as u8];
            for id in 0..f.host.arities[s] {
                goal.extend([0xFF, id]);
            }
            let want = model_hits(&f.catalog, &f.syntax, &goal, usize::from(bound));
            let (got, _) = rig.scan_all(READER, &goal, Some(&f.host.arities), bound, 700);
            assert_eq!(got, want, "extra {extra}, end {end}: the walk");
            let at: Vec<usize> = got
                .iter()
                .map(|n| f.host.order.iter().position(|o| o == n).unwrap())
                .collect();
            assert!(
                at.iter().any(|&p| p + 1 < j) && at.iter().any(|&p| p > j),
                "extra {extra}: hits on both sides of entry {j}"
            );
            seen[0] += 1;
        }
        let split: Vec<usize> = split_rows(&f)
            .into_iter()
            .filter(|&m| f.host.order.contains(&(m as u16)) && m < usize::from(bound))
            .collect();
        assert!(
            !split.is_empty(),
            "extra {extra}: rows reach into a chunk's end"
        );
        for &m in split.iter().take(6) {
            let tree = f.host.conclusions[m].clone().unwrap();
            assert!(goal_ok(&f.host, &tree), "goal of {m}");
            let want = model_hits(&f.catalog, &f.syntax, &tree, usize::from(bound));
            let (got, _) = rig.scan_all(READER, &tree, Some(&f.host.arities), bound, 700);
            assert_eq!(got, want, "extra {extra}, rows of {m}");
            assert!(got.contains(&(m as u16)), "rows of {m}: it fits itself");
            seen[1] += 1;
        }
    }
    assert!(seen[0] >= 2 && seen[1] >= 2, "{seen:?}");
}

#[test]
fn the_syntax_axioms_own_number_is_rejected_when_a_forged_entry_lists_it() {
    let f = fixture(WALK);
    let goal = vec![WI, P, Q];
    let entry = f.host.order.iter().position(|&n| n == 5).unwrap();
    let mut bytes = f.bytes.clone();
    let at = f.entry_at(entry);
    bytes[at..at + 2].copy_from_slice(&u16::from(WI).to_le_bytes());
    assert!(
        f.host.conclusions[usize::from(WI)]
            .as_ref()
            .is_some_and(|tree| f.host.fits(&goal, tree)),
        "the syntax axiom's own tree fits its goal"
    );
    let mut rig = primed(&bytes);
    let (found, _) = rig.scan_all(READER, &goal, Some(&f.host.arities), BOUND_MAX, 100);
    assert_eq!(
        found,
        [14, 15],
        "entry 5 now says 1, which is wi's number, and is not found"
    );
    let place = f.walk(&goal).iter().position(|&n| n == 5).unwrap() as u16;
    let s = rig.scan_call(
        READER,
        [place, BOUND_MAX, 8, READER.arities],
        &goal,
        None,
        None,
    );
    assert_eq!(
        (s.status, s.next, s.budget),
        (ST_MORE, place + 1, 0),
        "the entry was compared and rejected"
    );
}

#[test]
fn the_checks_of_a_call_come_in_the_order_the_header_gives() {
    let f = fixture(WALK);
    let goal = vec![WI, P, Q];
    let table = Some(f.host.arities.as_slice());
    let status = |bytes: &[u8], block: [u16; 4], goal: &[u8]| {
        primed(bytes)
            .scan_call(READER, block, goal, table, None)
            .status
    };
    let (past, arities) = (BOUND_MAX + 99, READER.arities);
    let without = with(&f.bytes, |b| {
        let row = row_of(b, CANDIDATE_ORDER);
        b[row] = 0x63;
    });
    let tops = f.host.arities.len();
    let start = offset_of(&f.bytes, CANDIDATE_ORDER) as usize + 4 + 2 * tops;
    let mut broken = f.bytes.clone();
    broken[start..start + 2].copy_from_slice(&(f.host.order.len() as u16 + 1).to_le_bytes());
    assert_eq!(status(&without, [0, BOUND_MAX, 0, arities], &goal), 2);
    assert_eq!(status(&without, [0, past, 9, arities], &goal), 9);
    assert_eq!(status(&f.bytes, [0, past, 9, arities], &[WI, P]), 5);
    assert_eq!(status(&broken, [0, BOUND_MAX, 9, arities], &[WI, P]), 2);
    assert_eq!(status(&broken, [99, BOUND_MAX, 9, arities], &goal), 3);
    assert_eq!(status(&f.bytes, [99, BOUND_MAX, 9, arities], &goal), 5);
}
