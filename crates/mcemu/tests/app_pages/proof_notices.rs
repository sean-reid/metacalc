//! A refusal after Why: the proof screen replaces itself with the notice, the model's text and frame, and
//! the stack keeps its depth.

use crate::list_rig::proofs_three;
use crate::proof_rig::*;
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::lib_of;

#[test]
fn why_on_an_axiom_is_the_notice_an_axiom_has_no_proof() {
    let built = proofs_three();
    let bytes = built.library.clone().unwrap();
    let ring = Ring::of(&bytes);
    let lib = lib_of(built);
    let axioms: Vec<usize> = (0..ring.labels.len())
        .filter(|n| format!("{:?}", lib.goals(*n).err()).contains("an axiom has no proof"))
        .collect();
    assert!(
        !axioms.is_empty(),
        "the fixture has an axiom the model refuses"
    );
    let mut p = Prover::theorem(built, axioms[0]);
    p.why();
    let depth = p.w.list.run.depth();
    assert!(p.settle(), "the notice is drawn");
    assert_eq!(p.w.list.run.top_kind(), KIND_NOTICE);
    assert_eq!(
        p.w.list.run.depth(),
        depth,
        "the notice replaces the proof screen"
    );
    let frame = p.w.list.run.frames().last().unwrap().clone();
    assert_eq!(frame[..3], [KIND_NOTICE, 5, 0], "the axiom notice");
    p.press(CLEAR, mcui::Key::Clear);
    assert_eq!(
        p.w.list.run.top_kind(),
        crate::theorem_rig::KIND_THEOREM,
        "CLEAR goes back to the theorem"
    );
}
