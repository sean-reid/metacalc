//! fm_drop and the width cache through the app's far entries on the stub OS, the library of real
//! proofs: a walk overwrites cached widths, and after fm_drop a load measures them again, so fm lays
//! the statement out as a fresh fm_open on a fresh machine does.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::fixture;
use crate::proof_calls::*;
use crate::pw_rom::{Ring, provable};

/// The assertions loaded, so many that several of them use symbols a walk's tables reach.
const ASSERTIONS: usize = 12;

fn load(app: &mut App, a: usize) {
    let done = far(
        app,
        "far_fm_assertion",
        In {
            hl: a as u16,
            ..In::default()
        },
    );
    assert_eq!(done.status(), 0, "fm_assertion {a}");
}

/// What fm laid the loaded statements out with: the token records (symbol, width, flags) from the
/// start of the store to its end, and the cached width and flag bytes of each symbol they name.
fn laid_out(app: &mut App) -> (Vec<u8>, Vec<(u8, u8, u8)>) {
    let (start, end) = (app.label("FM_TOKENS"), word(app, "fv_tokp"));
    let records = spare_at(app, start, usize::from(end - start));
    assert!(!records.is_empty(), "a statement is loaded");
    let used: std::collections::BTreeSet<u8> = records.chunks(4).map(|r| r[0]).collect();
    let (w, f) = (spare(app, "FM_SYMW", 256), spare(app, "FM_SYMF", 256));
    let syms = used
        .into_iter()
        .map(|s| (s, w[usize::from(s)], f[usize::from(s)]))
        .collect();
    (records, syms)
}

#[test]
fn after_a_walk_overwrites_cached_widths_fm_drop_and_a_load_lay_the_statement_out_as_a_fresh_open_does()
 {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let mut app = App::start(proofs());
    let mut fresh = App::start(proofs());
    let mut overwritten = 0;
    let mut cases = 0;
    for a in 0..ASSERTIONS {
        open(&mut fresh);
        load(&mut fresh, a);
        let want = laid_out(&mut fresh);
        assert!(
            want.1.iter().all(|&(_, _, f)| f & 0x80 != 0),
            "assertion {a}: a fresh load measured every symbol it uses: {want:?}"
        );
        for &n in &ring.theorems {
            open(&mut app);
            load(&mut app, a);
            let before = spare(&mut app, "FM_SYMW", 512);
            let walk = shape(&mut app, tc, n);
            if walk.status() != 0 {
                continue;
            }
            cases += 1;
            let after = spare(&mut app, "FM_SYMW", 512);
            let touched = |s: u8| {
                let s = usize::from(s);
                before[s] != after[s] || before[256 + s] != after[256 + s]
            };
            let hit = want.1.iter().any(|&(s, _, _)| touched(s));
            assert_eq!(find(&mut app).status(), 0, "find");
            assert_eq!(drop_walk(&mut app).status(), 0, "fm_drop");
            let cleared = spare(&mut app, "FM_SYMF", 256);
            assert!(
                cleared.iter().all(|&b| b & 0x80 == 0),
                "fm_drop cleared the flags"
            );
            load(&mut app, a);
            assert_eq!(
                laid_out(&mut app),
                want,
                "assertion {a} after the walk of theorem {n}"
            );
            overwritten += usize::from(hit);
        }
    }
    assert!(cases >= 40, "{cases} walks");
    assert!(
        overwritten >= 1,
        "no walk overwrote the cached bytes of a symbol a load used"
    );
    println!("walks {cases}, of which overwrote a used symbol's cached bytes {overwritten}");
}
