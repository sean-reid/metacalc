use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::rows::{Seen, check_tree};
use mcedit::Catalog;
use mcedit::oracle::drive;
use mcpack::mm::Grammar;

/// Theorems of a shipped library, every `every`th and those named, each proof replayed on both sides with the tree checked
/// after every step of a small tree and after every sixth and the last of a large one.
fn library_sample(name: &str, base: u16, every: usize, named: &[&str]) -> (Seen, usize) {
    let (src, bytes) = crate::library::shipped(name);
    let db = mcpack::mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&bytes));
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let mut seen = Seen::default();
    let mut theorems = 0;
    let mut machine = Some(Eg::new(&bytes, base));
    for (i, theorem) in db.theorems().enumerate() {
        let label = db.stmt(theorem).label.clone();
        let chosen = i % every == 0;
        if !chosen && !named.contains(&label.as_str()) {
            continue;
        }
        let driven = drive(&catalog, theorem).unwrap_or_else(|_| panic!("{name} {label} drives"));
        let mut eg = machine.take().unwrap();
        eg.watch = false;
        let mut both =
            Both::start_in(eg, &mirror, &label).unwrap_or_else(|| panic!("{label} starts"));
        both.quiet = true;
        both.thorough = false;
        seen.add(&check_tree(&mut both, &format!("{name} {label} start")));
        let steps = driven.trial.log().len();
        for (n, logged) in driven.trial.log().iter().enumerate() {
            both.taken(
                logged.step.goal,
                logged.step.act,
                &format!("{label} step {n}"),
            );
            let goals = both.trial.session().goal_count();
            if goals <= 40 || n % 6 == 5 || n + 1 == steps {
                seen.add(&check_tree(&mut both, &format!("{name} {label} step {n}")));
            }
        }
        theorems += 1;
        machine = Some(both.eg);
    }
    (seen, theorems)
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_row_and_every_goal_of_a_sample_of_the_shipped_libraries_is_the_models() {
    const LARGEST: [&str; 7] = [
        "rnglz",
        "addrid",
        "ringnegl",
        "00id",
        "oprabidw",
        "tz7.44-2",
        "mul02lem1",
    ];
    let mut got = Vec::new();
    for (name, every, base, named) in [
        ("prop", 8, WS_BELOW, &[][..]),
        ("pred", 12, WS_ACROSS, &[][..]),
        ("ring", 25, WS_ABOVE, &LARGEST[..]),
    ] {
        let (seen, theorems) = library_sample(name, base, every, named);
        println!("{name}: {theorems} theorems, {seen:?}");
        got.push((name, seen, theorems));
    }
    let ring = got[2].1;
    assert!(
        ring.max_goals >= 96,
        "rnglz reaches 96 goals: {}",
        ring.max_goals
    );
    assert_eq!(
        got.iter().map(|g| (g.0, g.2)).collect::<Vec<_>>(),
        [("prop", 95), ("pred", 94), ("ring", 129)],
        "the theorems each library's sample replays"
    );
    for (name, seen, _) in &got {
        assert_eq!(seen.by_standing.iter().sum::<usize>(), seen.rows, "{name}");
    }
    let total = got.iter().fold(Seen::default(), |mut all, g| {
        all.add(&g.1);
        all
    });
    assert!(
        total.by_standing[0] >= FLOOR_OPEN,
        "open rows {}",
        total.by_standing[0]
    );
    assert!(
        total.by_standing[1] >= FLOOR_PARTIAL,
        "partial rows {}",
        total.by_standing[1]
    );
    assert!(
        total.by_standing[2] >= FLOOR_DONE,
        "done rows {}",
        total.by_standing[2]
    );
    assert!(
        total.deep >= FLOOR_DEEP,
        "rows deeper than 8: {}",
        total.deep
    );
    assert!(
        total.trail >= FLOOR_TRAIL && total.trail <= 3 * 47,
        "trail {}",
        total.trail
    );
}

/// A little under what the sample saw: 3,872 open rows, 4,709 partly done, 8,453 done, 2,297 deeper than 8 and 24 trail bytes.
const FLOOR_OPEN: usize = 3_500;
const FLOOR_PARTIAL: usize = 4_200;
const FLOOR_DONE: usize = 7_600;
const FLOOR_DEEP: usize = 2_000;
const FLOOR_TRAIL: usize = 20;
