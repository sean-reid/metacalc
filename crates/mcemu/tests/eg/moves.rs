use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive;
use mcpack::mm::Grammar;

/// The workspace holds offsets only: moved to another address before every step, the old place
/// overwritten, a session goes on to the state the model has.
#[test]
fn a_workspace_moved_between_steps_goes_on_to_the_models_state() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let places = [WS_ABOVE, WS_BELOW, WS_ACROSS, WS_BELOW];
    let mut moves = 0;
    for label in ["a1i", "t1", "bk"] {
        let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
        let mut both = Both::start(&library, WS_BELOW, &mirror, label).unwrap();
        for (n, logged) in driven.trial.log().iter().enumerate() {
            let to = places[n % places.len()];
            assert_ne!(both.eg.base, to);
            both.eg.move_to(to);
            moves += 1;
            let (status, error) = both.step(logged.step.goal, logged.step.act);
            assert_eq!((status, error), (OK, None), "{label} step {n} at {to:04X}");
            both.compare(&format!("{label} step {n} at {to:04X}"));
        }
    }
    assert!(moves >= 8);
}
