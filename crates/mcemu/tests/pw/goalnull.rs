//! A syntax axiom whose expression is its typecode alone, used as the argument of a float: its
//! entry has no token after the typecode, and the build must copy none for it.

use crate::goal::*;
use crate::proofs::*;
use crate::rig::BLOCK;
use mcpack::library::decode;

/// wz takes no hypothesis and holds only the typecode wff. The theorem's proof applies ax-1 with p
/// as wz, as the first hypothesis of ax-mp.
pub fn null_source() -> String {
    let mut src = String::from(BASE);
    src += "wz $a wff $.\n";
    src += &theorem(
        "tn",
        &[("h", "|- ( ( -> ( q -> ) ) -> q )")],
        "|- q",
        &["wz", "wi", "ax-1", "ax-mp"],
        &[
            Num(2),
            Num(0),
            Num(2),
            Num(3),
            Num(3),
            Num(0),
            Num(2),
            Num(0),
            Num(4),
            Num(1),
            Num(5),
        ],
    );
    src
}

/// The same with an axiom whose statement parses only if wz stands for the empty first operand of
/// wi.
fn used_source() -> String {
    format!("{}az $a |- ( -> q ) $.\n", null_source())
}

#[test]
fn an_argument_entry_with_no_token_after_its_typecode_cannot_reach_the_build() {
    let src = null_source();
    let bytes = packed(&src);
    let library = decode(&bytes).unwrap();
    let sections = library.sections.as_ref().expect("a library with sections");
    assert!(
        sections.trees.is_none(),
        "no tree is stored when no statement parses"
    );
    let n = number_of(&bytes, "tn");
    let mut rig = walked(&bytes, usize::from(n));
    rig.poke(BLOCK, &[0xE7; 255]);
    let status = rig.call(GOAL, goal_regs(0, 0)).status();
    assert_eq!(
        status, NO_TREE,
        "the build refuses before it copies an argument"
    );
    let used = packed(&used_source());
    let sections = decode(&used).unwrap().sections.expect("sections");
    assert!(
        sections.trees.is_none(),
        "a statement that parses only through wz gets no grammar either"
    );
}
