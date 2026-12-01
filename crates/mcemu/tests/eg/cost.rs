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

fn percentile(sorted: &[u32], per_cent: usize) -> u32 {
    sorted[(sorted.len() * per_cent / 100).min(sorted.len() - 1)]
}

/// The median, the 99th percentile and the worst of the costs, with where the worst was.
fn figures(what: &str, costs: &[(u32, String, usize)]) -> (u32, u32, u32) {
    let mut sorted: Vec<u32> = costs.iter().map(|c| c.0).collect();
    sorted.sort_unstable();
    let worst = costs.iter().max_by_key(|c| c.0).unwrap();
    let (median, p99) = (percentile(&sorted, 50), percentile(&sorted, 99));
    println!(
        "{what}: {} calls, median {median}, p99 {p99}, worst {} ({} step {}), T-states",
        costs.len(),
        worst.0,
        worst.1,
        worst.2
    );
    (median, p99, worst.0)
}

/// Costs over every ring theorem on the reference ROM at 6 MHz.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn what_a_step_a_start_and_a_replay_cost_over_ring() {
    let t = crate::library::sweep("ring", WS_ABOVE, 0..usize::MAX, 1, true);
    println!("ring: {} theorems, {} steps measured", t.theorems, t.steps);
    let apply = figures("apply", &t.apply_costs);
    let close = figures("close", &t.close_costs);
    let starts: Vec<_> = t
        .start_costs
        .iter()
        .map(|c| (c.0, c.1.clone(), 0))
        .collect();
    let start = figures("start", &starts);
    let replays = figures("open and replay whole", &t.replay_costs);
    println!("longest call {} T-states", t.longest);
    println!("stack depths over ring: {:?}", t.depths);
    println!(
        "at 6 MHz: apply median {:.1} ms, p99 {:.1} ms, worst {:.1} ms",
        apply.0 as f64 / 6000.0,
        apply.1 as f64 / 6000.0,
        apply.2 as f64 / 6000.0
    );
    println!(
        "at 6 MHz: replay median {:.1} ms, worst {:.1} ms",
        replays.0 as f64 / 6000.0,
        replays.2 as f64 / 6000.0
    );
    let _ = (close, start);
}
