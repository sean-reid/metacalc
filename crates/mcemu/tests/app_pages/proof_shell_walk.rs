//! The proof screen of prop through the real shell on the reference OS, every frame through the rig's checks a to e:
//! Why, ENTER into every node, a move to every subgoal, LEFT back, CLEAR, theorem after theorem for as many theorems
//! as THEOREMS says. Ignored: it takes about twenty minutes.

use crate::frame_counts::{mask_counts_of, reset_mask_counts};
use crate::list_real::PROP;
use crate::list_rig::Lister;
use crate::proof_rig::*;
use crate::proof_walk::{Counts, visit};
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::{Walker, lib_of};
use mcui::Key;
use std::collections::BTreeMap;
use std::time::Instant;

/// How many of prop's theorems the walk takes, in library order, when MC_WALK_SECONDS is not set.
const THEOREMS: usize = 0;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn every_key_at_every_node_of_prop_through_the_shell_on_the_reference_os_draws_the_models_frame() {
    reset_mask_counts();
    let built = crate::app::shipped_staged();
    let bytes = built.library.clone().unwrap();
    let lib = lib_of(built);
    let ring = Ring::of(&bytes);
    let theorems: Vec<usize> = ring
        .theorems
        .iter()
        .copied()
        .filter(|&n| lib.goals(n).is_ok())
        .collect();
    let seconds: Option<u64> = std::env::var("MC_WALK_SECONDS")
        .ok()
        .map(|s| s.parse().unwrap());
    let mut list = Lister::on_rom(PROP);
    list.open_on_rom();
    let mut w = Walker::new(list, PROP, built);
    w.gap = 600_000;
    w.mirrored = false;
    let mut p = Prover {
        w,
        frames: 0,
        cases: BTreeMap::new(),
        masks: BTreeMap::new(),
        quiet_starts: 0,
        slow_frames: 0,
        busy_frames: 0,
    };
    p.gate_loud();
    let (mut c, start) = (Counts::default(), Instant::now());
    for &n in &theorems {
        match seconds {
            Some(s) if start.elapsed().as_secs() >= s => break,
            None if c.theorems == THEOREMS => break,
            _ => {}
        }
        p.w.goto(n);
        p.w.open();
        p.why();
        p.settle();
        p.same_position("opened");
        visit(&mut p, &mut c, 0);
        p.press(CLEAR, Key::Clear);
        p.press(CLEAR, Key::Clear);
        c.theorems += 1;
        println!(
            "theorem {n} {}: {c:?}, {} frames, {} pending, {} busy, {:?}s",
            ring.labels[n],
            p.frames,
            p.slow_frames,
            p.busy_frames,
            start.elapsed().as_secs()
        );
    }
    let masks = mask_counts_of(KIND_PROOF);
    println!(
        "WALK theorems {} nodes {} opens {} frames {} pending {} busy {} quiet starts {}",
        c.theorems, c.nodes, c.opens, p.frames, p.slow_frames, p.busy_frames, p.quiet_starts
    );
    println!("WALK counts {c:?}");
    println!("WALK frames of the walk by mask: {masks:?}");
    assert!(
        c.theorems > 0 && c.nodes > c.theorems,
        "the walk went below the roots"
    );
}
