//! One proof screen opened from a theorem, the frames of Why and of the settled view against the model.

use crate::list_rig::proofs_three;
use crate::proof_rig::*;
use crate::pw_rom::Ring;
use crate::theorem_rig::lib_of;

#[test]
fn why_opens_the_proof_of_a_theorem_and_the_view_is_the_models() {
    let built = proofs_three();
    let bytes = built.library.clone().unwrap();
    let ring = Ring::of(&bytes);
    let lib = lib_of(built);
    let n = *ring
        .theorems
        .iter()
        .find(|&&n| lib.goals(n).is_ok())
        .expect("a theorem the model shows");
    let mut p = Prover::at(built, n);
    p.same_position("opened");
    assert_eq!(p.frames, 2, "Why's frame and the settled one");
}
