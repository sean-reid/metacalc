//! What the Hyps view's moves cost on the reference OS at 6 MHz, key entry to the end of the blit, for a one row
//! and a two row goal and for ring's theorem with the most hypotheses. The design's budget is 4.5 ms (27,000
//! T-states) for a move that keeps the first shown hypothesis and 45 ms (270,000) for one that changes it, the
//! whole window counted, interrupt handlers included. A scrolling move on the fixtures is asserted under its
//! budget. The budget is missed by decision where a move stays inside the page (about 45,300 T-states, 7.5 ms,
//! of which the blit of two rows is 22,676) and by the two scrolls on ovmpodxf that bring its heaviest row into
//! view (screen_try_part.inc's header); those are asserted over the budget and under a ceiling a little above
//! what they measure. Every move has an account (main's figure, the head's, the engine calls and the interrupts taken, less the
//! handlers and their acceptance); the ceilings are for the whole window.

use crate::app::*;
use crate::built::shipped_staged;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::*;
use crate::try_views::{
    Account, Window, in_hyps, timed_to_the_end_of_the_blit, views_built, walked,
};
use mcui::Key;

const STILL: u32 = 27_000;
const SCROLL: u32 = 270_000;
/// The greatest whole window of a move inside the page over the two fixture theorems, measured.
const IN_PAGE: u32 = 45_406;
/// The greatest whole window of a move inside the page on ovmpodxf.
const OVMPODXF_IN_PAGE: u32 = 45_409;

/// The ceiling of a window measured at `measured`: ceil(measured x 1.001 / 250) x 250.
const fn ceiling(measured: u32) -> u32 {
    ((measured as u64 * 1001).div_ceil(250_000) * 250) as u32
}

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
            "COST {name}: {} {} T-states of {budget}, scrolls {}: {}; {} interrupts took {}, {} without them, {} without their acceptance too, {} engine calls",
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
            m.cost.bare(),
            m.cost.exact(),
            m.cost.calls
        );
    }
}

/// The whole window against the budget it has: under it where the budget is met, which is every scroll but the
/// `misses` (by name, with the whole window each measures), and over it and under the ceiling of the measured figure
/// for a move inside the page and for a miss.
#[track_caller]
fn whole_window(name: &str, m: &Move, misses: &[(&str, u32)]) {
    let whole = m.cost.whole;
    let what = format!("{name}: {}", m.what);
    let measured = match (m.scrolls, misses.iter().find(|(n, _)| *n == m.what)) {
        (false, _) => None,
        (true, Some(&(_, measured))) => Some(measured),
        (true, None) => {
            assert!(whole <= SCROLL, "{what}: {whole} T-states, budget {SCROLL}");
            return;
        }
    };
    let budget = if m.scrolls { SCROLL } else { STILL };
    assert!(
        whole > budget,
        "{what}: {whole} T-states now meets {budget}"
    );
    if let Some(measured) = measured {
        assert_eq!(whole, measured, "{what}: the whole window measured");
    }
    let ceiling = ceiling(measured.unwrap_or(IN_PAGE));
    assert!(
        whole <= ceiling,
        "{what}: {whole} T-states, ceiling {ceiling}"
    );
}

/// The accounts of `got` one for one, the budgets, and the greatest whole window of a move inside the page.
fn pinned(name: &str, got: &[Move], accounts: &[Account], misses: &[(&str, u32)]) -> u32 {
    assert_eq!(
        got.len(),
        accounts.len(),
        "{name}: one account for each move"
    );
    for (m, account) in got.iter().zip(accounts) {
        account.holds(&format!("{name}: {}", m.what), &m.cost);
        whole_window(name, m, misses);
    }
    got.iter()
        .filter(|m| !m.scrolls)
        .map(|m| m.cost.whole)
        .max()
        .expect("a move inside the page")
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_moves_of_the_hyps_view_cost_what_they_print() {
    let built = views_built();
    let [_, _, many, two] = walked(built);
    let mut all = Vec::new();
    for (case, accounts) in [(many, &MANY[..]), (two, &TWO[..])] {
        let mut w = in_hyps(built, true, case.n);
        let got = walk(&mut w, case.page());
        let name = format!("{case:?}");
        report(&name, &got);
        all.push((name, got, accounts));
    }
    let mut top = 0;
    for (name, got, accounts) in all {
        top = top.max(pinned(&name, &got, accounts, &[]));
    }
    assert_eq!(
        top, IN_PAGE,
        "the greatest whole window of a move inside the page"
    );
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
    let top = pinned(
        "ovmpodxf",
        &got,
        &OVMPODXF,
        &[("Up 8", 320_736), ("Left 10", 317_816)],
    );
    assert_eq!(
        top, OVMPODXF_IN_PAGE,
        "the greatest move inside the page of ovmpodxf"
    );
}

/// The accounts of the ten moves over the theorem with more than a page of hypotheses and a one row goal, of the eight
/// over the one with a two row goal, and of the ten over ovmpodxf, in the order `walk` presses them: main's figure,
/// the head's, the engine calls and the interrupts taken, less the handlers and their acceptance. The first Down on
/// ovmpodxf takes no interrupt: its window ends before the next one falls.
const MANY: [Account; 10] = [
    Account::new(44_531, 44_800, 1, 1).moved(21),
    Account::new(44_582, 44_851, 1, 1).moved(21),
    Account::new(44_633, 44_902, 1, 1).moved(21),
    Account::new(118_117, 118_452, 3, 4).moved(-409),
    Account::new(44_628, 44_897, 1, 1).moved(21),
    Account::new(44_577, 44_846, 1, 1).moved(21),
    Account::new(44_526, 44_795, 1, 1).moved(21),
    Account::new(117_524, 117_859, 3, 4).moved(-409),
    Account::new(114_382, 114_717, 3, 4).moved(-409),
    Account::new(114_604, 114_939, 3, 4).moved(-409),
];
const TWO: [Account; 8] = [
    Account::new(44_579, 44_848, 1, 1).moved(21),
    Account::new(44_630, 44_899, 1, 1).moved(21),
    Account::new(178_030, 177_721, 3, 5).moved(-1_053),
    Account::new(44_625, 44_894, 1, 1).moved(21),
    Account::new(44_574, 44_843, 1, 1).moved(21),
    Account::new(178_006, 177_697, 3, 5).moved(-1_053),
    Account::new(175_118, 174_809, 3, 5).moved(-1_053),
    Account::new(175_086, 174_777, 3, 5).moved(-1_053),
];
const OVMPODXF: [Account; 10] = [
    Account::new(44_534, 44_803, 1, 1).moved(21),
    Account::new(44_585, 44_854, 1, 1).moved(21),
    Account::new(44_636, 44_905, 1, 1).moved(21),
    Account::new(230_218, 229_375, 3, 6).moved(-1_587),
    Account::new(44_631, 44_900, 1, 1).moved(21),
    Account::new(44_580, 44_849, 1, 1).moved(21),
    Account::new(44_529, 44_798, 1, 1).moved(21),
    Account::new(314_668, 313_725, 3, 7).moved(-1_687),
    Account::new(227_306, 226_463, 3, 6).moved(-1_587),
    Account::new(311_748, 310_805, 3, 7).moved(-1_687),
];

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
