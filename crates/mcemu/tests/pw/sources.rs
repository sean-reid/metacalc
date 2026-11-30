//! Databases written for the statement pass: goals whose float arguments take syntax steps, and
//! goals whose arguments apply a syntax theorem.

use crate::proofs::{BASE, Num, Save, theorem};

/// The base and four theorems whose goals take syntax steps: the arguments of ax-1 in an order
/// that tells them apart, a saved implication used again in the arguments of two goals, one saved
/// before the first argument of the goal that uses it, a goal whose first essential entry is a
/// saved goal that began before the goal's own floats, and a goal whose one float is built by
/// three steps, so that the stack holds one entry before the float argument is complete.
pub fn syntax_source() -> String {
    let mut src = String::from(BASE);
    src += &theorem(
        "order",
        &[],
        "|- ( q -> ( ( p -> q ) -> q ) )",
        &["wi", "ax-1"],
        &[Num(1), Num(0), Num(1), Num(2), Num(3)],
    );
    src += &theorem(
        "twice",
        &[],
        "|- ( ( p -> q ) -> ( ( p -> q ) -> ( p -> q ) ) )",
        &["wi", "ax-1"],
        &[Num(0), Num(1), Num(2), Save, Num(4), Num(3)],
    );
    src += &theorem(
        "chain",
        &[("e1", "|- ( p -> q )")],
        "|- ( ( p -> q ) -> ( p -> q ) )",
        &["wi", "ax-1", "ax-mp"],
        &[
            Num(0),
            Num(1),
            Num(3),
            Save,
            Num(6),
            Num(6),
            Num(3),
            Num(2),
            Num(6),
            Num(6),
            Num(4),
            Num(5),
        ],
    );
    src += &theorem(
        "late",
        &[("h", "|- p")],
        "|- p",
        &["ax-c"],
        &[
            Num(0),
            Num(0),
            Num(1),
            Save,
            Num(1),
            Num(2),
            Num(0),
            Num(3),
            Num(1),
            Num(2),
            Num(2),
        ],
    );
    src += &theorem(
        "deep",
        &[("h", "|- ( p -> q )")],
        "|- ( ( p -> q ) -> ( p -> q ) )",
        &["wi", "two", "ax-c"],
        &[
            Num(0),
            Num(1),
            Num(3),
            Save,
            Num(6),
            Num(3),
            Num(0),
            Num(1),
            Num(3),
            Num(2),
            Num(2),
            Num(4),
            Save,
            Num(7),
            Num(5),
        ],
    );
    src
}

/// A database with classes and set variables, where `weq` is a theorem that proves the syntax
/// statement `x = y` from `wceq` and `cv`, so the library's syntax table has neither it nor a
/// record of it, and theorems whose float arguments apply it.
pub fn equality_source() -> String {
    let mut src = String::from(
        "$c |- wff class setvar ( ) -> = $.
$v p q x y A B $.
wp $f wff p $.
wq $f wff q $.
vx $f setvar x $.
vy $f setvar y $.
cA $f class A $.
cB $f class B $.
wi $a wff ( p -> q ) $.
cv $a class x $.
wceq $a wff A = B $.
ax-1 $a |- ( p -> ( q -> p ) ) $.
${
  min $e |- p $.
  maj $e |- ( p -> q ) $.
  ax-mp $a |- q $.
$}
",
    );
    src += &theorem(
        "weq",
        &[],
        "wff x = y",
        &["cv", "wceq"],
        &[Num(0), Num(2), Num(1), Num(2), Num(3)],
    );
    src += &theorem(
        "eqs",
        &[],
        "|- ( x = y -> ( x = y -> x = y ) )",
        &["weq", "ax-1"],
        &[Num(0), Num(1), Num(2), Save, Num(4), Num(3)],
    );
    src += &theorem(
        "eqo",
        &[],
        "|- ( x = y -> ( y = x -> x = y ) )",
        &["weq", "ax-1"],
        &[Num(0), Num(1), Num(2), Num(1), Num(0), Num(2), Num(3)],
    );
    src += &theorem(
        "eqm",
        &[("h", "|- x = y")],
        "|- ( y = x -> x = y )",
        &["weq", "ax-1", "ax-mp", "wi"],
        &[
            Num(0),
            Num(1),
            Num(3),
            Save,
            Num(1),
            Num(0),
            Num(3),
            Save,
            Num(7),
            Num(6),
            Num(2),
            Num(7),
            Num(8),
            Num(4),
            Num(5),
        ],
    );
    src += &theorem(
        "eqw",
        &[],
        "|- ( ( x = y -> y = x ) -> ( x = y -> ( x = y -> y = x ) ) )",
        &["wi", "weq", "ax-1"],
        &[
            Num(0),
            Num(1),
            Num(3),
            Num(1),
            Num(0),
            Num(3),
            Num(2),
            Num(0),
            Num(1),
            Num(3),
            Num(4),
        ],
    );
    src
}
