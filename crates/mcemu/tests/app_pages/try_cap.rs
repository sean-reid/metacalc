//! The candidate list's cap of 200 rows (CB_MAX), through the shell: a goal with 199 candidates lists 199, one with 200 lists
//! 200, and one with 201 lists the first 200. Every frame of the scan is the host model's, the list the app holds is the
//! model's rows with the scan done and the mark down, and the last row is reached by the cursor and applied. Each body runs
//! on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_aply::{aply, listed};
use crate::try_cands::{held_in, model_rows};
use crate::try_pending::*;
use crate::try_screen::*;
use mcui::Key;
use std::sync::OnceLock;

/// Rules `r001` to `r201` whose conclusion is a variable fit every goal. The theorem after the 199th has 199 candidates, the
/// one after the 200th has 200 and the one after the 201st has 201: each has a conclusion the earlier theorems do not fit.
fn statements() -> String {
    let mut out = String::new();
    for i in 1..=201 {
        out += &format!("r{i:03} $a |- ps $.\n");
        match i {
            199 => out += "c199 $p |- ( ch -> ch ) $= wch $.\n",
            200 => out += "c200 $p |- ( ch <-> ch ) $= wch $.\n",
            201 => out += "c201 $p |- ( ch /\\ ch ) $= wch $.\n",
            _ => {}
        }
    }
    out
}

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-cap", &crate::fixture::custom(&statements())))
}

fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// The goal of `theorem` with `candidates` candidates, of which `shown` are listed, the last being `last`.
fn the_cap(real: bool, theorem: &str, candidates: usize, shown: usize, last: &str) {
    let n = number(theorem);
    assert_eq!(
        number(&format!("r{candidates:03}")) + 1,
        n,
        "{theorem} comes right after its {candidates}th rule"
    );
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    let frames = follow_scan(&mut w.list, "the list fills");
    assert!(frames.len() > 1, "the list fills over several frames");
    let (rows, done, mark) = held_in(&mut w, built());
    assert!(done && !mark, "{theorem}: the scan is done, the mark down");
    assert_eq!(rows.len(), shown, "{theorem}: the rows in the block");
    assert_eq!(
        rows,
        model_rows(&w),
        "{theorem}: the block's list is the model's"
    );
    let labels = listed(&w);
    assert_eq!(labels.len(), shown, "{theorem}: the rows the model lists");
    assert_eq!(
        labels.last().map(String::as_str),
        Some(last),
        "{theorem}: the last row"
    );
    assert_eq!(
        labels.iter().any(|l| l == &format!("r{:03}", candidates)),
        candidates <= 200,
        "{theorem}: the {candidates}th rule is listed only under the cap"
    );
    aply(&mut w, n, last);
    assert!(w.key(CLEAR, Key::Clear));
}

fn at_199(real: bool) {
    the_cap(real, "c199", 199, 199, "r199");
}

fn at_200(real: bool) {
    the_cap(real, "c200", 200, 200, "r200");
}

fn at_201(real: bool) {
    the_cap(real, "c201", 201, 200, "r200");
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

twin!(c199_stub, c199_real, at_199);
twin!(c200_stub, c200_real, at_200);
twin!(c201_stub, c201_real, at_201);
