use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive;
use mcpack::mm::Grammar;

/// Every theorem of the fixture library, its own proof taken step by step on the model and on
/// the Z80, the whole state compared after each.
#[test]
fn every_step_of_the_fixture_proofs_leaves_the_z80_equal_to_the_model() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let mut steps = 0;
    for base in [WS_BELOW, WS_ACROSS, WS_ABOVE] {
        for label in ["a1i", "t1"] {
            let theorem = db.find(label).unwrap();
            let driven = drive(&catalog, theorem).unwrap();
            let log: Vec<_> = driven.trial.log().to_vec();
            let mut both = Both::start(&library, base, &mirror, label).unwrap();
            both.compare(&format!("{label} start"));
            for (i, logged) in log.iter().enumerate() {
                let (status, error) = both.step(logged.step.goal, logged.step.act);
                assert_eq!((status, error), (OK, None), "{label} step {i}");
                both.compare(&format!("{label} step {i} at {base:04X}"));
                steps += 1;
            }
        }
    }
    assert!(steps >= 3 * 2 * 3, "{steps}");
}
