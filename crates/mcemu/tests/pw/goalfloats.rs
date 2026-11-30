//! A float of the theorem that follows an essential hypothesis in its record, used as an argument
//! of a goal built by replacement: the walk over the record skips the hypothesis before it.

use crate::goal::*;
use crate::proofs::*;
use mcpack::library::{Hypothesis, decode};

/// The theorem `after` has the hypotheses p, rh, z in that order. Its goal ax-1 over p and z is
/// the first of the two hypotheses of ax-c.
fn after_source() -> String {
    let mut src = String::from(BASE);
    src += "$v z $.\n";
    src += "${\n  rh $e |- p $.\n  wz $f wff z $.\n";
    src += &format!(
        "  after $p |- ( p -> ( z -> p ) ) $= ( wi ax-1 ax-c ) {} $.\n$}}\n",
        letters(&[
            Num(0),
            Num(2),
            Num(0),
            Num(3),
            Num(3),
            Num(0),
            Num(2),
            Num(4),
            Save,
            Num(6),
            Num(5),
        ])
    );
    src
}

#[test]
fn a_float_after_an_essential_hypothesis_is_an_argument_as_the_host_builds_it() {
    let bytes = packed(&after_source());
    let library = decode(&bytes).unwrap();
    let a = library
        .assertions
        .iter()
        .find(|a| a.label == "after")
        .unwrap();
    assert!(
        matches!(
            a.hypotheses.as_slice(),
            [
                Hypothesis::Float { .. },
                Hypothesis::Essential(_),
                Hypothesis::Float { .. }
            ]
        ),
        "the record's order: {:?}",
        a.hypotheses
    );
    let got = sweep(&bytes, 1);
    println!("{got:?}");
    assert_eq!(got.replaced, 1, "the goal that applies ax-1");
}
