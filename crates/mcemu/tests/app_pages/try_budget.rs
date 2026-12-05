//! The scan's slice looks at TS_BUDGET (32) assertions: a goal whose only hit is the 32nd assertion a slice looks at and one
//! whose only hit is the first of the next slice each list that hit once, the slices begin where the budget says, and the
//! list is the model's, on the first slice's border and on the second's. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::app::*;
use crate::checkrig::WAIT;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_cands::{held_in, model_rows};
use crate::try_interrupt::block;
use crate::try_pending::*;
use crate::try_screen::*;
use mcui::Key;
use std::sync::OnceLock;

/// The fixture's 11 syntax axioms are assertions 0 to 10. Padding rules that fit none of the goals fill up to the hits:
/// `ha` is assertion 31 and `rb` 32, each fitting its own goal alone; `hc` is 63 and `hd` 64. A theorem after them has the
/// hit of its connective only, and the theorems before it do not fit.
fn statements() -> String {
    let mut out = String::new();
    let pads = |out: &mut String, from: usize, to: usize| {
        for i in from..to {
            *out += &format!("pad{i} $a |- -. ph $.\n");
        }
    };
    pads(&mut out, 11, 31);
    out += "ha $a |- ( ch -> ch ) $.\nrb $a |- ( ch <-> ch ) $.\n";
    out += "ga $p |- ( ch -> ch ) $= wch $.\ngb $p |- ( ch <-> ch ) $= wch $.\n";
    pads(&mut out, 35, 63);
    out += "hc $a |- ( ch /\\ ch ) $.\nhd $a |- ( ch \\/ ch ) $.\n";
    out += "gc $p |- ( ch /\\ ch ) $= wch $.\ngd $p |- ( ch \\/ ch ) $= wch $.\n";
    out
}

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-budget", &crate::fixture::custom(&statements())))
}

fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// The goal of `theorem` has the one hit `hit`, assertion `at`, and the slices of its scan begin at `begins` (the block's next
/// and count at the entry of each idle call that runs the scan). The list the app holds is the hit alone, and the model's.
fn the_border(real: bool, theorem: &str, hit: &str, at: usize, begins: &[(u16, u8)]) {
    assert_eq!(number(hit), at, "{hit} is assertion {at}");
    let n = number(theorem);
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    let mut seen = Vec::new();
    for _ in 0..50 {
        w.list.run.run_to("try_idle_far", WAIT);
        let b = block(&mut w);
        if b.done == 1 {
            break;
        }
        seen.push((b.next, b.count));
        w.list.run.m().resume(1);
    }
    assert_eq!(seen, begins, "{theorem}: where each slice begins");
    let (rows, done, mark) = held_in(&mut w, built());
    assert!(done && !mark, "{theorem}: the scan is done, the mark down");
    assert_eq!(rows, vec![(hit.to_string(), 0)], "{theorem}: the hit once");
    assert_eq!(rows, model_rows(&w), "{theorem}: the model's rows");

    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    follow_scan(&mut w.list, "the list fills");
    let (rows, ..) = held_in(&mut w, built());
    assert_eq!(
        rows,
        model_rows(&w),
        "{theorem}: every frame, then the list"
    );
    assert!(w.key(CLEAR, Key::Clear));
}

/// Two hits in one scan: each border has a goal of its own.
fn first_slice(real: bool) {
    the_border(real, "ga", "ha", 31, &[(0, 0), (32, 1)]);
    the_border(real, "gb", "rb", 32, &[(0, 0), (32, 0), (33, 1)]);
}

fn second_slice(real: bool) {
    the_border(real, "gc", "hc", 63, &[(0, 0), (32, 0), (64, 1)]);
    the_border(real, "gd", "hd", 64, &[(0, 0), (32, 0), (64, 0), (65, 1)]);
}

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}

twin!(first_stub, first_real, first_slice);
twin!(second_stub, second_real, second_slice);
