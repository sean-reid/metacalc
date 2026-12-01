use crate::library::shipped;
use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::snap::*;
use mcedit::oracle::drive;
use mcedit::{Catalog, Step};
use mcpack::mm::{self, Grammar};

/// Every group of a sample of each shipped library's theorems, undone by the copy and by eg_undo
/// and a replay, each checked against the model's Trial::undo. The theorems alternate between
/// groups of one step and groups of three, the steps the proof's own, in the screen's order.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn undo_by_the_copy_equals_the_replay_and_the_model_over_a_sample_of_the_libraries() {
    let mut seen = Vec::new();
    for (name, every, base) in [
        ("prop", 7, WS_BELOW),
        ("pred", 23, WS_ACROSS),
        ("ring", 61, WS_ABOVE),
    ] {
        let (src, bytes) = shipped(name);
        let db = mm::parse(src.into_bytes()).unwrap();
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&db, &grammar, crc(&bytes));
        let mirror = Mirror::new(&db, catalog.clone(), &bytes);
        let (mut theorems, mut single, mut several, mut skipped) = (0, 0, 0, 0);
        let mut machine = Some(Eg::new(&bytes, base));
        for (i, theorem) in db.theorems().enumerate() {
            if i % every != 0 {
                continue;
            }
            let label = db.stmt(theorem).label.clone();
            let Ok(driven) = drive(&catalog, theorem) else {
                skipped += 1;
                continue;
            };
            let steps: Vec<Step> = driven.trial.log().iter().map(|l| l.step).collect();
            let chunk = if theorems % 2 == 0 { 1 } else { 3 };
            let mut both = Both::start_in(machine.take().unwrap(), &mirror, &label)
                .unwrap_or_else(|| panic!("{label} does not start"));
            both.thorough = false;
            for (n, group) in steps.chunks(chunk).enumerate() {
                undo_both_ways(&mut both, group, &format!("{name} {label} group {n}"));
                if group.len() == 1 {
                    single += 1;
                } else {
                    several += 1;
                }
            }
            theorems += 1;
            machine = Some(both.eg);
        }
        println!(
            "{name}: {theorems} theorems, {single} groups of one step, {several} of several, {skipped} skipped"
        );
        seen.push((theorems, single, several, skipped));
    }
    assert_eq!(seen, [(108, 171, 60, 0), (49, 93, 33, 0), (51, 195, 77, 0)]);
}
