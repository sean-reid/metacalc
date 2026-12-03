//! What the Hyps view's moves cost on the reference OS at 6 MHz, key entry to the end of the blit, for a one row
//! and a two row goal and for ring's theorem with the most hypotheses. The design's budget is 4.5 ms (27,000
//! T-states) for a move that keeps the first shown hypothesis and 45 ms (270,000) for one that changes it, the
//! whole window counted, interrupt handlers included. The pins are the cost less the handlers' time.

use crate::app::*;
use crate::built::shipped_staged;
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::*;
use crate::try_views::{Window, in_hyps, timed_to_the_end_of_the_blit, views_built, walked};
use mcui::Key;

const STILL: u32 = 27_000;
const SCROLL: u32 = 270_000;

/// One timed key, named by the key and where it left the first shown hypothesis.
struct Move {
    what: String,
    cost: Window,
    scrolls: bool,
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
            "COST {name}: {} {} T-states of {budget}, scrolls {}: {}; {} interrupts took {}, {} without",
            m.what,
            m.cost.whole,
            m.scrolls,
            if m.cost.whole <= budget {
                "met"
            } else {
                "missed"
            },
            m.cost.handled.taken,
            m.cost.handled.tstates,
            m.cost.bare()
        );
    }
}

fn pinned(name: &str, got: &[Move], pins: &[u32]) {
    assert_eq!(got.len(), pins.len(), "{name}: one pin for each move");
    for (m, &pin) in got.iter().zip(pins) {
        within(&format!("{name}: {}", m.what), m.cost.bare(), pin);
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
                44_546, 44_597, 44_663, 117_934, 44_643, 44_592, 44_541, 117_341, 114_199, 114_421,
            ][..],
        ),
        (
            two,
            &[
                44_594, 44_660, 177_807, 44_640, 44_589, 177_783, 174_895, 174_863,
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
            44_534, 44_600, 44_666, 230_065, 44_646, 44_595, 44_544, 314_475, 227_153, 311_555,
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
