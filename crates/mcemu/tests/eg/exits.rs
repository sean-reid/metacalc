use crate::mirror::Mirror;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::oracle::drive;
use mcedit::{Act, Catalog};
use mcpack::mm::Grammar;

/// The interrupt state and the ports at every exit of every step of the fixture proofs, with
/// interrupts on and off.
#[test]
fn every_exit_keeps_the_ports_and_the_interrupt_state() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let mut calls = 0;
    for ei in [false, true] {
        for label in ["a1i", "t1"] {
            let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
            let mut eg = Eg::new(&library, WS_ABOVE);
            eg.rig.ei = ei;
            eg.rig.m.out_port(0x20, u8::from(ei));
            let nop_regs = eg.regs(0, 0);
            let nop = eg.call("CALL_NOP", nop_regs);
            let regs = eg.regs(0, mirror.number(label) as u16);
            let out = eg.call("EG_START", regs);
            assert_eq!(out.status(), OK);
            assert_eq!(
                (out.iff, out.port5, out.port7),
                (nop.iff, nop.port5, nop.port7)
            );
            assert_eq!(out.iff, u8::from(ei), "interrupts as the caller had them");
            for logged in driven.trial.log() {
                let (entry, hl) = match logged.step.act {
                    Act::Apply(a) => ("EG_APPLY", mirror.number(&db.stmt(a).label) as u16),
                    Act::Close(h) => {
                        let hyps = driven.trial.session().hypotheses();
                        (
                            "EG_CLOSE",
                            hyps.iter().position(|&(s, _)| s == h).unwrap() as u16,
                        )
                    }
                };
                let regs = eg.regs(logged.step.goal as u8, hl);
                let out = eg.call(entry, regs);
                assert_eq!(out.status(), OK);
                assert_eq!(
                    (out.iff, out.port5, out.port7),
                    (nop.iff, nop.port5, nop.port7)
                );
                calls += 1;
                for entry in ["EG_UNBOUND", "EG_HYP"] {
                    let regs = eg.regs(0, 0x5A5A);
                    let out = eg.call(entry, regs);
                    assert_eq!(out.status(), OK);
                    assert_eq!(
                        (out.iff, out.port5, out.port7),
                        (nop.iff, nop.port5, nop.port7),
                        "{entry}"
                    );
                    calls += 1;
                }
            }
        }
    }
    assert!(calls >= 36);
}
