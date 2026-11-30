use crate::mirror::Mirror;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::oracle::drive;
use mcedit::{Act, Catalog};
use mcpack::mm::Grammar;

/// T-states of a start and every step of the fixture proofs with the base loaded from a
/// variable and with the base a constant of the build.
fn total(image: Image) -> (u64, usize) {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let (mut spent, mut calls) = (0u64, 0usize);
    for label in ["a1i", "t1"] {
        let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
        let mut eg = Eg::with_image(image, &library, WS_BELOW);
        let regs = eg.regs(0, mirror.number(label) as u16);
        spent += u64::from(eg.call("EG_START", regs).tstates);
        calls += 1;
        for logged in driven.trial.log() {
            let (entry, hl) = match logged.step.act {
                Act::Apply(a) => ("EG_APPLY", mirror.number(&db.stmt(a).label) as u16),
                Act::Close(h) => {
                    let at = driven.trial.session().hypotheses();
                    (
                        "EG_CLOSE",
                        at.iter().position(|&(s, _)| s == h).unwrap() as u16,
                    )
                }
            };
            let regs = eg.regs(logged.step.goal as u8, hl);
            spent += u64::from(eg.call(entry, regs).tstates);
            calls += 1;
        }
    }
    (spent, calls)
}

#[test]
fn the_base_in_a_variable_costs_less_than_a_fifth_over_the_base_as_a_constant() {
    let (variable, calls) = total(EG);
    let (constant, same) = total(EG_FIXED_IMAGE);
    assert_eq!(calls, same);
    let percent = 100.0 * (variable as f64 - constant as f64) / constant as f64;
    println!(
        "base in a variable {variable} T-states, base a constant {constant}, {percent:.1} percent over, {calls} calls"
    );
    assert!(variable > constant);
    assert!(percent < 20.0, "{percent}");
}
