//! The scan's slice has TS_BUDGET (256) units: an entry refused by its bytes or skipped costs 1 and an entry compared 8.
//! The goal of each root has a run of padding rules the goal refuses, a rule that is its only hit and the theorem
//! itself. A hit compared with exactly the budget left, one with 7 left, and the same two borders one slice later each
//! list that hit once, the slices begin where the units say, and the list is the model's. Each body runs on the stub OS
//! and, ignored, on the reference OS.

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

/// The padding in front of each hit: the hit is compared with exactly the budget left, with 7 left, and the same one
/// slice later.
const PADS: [usize; 4] = [
    BUDGET - COMPARE,
    BUDGET - COMPARE + 1,
    2 * BUDGET - COMPARE,
    2 * BUDGET - COMPARE + 1,
];

const BUDGET: usize = 256;
const COMPARE: usize = 8;

/// The roots of the four goals, as a connective with the name of the rules that fit it.
const ROOTS: [(&str, &str); 4] = [("->", "wi"), ("<->", "wb"), ("/\\", "wa"), ("\\/", "wo")];

/// The padding of a goal that has `pads` rules in front of its hit: `( ( ph -> ps ) op ps )` has a first child whose root
/// is not the goal's variable, so the bytes refuse it. The hit is `( ph op ps )`, which is smaller and so comes after
/// the padding in the root's run, and the theorem is `( ch op ch )`.
fn statements() -> String {
    let mut out = String::new();
    for (&(op, name), pads) in ROOTS.iter().zip(PADS) {
        for i in 0..pads {
            out += &format!("p{name}{i} $a |- ( ( ph -> ps ) {op} ps ) $.\n");
        }
        out += &format!("h{name} $a |- ( ph {op} ps ) $.\n");
        out += &format!("g{name} $p |- ( ch {op} ch ) $= wch $.\n");
    }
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

/// Where the slices of a walk of `pads` refused entries, the hit and the theorem begin, by the header's rules: the block's
/// next and count at the entry of each call that runs the scan, a call that finds the hit ending there.
fn begins(pads: usize) -> Vec<(u16, u8)> {
    let mut cost = vec![1; pads];
    cost.extend([COMPARE, 1]);
    let hit = pads;
    let (mut next, mut count, mut out) = (0, 0u8, Vec::new());
    while next < cost.len() {
        out.push((next as u16, count));
        let mut left = BUDGET;
        while next < cost.len() && left >= cost[next] {
            left -= cost[next];
            next += 1;
            if next - 1 == hit {
                count += 1;
                break;
            }
        }
    }
    out
}

/// The goal `g<name>` has the one hit `h<name>` after `pads` refused rules, and the slices of its scan begin where `begins`
/// says. The list the app holds is the hit alone, and the model's.
fn the_border(real: bool, name: &str, pads: usize) {
    let (theorem, hit) = (format!("g{name}"), format!("h{name}"));
    assert_eq!(
        number(&hit),
        number(&format!("p{name}0")) + pads,
        "{pads} rules in front of {hit}"
    );
    let want = begins(pads);
    let n = number(&theorem);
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
    assert_eq!(seen, want, "{theorem}: where each slice begins");
    let (rows, done, mark) = held_in(&mut w, built());
    assert!(done && !mark, "{theorem}: the scan is done, the mark down");
    assert_eq!(rows, vec![(hit.clone(), 0)], "{theorem}: the hit once");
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

/// The hit is the last entry a slice looks at, or the first of the next.
fn first_slice(real: bool) {
    assert_eq!(begins(PADS[0]), [(0, 0), (PADS[0] as u16 + 1, 1)]);
    assert_eq!(
        begins(PADS[1]),
        [(0, 0), (PADS[1] as u16, 0), (PADS[1] as u16 + 1, 1)]
    );
    the_border(real, ROOTS[0].1, PADS[0]);
    the_border(real, ROOTS[1].1, PADS[1]);
}

fn second_slice(real: bool) {
    assert_eq!(
        begins(PADS[2]),
        [(0, 0), (BUDGET as u16, 0), (PADS[2] as u16 + 1, 1)]
    );
    assert_eq!(
        begins(PADS[3]),
        [
            (0, 0),
            (BUDGET as u16, 0),
            (PADS[3] as u16, 0),
            (PADS[3] as u16 + 1, 1)
        ]
    );
    the_border(real, ROOTS[2].1, PADS[2]);
    the_border(real, ROOTS[3].1, PADS[3]);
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
