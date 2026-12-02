//! What the Hyps view's moves cost on the reference OS at 6 MHz, key entry to the end of the blit, for a one row
//! and a two row goal and for ring's theorem with the most hypotheses. The design's budget is 4.5 ms (27,000
//! T-states) for a move that keeps the first shown hypothesis and 45 ms (270,000) for one that changes it.

use crate::app::*;
use crate::built::shipped_staged;
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::*;
use crate::try_views::{in_hyps, views_built, walked};
use mcui::Key;

const STILL: u32 = 27_000;
const SCROLL: u32 = 270_000;

/// One timed key, named by the key and where it left the first shown hypothesis.
struct Move {
    what: String,
    cost: u32,
    scrolls: bool,
}

/// T-states from the entry of scr_key for `scan` to the shell's arming of the sentinel, which follows the blit's
/// return.
fn timed_to_the_end_of_the_blit(w: &mut Walker, scan: u8, key: Key) -> u32 {
    let (before, blits) = (w.list.shown(), w.list.run.blits());
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap(&mut w.list, scan);
    let arm = w.list.run.shell.app.label("app_arm");
    w.list
        .run
        .run_to_addr("the end of the blit", arm, 20_000_000);
    let end = w.list.run.m().clock();
    assert_eq!(w.list.run.blits(), blits + 1, "one frame was drawn");
    w.list.run.run(300_000);
    end.wrapping_sub(entered.clock)
}

fn press(w: &mut Walker, scan: u8, key: Key, out: &mut Vec<Move>) {
    let top = w.frame()[8];
    let cost = timed_to_the_end_of_the_blit(w, scan, key);
    let scrolls = w.frame()[8] != top;
    out.push(Move {
        what: format!("{key:?} {}", out.len() + 1),
        cost,
        scrolls,
    });
}

/// `page` presses of Down, then of Up, then Right and Left, from the first hypothesis: Down moves inside the
/// page until the last, which scrolls, and Up likewise.
fn walk(w: &mut Walker, page: usize) -> Vec<Move> {
    let mut out = Vec::new();
    for _ in 0..page {
        press(w, DOWN, Key::Down, &mut out);
    }
    for _ in 0..page {
        press(w, UP, Key::Up, &mut out);
    }
    press(w, RIGHT, Key::Right, &mut out);
    press(w, LEFT, Key::Left, &mut out);
    out
}

fn report(name: &str, got: &[Move]) {
    for m in got {
        let budget = if m.scrolls { SCROLL } else { STILL };
        println!(
            "COST {name}: {} {} T-states of {budget}, scrolls {}: {}",
            m.what,
            m.cost,
            m.scrolls,
            if m.cost <= budget { "met" } else { "missed" }
        );
    }
}

fn pinned(name: &str, got: &[Move], pins: &[u32]) {
    assert_eq!(got.len(), pins.len(), "{name}: one pin for each move");
    for (m, &pin) in got.iter().zip(pins) {
        within(&format!("{name}: {}", m.what), m.cost, pin);
    }
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_moves_of_the_hyps_view_cost_what_they_print() {
    let built = views_built();
    let [_, _, many, two] = walked(built);
    let mut all = Vec::new();
    for (case, pins) in [
        (
            many,
            &[
                45_688, 45_086, 45_769, 121_302, 45_132, 45_081, 45_030, 120_709, 117_567, 117_789,
            ][..],
        ),
        (
            two,
            &[
                45_736, 45_766, 182_295, 45_129, 45_078, 182_271, 179_383, 179_351,
            ][..],
        ),
    ] {
        let mut w = in_hyps(built, true, case.n);
        let got = walk(&mut w, case.page());
        let name = format!("{case:?}");
        report(&name, &got);
        all.push((name, got, pins));
    }
    for (name, got, pins) in all {
        pinned(&name, &got, pins);
    }
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_moves_over_ring_theorem_with_most_hypotheses_cost_what_they_print() {
    let built = shipped_staged();
    let lib = lib_of(built);
    let n = (0..lib.len())
        .find(|&n| lib.label(n) == "ovmpodxf")
        .expect("ring has ovmpodxf");
    let mut w = opened_on(built, true, 2, n);
    assert!(w.key(F4, Key::F4));
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    assert!(w.key(F2, Key::F2));
    let rows = usize::from(w.frame()[9]);
    println!(
        "ovmpodxf: {} hypotheses, goal rows {rows}",
        lib.statement(n).hyps.len()
    );
    let got = walk(&mut w, 5 - rows);
    report("ovmpodxf", &got);
    pinned(
        "ovmpodxf",
        &got,
        &[
            44_534, 45_089, 45_772, 235_673, 45_135, 45_084, 45_033, 321_381, 232_761, 318_461,
        ],
    );
}

/// Where the T-states of ovmpodxf's Up that scrolls go: the key and the draw traced by routine, and the blit timed.
#[test]
#[ignore = "probe: needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn probe_where_the_time_of_a_scrolling_move_goes_on_ring() {
    use crate::profile::*;
    use crate::realos::BASE;
    let built = shipped_staged();
    let lib = lib_of(built);
    let n = (0..lib.len())
        .find(|&n| lib.label(n) == "ovmpodxf")
        .expect("ring has ovmpodxf");
    let names = Names::of(built);
    let mut w = opened_on(built, true, 2, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(F2, Key::F2));
    for _ in 0..4 {
        assert!(w.key(DOWN, Key::Down));
    }
    for _ in 0..3 {
        assert!(w.key(UP, Key::Up));
    }
    w.list.run.run(600_000);
    let depth = w.list.run.depth() as u16;
    let frame = w.list.run.shell.app.label("SCR_STACK") + 16 * (depth - 1);
    let app = &mut w.list.run.shell.app;
    let at_rest = app.m.snapshot();
    for (what, code) in [("Down inside the page", 2), ("Up that scrolls", 1)] {
        let key = trace(
            app,
            app.label("try_key_far"),
            In {
                a: code,
                hl: frame,
                ..In::default()
            },
        );
        assert_eq!(key.status, 1, "{what}: the key redraws");
        let keyp = profile(&names, &key);
        let draw = trace(app, app.label("scr_draw"), In::default());
        let drawp = profile(&names, &draw);
        let blit = app.timed(BASE, app.label("far_ui_blit"), In::default());
        println!(
            "PROBE {what}: key {} + draw {} + blit {}",
            keyp.total, drawp.total, blit.tstates
        );
        for (part, p) in [("key", &keyp), ("draw", &drawp)] {
            let mut rows: Vec<_> = p.by_name.iter().collect();
            rows.sort_by_key(|(_, (_, incl, _))| std::cmp::Reverse(*incl));
            for (name, (calls, incl, own)) in rows.into_iter().take(40) {
                println!(
                    "PROBE {what} {part}: {name:28} {calls:4} calls {incl:8} inclusive {own:8} own"
                );
            }
        }
        app.m.restore(&at_rest);
    }
}
