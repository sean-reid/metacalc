use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::Catalog;
use mcedit::oracle::drive;
use mcpack::mm::Grammar;

/// The stack the engine uses on the fixture proofs, measured from the stack pointer it is entered with by the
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
            assert_eq!(both.eg.save().status(), OK);
            if let mcedit::Act::Apply(_) = logged.step.act {
                let (_, number) = both.entry_of(logged.step.act);
                let tried = both
                    .eg
                    .try_apply(logged.step.goal as u8, usize::from(number));
                assert_eq!(
                    tried.status(),
                    OK,
                    "{label}: the step the proof takes lists"
                );
            }
            let (status, error) = both.step(logged.step.goal, logged.step.act);
            assert_eq!((status, error), (OK, None));
            both.compare(label);
            assert_eq!(both.eg.unbound().0, OK);
            assert_eq!(both.eg.hyp(0).0, OK);
            for goal in 0..both.trial.session().goal_count() as u8 {
                assert_eq!(both.eg.row(goal).0, OK);
                assert_eq!(both.eg.row_of(goal).0, OK);
            }
        }
        let log = both.eg.log_bytes(LOG_AT);
        assert_eq!(both.eg.restore(LOG_AT).status(), OK, "{label}: restore");
        assert_eq!(both.eg.open(LOG_AT, &log).status(), OK, "{label}: open");
        assert_eq!(both.eg.replay(LOG_AT, 0).status(), OK, "{label}: replay");
        assert_eq!(both.eg.undo(LOG_AT).status(), OK, "{label}: undo");
        assert_eq!(both.eg.replay(LOG_AT, 0).status(), OK, "{label}: replay");
        for (entry, depth) in both.eg.depths.take().unwrap() {
            let at = seen.entry(entry).or_insert(0);
            *at = (*at).max(depth);
        }
    }
    println!("stack depths {seen:?}");
    let seen: Vec<(String, usize)> = seen.into_iter().collect();
    let want = [
        ("EG_APPLY", 12),
        ("EG_CLOSE", 10),
        ("EG_COUNTS", 0),
        ("EG_FOLLOWING", 6),
        ("EG_GOAL", 2),
        ("EG_HYP", 2),
        ("EG_LOG_APPEND", 2),
        ("EG_LOG_SCREEN", 2),
        ("EG_LOG_START", 6),
        ("EG_OPEN", 16),
        ("EG_REPLAY", 18),
        ("EG_RESOLVE", 8),
        ("EG_RESTORE", 4),
        ("EG_ROW", 2),
        ("EG_ROW_OF", 2),
        ("EG_SAVE", 2),
        ("EG_START", 12),
        ("EG_TRY", 14),
        ("EG_UNBOUND", 2),
        ("EG_UNDO", 16),
    ];
    let want: Vec<(String, usize)> = want.iter().map(|&(k, v)| (k.to_string(), v)).collect();
    assert_eq!(seen, want);
}
