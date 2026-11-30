use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::{Failure, drive_with};
use mcpack::mm::{self, Grammar};

fn shipped(name: &str) -> (String, Vec<u8>) {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).expect("the source reads");
    let bytes = std::fs::read(format!("{dir}/{name}.mclib")).expect("the library reads");
    (src, bytes)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    theorems: usize,
    steps: usize,
    applies: usize,
    closes: usize,
    refused: usize,
}

/// Every theorem of a shipped library, its own proof taken on the model and the Z80, the whole
/// state compared after each step.
fn sweep(name: &str, base: u16, every: usize) -> Tally {
    let (src, bytes) = shipped(name);
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let mut tally = Tally::default();
    for (i, theorem) in db.theorems().enumerate() {
        if i % every != 0 {
            continue;
        }
        let label = db.stmt(theorem).label.clone();
        let driven = match drive_with(&catalog, theorem, |_, _| {}) {
            Ok(driven) => driven,
            Err(Failure::Original(_)) => continue,
            Err(e) => panic!("{label}: {e:?}"),
        };
        let log: Vec<_> = driven.trial.log().to_vec();
        let Some(mut both) = Both::start(&bytes, base, &mirror, &label) else {
            continue;
        };
        tally.theorems += 1;
        for (n, logged) in log.iter().enumerate() {
            let (status, error) = both.step(logged.step.goal, logged.step.act);
            assert_eq!((status, error), (OK, None), "{name} {label} step {n}");
            both.compare(&format!("{name} {label} step {n}"));
            tally.steps += 1;
            match logged.step.act {
                mcedit::Act::Apply(_) => tally.applies += 1,
                mcedit::Act::Close(_) => tally.closes += 1,
            }
        }
    }
    tally
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn a_sample_of_every_shipped_library_leaves_the_z80_equal_to_the_model() {
    for (name, every, base) in [
        ("prop", 7, WS_BELOW),
        ("pred", 23, WS_ACROSS),
        ("ring", 61, WS_ABOVE),
    ] {
        let tally = sweep(name, base, every);
        println!("{name}: {tally:?}");
        assert!(tally.theorems > 0 && tally.applies > 0 && tally.closes > 0);
    }
}
