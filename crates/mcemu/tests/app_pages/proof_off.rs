//! The calls of an open that keep interrupts off for their whole length, on the reference OS at 6 MHz, ignored in
//! the default run: a cold fm_open and the dearest fm_nodes on ring, and a pw_find at a node of 31 subgoals. The
//! figures are printed and pinned; screen_proof.inc's header gives them.

use crate::app::*;
use crate::list_real::RING;
use crate::list_rig::Lister;
use crate::proof_calls::*;
use crate::proof_view::Env;
use crate::pw_rom::{BLOCK_AT, FIND_BLOCK, near, provable};

const COLD_OPEN: u32 = 487_587;
const NODES_DEAREST: u32 = 536_925;
/// The theorem and goal whose view has the most tokens of ring (proof_pins.rs).
const WIDEST: (&str, usize) = ("isrng", 48);
const FIND_FAN: u32 = 20_125;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn a_cold_fm_open_and_the_dearest_fm_nodes_cost_this_much_on_the_reference_os() {
    let mut list = Lister::on_rom(RING);
    let bytes = list.built.library.clone().unwrap();
    let env = Env::new(&bytes);
    let library = mcpack::library::decode(&bytes).unwrap();
    let mut walkable: Vec<usize> = env
        .ring
        .theorems
        .iter()
        .copied()
        .filter(|&n| env.lib.goals(n).is_ok())
        .collect();
    walkable.sort_by_key(|&n| (library.assertions[n].conclusion.len(), n));
    let largest = *walkable.last().unwrap();
    let app = &mut list.run.shell.app;
    let cold = far(app, "far_fm_open", In::default());
    assert_eq!(cold.status(), 0);
    assert!(is(app, "kv_ready", "FM_OWNED"));
    let isrng = env.ring.labels.iter().position(|l| l == WIDEST.0).unwrap();
    let mut worst = (0, String::new());
    for (n, g) in [(largest, None), (isrng, Some(WIDEST.1))] {
        assert_eq!(shape(app, env.tc, n).status(), 0);
        let table = Table::read(app);
        assert_eq!(find(app).status(), 0);
        assert_eq!(drop_walk(app).status(), 0);
        let built = goal(app, g.unwrap_or(table.root()), 0);
        assert_eq!(built.status(), 0);
        assert_eq!(put(app, &built).status(), 0);
        assert_eq!(select(app, 0xFF).status(), 0);
        let done = nodes(app);
        assert_eq!(done.status(), 0);
        println!(
            "{}: fm_nodes of the goal {g:?}: {} T-states",
            env.ring.labels[n], done.tstates
        );
        if done.tstates > worst.0 {
            worst = (done.tstates, env.ring.labels[n].clone());
        }
        open(app);
    }
    println!(
        "cold fm_open {}, dearest fm_nodes {} ({})",
        cold.tstates, worst.0, worst.1
    );
    near("a cold fm_open", cold.tstates, COLD_OPEN);
    near("the dearest fm_nodes", worst.0, NODES_DEAREST);
}

#[test]
#[ignore = "needs the reference ROM image: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn a_find_at_a_node_of_31_subgoals_costs_this_much_on_the_reference_os() {
    let (built, n) = crate::proof_refusals::fan31();
    let bytes = built.library.clone().unwrap();
    let tc = provable(&bytes);
    let mut list = Lister::on_rom_of(built, 0);
    let app = &mut list.run.shell.app;
    open(app);
    assert_eq!(shape(app, tc, n).status(), 0);
    let done = find(app);
    assert_eq!(done.status(), 0);
    let block = app.peek(BLOCK_AT, FIND_BLOCK);
    assert_eq!(block[11], 31, "the root has 31 subgoals");
    println!("pw_find at a node of 31 subgoals: {}", done.tstates);
    near("pw_find at a node of 31 subgoals", done.tstates, FIND_FAN);
}
