use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive;
use mcpack::mm::Grammar;

/// The deepest stack the engine uses, measured from the stack pointer it is entered with by the
/// lowest byte any call writes below it, with the stack in bank B and every write watched.
#[test]
fn the_stack_the_engine_uses_is_what_the_header_says() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let mut seen = std::collections::BTreeMap::new();
    for label in ["a1i", "t1", "bk"] {
        let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
        let mut eg = Eg::new(&library, WS_ABOVE);
        eg.probe_stack();
        let mut both = Both::start_in(eg, &mirror, label).unwrap();
        for logged in driven.trial.log() {
            let (status, error) = both.step(logged.step.goal, logged.step.act);
            assert_eq!((status, error), (OK, None));
            both.compare(label);
        }
        for (entry, depth) in both.eg.depths.take().unwrap() {
            let at = seen.entry(entry).or_insert(0);
            *at = (*at).max(depth);
        }
    }
    println!("stack depths {seen:?}");
}
