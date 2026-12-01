//! The proof screen of prop through the real shell on the reference OS, every frame through the rig's checks a to e:
//! Why, ENTER into every node, a move to every subgoal, LEFT back, CLEAR, theorem after theorem for every theorem of prop the
//! model shows. Ignored: it takes about two minutes, boxed at MC_WALK_SECONDS (1,200).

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
        .filter(|&n| n < built.stages[PROP].end && lib.goals(n).is_ok())
        .collect();
    let seconds: u64 = std::env::var("MC_WALK_SECONDS").map_or(1200, |s| s.parse().unwrap());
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
        mark_title: Vec::new(),
        loud: false,
    };
    p.gate_loud();
    let (mut c, start) = (Counts::default(), Instant::now());
    for &n in &theorems {
        if start.elapsed().as_secs() >= seconds {
            break;
        }
        p.w.goto(n);
        p.w.open();
        p.why();
        p.settle();
        p.same_position("opened");
        visit(&mut p, &mut c, 0);
        p.press(CLEAR, Key::Clear);
        p.press(CLEAR, Key::Clear);
        p.w.hold_preview();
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
    assert_eq!(c.theorems, theorems.len(), "the walk took every theorem");
    assert_eq!(
        c,
        Counts {
            theorems: 756,
            nodes: 2785,
            opens: 4058,
            ups: 4107,
            downs: 4814,
            enters: 2029,
            stays: 4297,
            lefts: 2029,
            folds: 5570,
            thms: 0
        },
        "what the walk visited"
    );
    assert_eq!(
        (p.frames, p.slow_frames, p.busy_frames, p.quiet_starts),
        (16796, 669, 124, 4058),
        "frames, pending frames, busy frames, quiet starts"
    );
    assert_eq!(
        masks.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(),
        [
            (0x00, 756),
            (0x01, 124),
            (0x0A, 2030),
            (0x12, 596),
            (0x18, 479),
            (0x22, 18),
            (0x30, 182),
            (0x60, 43),
            (0x7E, 3),
            (0xFF, 11053)
        ],
        "frames of the walk by mask"
    );
}
