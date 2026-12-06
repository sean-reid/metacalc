use crate::library::shipped;
use crate::mirror::Mirror;
use crate::rig::*;
use crate::scanlib::*;
use mcedit::oracle::{End, drive_with};
use mcedit::{Catalog, Trial, fits};
use mcpack::mm::{self, Grammar};
use std::collections::HashSet;

/// The goals of the heap cap r1a found, by theorem and step.
pub const CAPPED: [(&str, usize); 12] = [
    ("tfrlem1", 69),
    ("tz7.44-2", 76),
    ("tz7.44-2", 77),
    ("00id", 73),
    ("mul02lem1", 71),
    ("cnegex", 77),
    ("grprcan", 49),
    ("rglcom4d", 54),
    ("rglcom4d", 55),
    ("rglcom4d", 56),
    ("rglcom4d", 57),
    ("ringcom", 62),
];

/// The median goal and the ten heaviest by assertions that fit, from the cost study.
pub const NAMED: [(&str, usize); 11] = [
    ("raleqbi1dv", 1),
    ("speiv", 2),
    ("elimhyp", 2),
    ("equid", 2),
    ("axmulgt0", 2),
    ("opelxp", 9),
    ("opelopab2a", 3),
    ("opelopab2a", 2),
    ("trel", 5),
    ("rngdir", 43),
    ("grprcan", 44),
];

/// What a scan sweep saw.
#[derive(Debug, Default)]
pub struct Sweep {
    pub goals: usize,
    pub found: usize,
    pub extras: usize,
    /// Goals a stored tree of an assertion that is not provable fits by its bytes, which the section does not list.
    pub unlisted: usize,
    pub longest_goal: usize,
    pub visited: Vec<(String, usize)>,
    pub finished: usize,
    pub ended_early: usize,
    pub failed: usize,
}

/// Each assertion's parse and whether it is of the provable typecode, once.
struct Parsed {
    trees: Vec<Option<std::rc::Rc<mcpack::mm::Parsed>>>,
}

fn parse_all(mirror: &Mirror) -> Parsed {
    let trees = (0..mirror.catalog.assertion_count())
        .map(|n| {
            let id = mirror.catalog.assertion(n).unwrap();
            let db = mirror.db;
            let provable = db.syms[db.stmt(id).expr[0] as usize].name == "|-";
            mirror.catalog.parsed(id).ok().filter(|_| provable)
        })
        .collect();
    Parsed { trees }
}

fn fitting(t: &Trial, mirror: &Mirror, cache: &Parsed, goal: u32) -> HashSet<u16> {
    let session = t.session();
    let term = session.goal(goal).unwrap().term;
    let theorem = mirror.catalog.number(session.theorem()).unwrap();
    let mut fit = HashSet::new();
    for (n, tree) in cache.trees.iter().enumerate().take(theorem) {
        if let Some(parsed) = tree
            && fits(session.store(), mirror.db, term, &parsed.conclusion)
        {
            fit.insert(n as u16);
        }
    }
    fit
}

/// lib_scan on the goal of every `every`th goal, and on the named ones, of the replayed proofs of
/// a shipped library: the numbers it finds are the model's `fits` less the syntax axioms, which
/// the model's runs say too, in the section's order. The section lists provable assertions only,
/// so every hit fits; ring's `weq` (906) has a stored tree that three of the goals fit by their bytes.
pub fn scan_sweep(
    name: &str,
    every: usize,
    named: &[(&str, usize)],
    part: (usize, usize),
) -> Sweep {
    let (src, bytes) = shipped(name);
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let host = Host::of(&bytes);
    let cache = parse_all(&mirror);
    let unusable: Vec<u16> = (0..cache.trees.len())
        .filter(|&n| cache.trees[n].is_none())
        .map(|n| n as u16)
        .collect();
    assert!(
        !unusable.is_empty(),
        "{name}: the syntax axioms are unusable"
    );
    assert!(
        unusable.iter().all(|n| !host.order.contains(n)),
        "{name}: the candidate order lists an assertion that is not provable"
    );
    assert!(
        host.arities.iter().all(|&a| a <= 15),
        "{name}: no arity passes 15"
    );
    let mut eg = Eg::new(&bytes, WS_BELOW);
    eg.rig.sp = STACK_TOP;
    let place = eg.place();
    let mut sweep = Sweep::default();
    let (mut index, mut extras) = (0usize, 0usize);
    let mut at_theorem = 0usize;
    for (at, theorem) in db.theorems().enumerate() {
        if at % part.1 != part.0 {
            continue;
        }
        let label = db.stmt(theorem).label.clone();
        let number = catalog.number(theorem).unwrap();
        let step = std::cell::Cell::new(0usize);
        let driven = drive_with(&catalog, theorem, |t, goal| {
            let at = step.replace(step.get() + 1);
            let gi = index;
            index += 1;
            if t.session().is_bare(goal) {
                return;
            }
            let wanted = named.iter().any(|&(l, s)| l == label && s == at);
            if gi % every != 0 && !wanted {
                return;
            }
            let mut term = Vec::new();
            mirror.resolved(
                t.session().store(),
                t.session().goal(goal).unwrap().term,
                &mut term,
            );
            assert!(
                goal_ok(&host, &term),
                "{name} {label} {at}: {} bytes",
                term.len()
            );
            let want = model_hits(&catalog, &mirror.syntax, &term, number);
            let fit = fitting(t, &mirror, &cache, goal);
            let (got, _) = {
                let mut found = Vec::new();
                let mut next = 0u16;
                let mut calls = 0usize;
                loop {
                    calls += 1;
                    assert!(
                        calls <= 2 * number + 4,
                        "{name} {label} {at}: lib_scan did not reach its end, next is {next}"
                    );
                    let s = eg.rig.scan_call(
                        place,
                        [next, number as u16, 2000, place.arities],
                        &term,
                        Some(&host.arities),
                        None,
                    );
                    match s.status {
                        OK => {
                            found.push(s.hl);
                            next = s.next;
                        }
                        11 => next = s.next,
                        12 => break (found, 0),
                        other => panic!("{name} {label} {at}: status {other}"),
                    }
                }
            };
            assert_eq!(got, want, "{name} {label} step {at}: the mirror");
            let got_set: HashSet<u16> = got.iter().copied().collect();
            assert!(
                fit.is_subset(&got_set),
                "{name} {label} step {at}: a fitting assertion is missed"
            );
            for n in got_set.difference(&fit) {
                println!("{name} {label} step {at}: {n} is found and does not fit");
                extras += 1;
            }
            for &n in &unusable {
                let n = usize::from(n);
                if n < number
                    && !host.syntax.contains(&(n as u16))
                    && host.conclusions[n]
                        .as_ref()
                        .is_some_and(|c| host.fits(&term, c))
                {
                    let other = catalog.assertion(n).unwrap();
                    println!(
                        "{name} {label} step {at}: {} (assertion {n}) fits by its bytes and is not listed",
                        db.stmt(other).label
                    );
                    sweep.unlisted += 1;
                }
            }
            if wanted {
                sweep.visited.push((label.clone(), at));
            }
            sweep.goals += 1;
            sweep.found += got.len();
            sweep.longest_goal = sweep.longest_goal.max(term.len());
        });
        match driven {
            Ok(d) if matches!(d.end, End::Finished) => sweep.finished += 1,
            Ok(_) => sweep.ended_early += 1,
            Err(_) => sweep.failed += 1,
        }
        at_theorem += 1;
    }
    for &(label, at) in named {
        assert_eq!(
            sweep
                .visited
                .iter()
                .filter(|v| v.0 == label && v.1 == at)
                .count(),
            1,
            "{name}: the named goal {label} step {at} was visited once"
        );
    }
    assert_eq!(sweep.visited.len(), named.len(), "{name}: only the named");
    sweep.extras = extras;
    println!("{name}: {sweep:?} over {at_theorem} theorems");
    sweep
}

/// The sweep's counts: goals scanned, candidates found, extras, longest goal, proofs finished, proofs that end early and
/// proofs the driver fails on.
#[track_caller]
fn counts(s: &Sweep, want: [usize; 7]) {
    assert_eq!(
        [
            s.goals,
            s.found,
            s.extras,
            s.longest_goal,
            s.finished,
            s.ended_early,
            s.failed
        ],
        want,
        "{s:?}"
    );
}

macro_rules! prop_part {
    ($name:ident, $k:expr, $want:expr) => {
        #[test]
        #[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
        fn $name() {
            let s = scan_sweep("prop", 1, &[], ($k, 4));
            counts(&s, $want);
            assert_eq!(s.unlisted, 0, "no goal fits the conclusion of a theorem the section does not list");
        }
    };
}

prop_part!(
    lib_scan_finds_what_fits_on_every_goal_of_prop_part_0_of_4,
    0,
    [594, 52_483, 0, 55, 189, 0, 0]
);
prop_part!(
    lib_scan_finds_what_fits_on_every_goal_of_prop_part_1_of_4,
    1,
    [635, 53_148, 0, 27, 189, 0, 0]
);
prop_part!(
    lib_scan_finds_what_fits_on_every_goal_of_prop_part_2_of_4,
    2,
    [619, 54_289, 0, 17, 189, 0, 0]
);
prop_part!(
    lib_scan_finds_what_fits_on_every_goal_of_prop_part_3_of_4,
    3,
    [625, 55_248, 0, 22, 189, 0, 0]
);

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn lib_scan_finds_what_fits_on_a_spread_of_goals_of_pred() {
    let s = scan_sweep("pred", 12, &[], (0, 1));
    counts(&s, [344, 37_046, 0, 35, 1127, 0, 0]);
    assert_eq!(
        s.unlisted, 0,
        "no goal fits the conclusion of a theorem the section does not list"
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn lib_scan_finds_what_fits_on_a_spread_of_goals_of_ring_and_on_the_named_ones() {
    let mut named: Vec<(&str, usize)> = NAMED.to_vec();
    named.extend(CAPPED);
    let s = scan_sweep("ring", 60, &named, (0, 1));
    counts(&s, [350, 63_336, 0, 95, 3037, 14, 0]);
    assert_eq!(
        s.unlisted, 3,
        "goals the stored tree of weq fits: sbsbc 2, ordsuci 5, cnegex2 8"
    );
}

/// Every syntax axiom of each library has a stored tree, so a scan that did not know them would
/// find them; the unusable assertions that are not syntax axioms are the theorems of another typecode.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_unusable_assertions_of_the_three_libraries_have_trees_or_not_as_counted() {
    for (name, syntax, unusable_theorems) in [("prop", 12, 0), ("pred", 18, 2), ("ring", 123, 2)] {
        let (src, bytes) = shipped(name);
        let db = mm::parse(src.into_bytes()).unwrap();
        let host = Host::of(&bytes);
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&db, &grammar, crc(&bytes));
        let (mut without, mut syntax_with_tree, mut theorem_with_tree) = (0, 0, 0);
        let (mut syn, mut thm) = (0, 0);
        for n in 0..catalog.assertion_count() {
            let id = catalog.assertion(n).unwrap();
            let provable = db.syms[db.stmt(id).expr[0] as usize].name == "|-";
            if provable {
                continue;
            }
            let has = host.conclusions[n].is_some();
            if host.syntax.contains(&(n as u16)) {
                syn += 1;
                syntax_with_tree += usize::from(has);
            } else {
                thm += 1;
                theorem_with_tree += usize::from(has);
            }
            without += usize::from(!has);
        }
        println!(
            "{name}: {syn} syntax axioms ({syntax_with_tree} with a tree), {thm} other assertions of another typecode ({theorem_with_tree} with a tree)"
        );
        assert_eq!((syn, thm), (syntax, unusable_theorems), "{name}");
        assert_eq!(
            syntax_with_tree, syntax,
            "{name}: every syntax axiom has a stored tree"
        );
        assert_eq!(
            theorem_with_tree, unusable_theorems,
            "{name}: every other assertion of another typecode has a stored tree"
        );
        assert_eq!(without, 0, "{name}: none of them is without a tree");
    }
}

/// The trees section's start and length, from the library's trailer.
fn trees_section(bytes: &[u8]) -> (usize, usize) {
    let end = bytes.len() - 6;
    let count = usize::from(bytes[end]);
    let table = end - 9 * count;
    (0..count)
        .map(|i| &bytes[table + 9 * i..table + 9 * i + 9])
        .find(|row| row[0] == 3)
        .map(|row| {
            let word = |at: usize| u32::from_le_bytes(row[at..at + 4].try_into().unwrap()) as usize;
            (word(1), word(5))
        })
        .expect("a trees section")
}

/// Groups of trees are placed so that none crosses a 16 KB chunk of the library: the writer pads to
/// the next chunk. The count of groups that are padded, and of those that cross, per library.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn no_group_of_trees_of_the_three_libraries_crosses_a_chunk() {
    const CHUNK: usize = 1 << 14;
    for (name, want_padded) in [("prop", 1), ("pred", 1), ("ring", 4)] {
        let (_, bytes) = shipped(name);
        let lib = mcpack::library::decode(&bytes)
            .unwrap()
            .sections
            .unwrap()
            .trees
            .unwrap();
        let (start, _) = trees_section(&bytes);
        let table = start + 2 + 3 * lib.syntax.len();
        let row = |m: usize| {
            u32::from_le_bytes(bytes[table + 4 * m..table + 4 * m + 4].try_into().unwrap()) as usize
        };
        let (mut padded, mut crossing, mut straddling_rows) = (0, 0, 0);
        for (m, item) in lib.items.iter().enumerate() {
            let own: usize = item
                .iter()
                .map(|t| {
                    1 + t.as_ref().map_or(0, |t| t.nodes.len())
                        + 2 * usize::from(t.as_ref().is_some_and(|t| t.nodes.len() > 253))
                })
                .sum();
            if (table + 4 * m) % CHUNK > CHUNK - 4 {
                straddling_rows += 1;
            }
            if m + 1 < lib.items.len() && row(m + 1) - row(m) > own {
                padded += 1;
            }
            if row(m) / CHUNK != (row(m) + own - 1) / CHUNK {
                crossing += 1;
            }
        }
        println!(
            "{name}: {} groups, {padded} padded to the next chunk, {crossing} cross a chunk, {straddling_rows} rows straddle one",
            lib.items.len()
        );
        assert_eq!(crossing, 0, "{name}");
        assert_eq!(
            (padded, straddling_rows),
            (want_padded, 0),
            "{name}: the groups padded to the next chunk and the rows that straddle one"
        );
    }
}
