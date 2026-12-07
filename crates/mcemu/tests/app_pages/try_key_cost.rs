//! What the dispatch of screen_try_key.inc costs a key of the Candidates and Hyps views on the reference OS: the T-states from the
//! first instruction of tyk_live to the first instruction of the routine the key reaches, less the interrupt handlers and the
//! acceptance of each. The emulator charges one T-state more than the Z80 table for every instruction fetched from flash, so an
//! instruction costs its Z80 figure and one more for each opcode byte it fetches, prefixes included, and one more for each byte it
//! writes to the stack or the frame: `cp n` 8, `jr` not taken 8 and taken 13, `jp` 11, `ld a, b` 5, `bit 1, b` 10, `ld b, (ix + d)`
//! 21, `ld (ix + d), a` 22, `push bc` 14, `call` 20. Each figure
//! is the sum over the listing's path, asserted exactly against the head and, in the table, against main (28721098) as measured on
//! a build of that commit.

use crate::app::TRY_PAGE;
use crate::handled::{ACCEPTANCE, Handled, run_counting_page};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::*;
use crate::try_views::{in_hyps, views_built, walked};
use mcui::Key;

/// One key: the routine it reaches in the Candidates view and in the Hyps view, and the figures (main's, the head's) of each.
struct Path {
    key: Key,
    scan: u8,
    cands: (&'static str, u32, u32),
    hyps: (&'static str, u32, u32),
}

const fn path(
    key: Key,
    scan: u8,
    cands: (&'static str, u32, u32),
    hyps: (&'static str, u32, u32),
) -> Path {
    Path {
        key,
        scan,
        cands,
        hyps,
    }
}

/// Main's and the head's cost from tyk_live, the prologue included. An arrow ends at ts_find, the first call it makes; Use and Aply
/// at their first instruction; CLEAR and F2 where their view routines join.
const PATHS: [Path; 7] = [
    path(Key::Up, UP, ("ts_find", 245, 138), ("ts_find", 240, 149)),
    path(
        Key::Enter,
        ENTER,
        ("tyk_aply", 212, 121),
        ("tyk_use", 201, 110),
    ),
    path(Key::F1, F1, ("tyk_aply", 196, 153), ("tyk_use", 185, 142)),
    path(
        Key::Clear,
        CLEAR,
        ("tyk_close", 104, 128),
        ("tyk_set", 104, 150),
    ),
    path(Key::F4, F4, ("tyk_undo", 111, 135), ("tyk_undo", 111, 135)),
    path(Key::F2, F2, ("tyk_set", 187, 213), ("tyk_set", 187, 213)),
    path(Key::F5, F5, ("tyk_tree", 97, 170), ("tyk_tree", 97, 170)),
];

/// F3 has no label: it passes every compare of the dispatch, the F5 compare as its last, and reaches tyk_stay at the figure
/// of F5's path, whose compare is `jp` taken against `jp` not taken, 11 each.
const F3_STAY: u32 = 170;

fn measured(hyps: bool, scan: u8, to: &str) -> u32 {
    let built = views_built();
    let case = walked(built)[2];
    let mut w = if hyps {
        in_hyps(built, true, case.n)
    } else {
        let mut w = opened(built, true, case.n);
        assert!(w.key(F4, Key::F4));
        w
    };
    crate::try_pending::follow_scan(&mut w.list, "before the key");
    crate::tree_rig::pause(&mut w);
    let entered = tap_counting(&mut w.list, scan);
    let (live, to) = {
        let app = &w.list.run.shell.app;
        (app.label("tyk_live"), app.label(to))
    };
    let mut handled: Handled = entered.handled;
    let m = w.list.run.m();
    assert!(
        run_counting_page(m, TRY_PAGE, live, 2_000_000, &mut handled),
        "tyk_live was reached"
    );
    let (start, taken, took) = (m.clock(), handled.taken, handled.tstates);
    assert!(
        run_counting_page(m, TRY_PAGE, to, 2_000_000, &mut handled),
        "the key's routine was reached"
    );
    let end = m.clock();
    end.wrapping_sub(start) - (handled.tstates - took) - ACCEPTANCE * (handled.taken - taken)
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_dispatch_of_each_key_costs_what_the_listing_counts() {
    let mut wrong = Vec::new();
    for hyps in [false, true] {
        for p in &PATHS {
            let (to, main, head) = if hyps { p.hyps } else { p.cands };
            let got = measured(hyps, p.scan, to);
            let view = if hyps { "Hyps" } else { "Candidates" };
            println!(
                "{view}: {:?} to {to}: {got} T-states, head {head}, main {main}, {:+} against main",
                p.key,
                i64::from(got) - i64::from(main)
            );
            if got != head {
                wrong.push(format!(
                    "{view}: {:?} to {to}: {got}, listing {head}",
                    p.key
                ));
            }
        }
    }
    for hyps in [false, true] {
        let got = measured(hyps, F3, "tyk_stay");
        let view = if hyps { "Hyps" } else { "Candidates" };
        println!("{view}: F3 to tyk_stay: {got} T-states, head {F3_STAY}");
        if got != F3_STAY {
            wrong.push(format!("{view}: F3 to tyk_stay: {got}, listing {F3_STAY}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
