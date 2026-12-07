//! The Z80 kernel and the model on the edges of the format's counts: a variable that fills the
//! stack's symbol limit, a substitution that is empty, 255 hypotheses and the largest step
//! number a proof can carry. Each expected status is written here from the format's rules.

use crate::layouts::step;
use crate::support::*;
use mcpack::library::{KernelError, Limits};
use mcpack::mm::Verifier;

/// `copies` copies of an axiom's statement of `size` symbols pushed by a proof that then applies
/// `vdrop` to the last three, with x taking the statement's value, and drops the rest in pairs: the
/// stack's peak is `copies` entries and the scratch copy `vdrop`'s substitution builds from x.
fn variable_src(size: usize, copies: usize) -> String {
    let body = "T ".repeat(size - 1);
    format!(
        "$c T wff $.\n$v x $.\nwx $f wff x $.\n\
         ${{ d.1 $e wff x $. d.2 $e wff x $. vdrop $a wff x $. $}}\n\
         ${{ e.1 $e wff {body}$. e.2 $e wff {body}$. drop $a wff {body}$. $}}\n\
         n0 $a wff {body}$.\nbig $p wff {body}$= {}vdrop{} $.\n",
        "n0 ".repeat(copies),
        " drop".repeat(copies - 3),
    )
}

/// The most symbols the reference verifier holds at once while checking `big` of `src`.
fn peak(src: &str) -> usize {
    let db = parse(src);
    let mut reference = Verifier::new(&db);
    reference
        .verify(db.find("big").unwrap())
        .expect("the proof is valid");
    reference.usage().stack_syms
}

fn limited(stack_syms: usize) -> Limits {
    Limits {
        stack_syms,
        ..ASKED_UNBOUNDED
    }
}

#[test]
fn a_variable_that_fills_the_symbol_limit_is_accepted_and_one_symbol_more_is_refused() {
    let size = 96;
    let fit = label("CAP_STACK_SYMS") as usize / size - 1;
    for (layout, image) in LAYOUTS {
        for (copies, expected) in [(fit, Ok(())), (fit + 1, Err(KernelError::OutOfMemory))] {
            let src = variable_src(size, copies);
            let want = peak(&src);
            let db = parse(&src);
            let bytes = pack_all(&db);
            let id = number(&db, "big");
            let what = format!("{layout}, {copies} copies, a variable's scratch");
            agree_in(image, &bytes, id, ASKED_UNBOUNDED, expected, &what);
            let fits = |limit: usize| {
                if want <= limit {
                    Ok(())
                } else {
                    Err(KernelError::OutOfMemory)
                }
            };
            let in_buffer = want <= label("CAP_STACK_SYMS") as usize;
            for limit in [want, want - 1].into_iter().filter(|_| in_buffer) {
                let what = format!("{what}, limit {limit}");
                agree_in(image, &bytes, id, limited(limit), fits(limit), &what);
            }
        }
    }
}

const EMPTY: &str = "
$c wff |- R E $.
$v x y z $.
vx $f wff x $.
vy $f wff y $.
vz $f wff z $.
nil $a wff $.
one $a wff E $.
${ $d x y $. ax $a |- R x y $. $}
";

#[test]
fn a_distinct_pair_with_an_empty_substitution_for_one_side_is_accepted() {
    for (what, proof, conclusion) in [
        ("x empty, y a constant", "nil one ax", "|- R E"),
        ("x a constant, y empty", "one nil ax", "|- R E"),
        ("both empty", "nil nil ax", "|- R"),
        ("x empty, y a variable", "nil vz ax", "|- R z"),
        ("x a variable, y empty", "vz nil ax", "|- R z"),
    ] {
        let src = format!("{EMPTY} t $p {conclusion} $= {proof} $.\n");
        let db = parse(&src);
        agree(&pack_all(&db), number(&db, "t"), Ok(()), what);
    }
}

#[test]
fn a_distinct_pair_whose_two_sides_share_a_variable_is_refused_beside_the_empty_cases() {
    let src = format!("{EMPTY} t $p |- R z $= vz vz ax $.\n");
    let db = parse(&src);
    agree(
        &pack_all(&db),
        number(&db, "t"),
        Err(KernelError::DisjointViolation),
        "x and y both z",
    );
}

/// A theorem with 255 hypotheses, which is the most the record's count byte holds, whose proof
/// names the last of them, and another that names an axiom, whose number 255 is the first wide
/// step.
const HYPS_255: &str = "$c T wff $.\n\
    n0 $a wff T $.\n";

fn hyps_255_src() -> String {
    let mut src = String::from(HYPS_255);
    src += "${ ";
    for i in 1..=255 {
        src += &format!("q.{i} $e wff T $. ");
    }
    src += "last $p wff T $= q.255 $.\nwide $p wff T $= n0 $. $}\n";
    src
}

#[test]
fn a_theorem_with_255_hypotheses_is_accepted_whether_its_proof_names_a_hypothesis_or_a_reference() {
    let db = parse(&hyps_255_src());
    assert_eq!(db.stmt(db.find("last").unwrap()).frame.hyps.len(), 255);
    let bytes = pack_all(&db);
    for name in ["last", "wide"] {
        agree(&bytes, number(&db, name), Ok(()), name);
    }
}

const WIDE_HYPS: usize = 255;
const WIDE_SAVES: usize = 512;

/// A theorem with 255 hypotheses and 512 saved steps whose references bring its step numbers to
/// `numbers`, the last being a saved step that the proof names where it needs an entry. An axiom
/// of 255 hypotheses joins each 255 entries into one.
fn largest_wide_src(numbers: usize) -> String {
    let labels = numbers - WIDE_HYPS - WIDE_SAVES;
    let axioms = labels - 1;
    let mut src = String::from("$c T wff $.\n${ ");
    for i in 1..=255 {
        src += &format!("j.{i} $e wff T $. ");
    }
    src += "jn $a wff T $. $}\n";
    for i in 1..=axioms {
        src += &format!("n{i} $a wff T $.\n");
    }
    src += "${ ";
    for i in 1..=WIDE_HYPS {
        src += &format!("q.{i} $e wff T $. ");
    }
    let list: Vec<String> = (1..=axioms).map(|i| format!("n{i}")).collect();
    let jn = WIDE_HYPS + 1;
    let last_saved = WIDE_HYPS + labels + WIDE_SAVES;
    let (mut proof, mut next, mut saved) = (String::new(), 1, 0);
    let groups = 1 + (axioms - 255).div_ceil(254);
    for group in 0..groups {
        for _ in 0..if group == 0 { 255 } else { 254 } {
            if next <= axioms {
                proof += &step(WIDE_HYPS + 1 + next);
                if saved < WIDE_SAVES {
                    proof += "Z";
                    saved += 1;
                }
                next += 1;
            } else if saved < WIDE_SAVES {
                proof += &step(WIDE_HYPS + labels + 1);
                proof += "Z";
                saved += 1;
            } else {
                proof += &step(last_saved);
            }
        }
        proof += &step(jn);
    }
    src += &format!("big $p wff T $= ( jn {} ) {proof} $. $}}\n", list.join(" "));
    src
}

/// The most step numbers a proof can carry: 0 to F0h + 0EFFh, whose last two bytes are FEh FFh.
const MOST_NUMBERS: usize = 4080;
/// The most numbers a proof can have inside the kernel's work limit: its 255 hypotheses, 511
/// references, the most whose pairwise check is charged in one go, and 512 saved steps.
const REACHABLE_NUMBERS: usize = WIDE_HYPS + 511 + WIDE_SAVES;

#[test]
fn the_largest_wide_step_number_a_proof_within_the_work_limit_can_carry_is_accepted() {
    let db = parse(&largest_wide_src(REACHABLE_NUMBERS));
    let bytes = pack_all(&db);
    let last = REACHABLE_NUMBERS - 1 - 0xF0;
    let wide = [0xF0 + (last >> 8) as u8, last as u8];
    assert!(
        bytes.windows(2).any(|w| w == wide),
        "the proof holds {wide:02X?}"
    );
    agree(
        &bytes,
        number(&db, "big"),
        Ok(()),
        "the last of 1278 numbers",
    );
}

/// The 3313 references that reach number 4079 cost more than the work limit in the check that no
/// two are equal (3313 * 3312 / 2 comparisons against 225,000 units), so no proof the kernel
/// accepts carries FEh FFh; both sides refuse the record by the limit, whatever its proof says.
#[test]
fn a_proof_that_reaches_the_last_step_number_is_refused_by_the_work_limit() {
    let db = parse(&largest_wide_src(MOST_NUMBERS));
    let bytes = pack_all(&db);
    assert!(bytes.windows(2).any(|w| w == [0xFE, 0xFF]));
    agree(
        &bytes,
        number(&db, "big"),
        Err(KernelError::WorkLimit),
        "number 4079",
    );
}
