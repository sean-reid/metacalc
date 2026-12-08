//! What Try costs on the reference OS at 6 MHz before a first check: no status table, so the lookup of each row finds none
//! and ty_status reads the row's record. The full Candidates draw (F2 back from the Hyps view) and the scroll by a page are
//! the keys of try_cursor_cost.rs on the list of 200 of `b1`, and the fill is ring's `grpinva` from its own goal, the
//! whole list of try_scan_cost.rs's longest idle call. Each is printed beside the same key over a table with every
//! assertion checked. The scroll and the fill are printed beside main's pin too and may not wait 100 ms (600,000 T-states)
//! longer than it; main pins no full draw, whose four lookups are pinned by themselves.

use crate::app::{Built, TRY_PAGE};
use crate::handled::{ACCEPTANCE, run_counting_page, step_counting_to};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::sweep_rig::Sweep;
use crate::theorem_rig::*;
use crate::try_cursor::{built, number, try_of};
use crate::try_cursor_cost::{Split, timed_split};
use crate::try_marked::opened_unchecked;
use crate::try_pending::*;
use crate::try_prefixes::{Prefix, each_prefix_opened, prefixes};
use crate::try_scan_cost::{Listed, list_costs, worst_prefixes};
use mcui::Key;

/// The most a key may wait longer than on main: 100 ms at 6 MHz.
const BUDGET: u32 = 600_000;

/// Main's scroll by a page, from try_cursor_cost.rs: to the blit and in it. Main's rows read no record.
const MAIN_PAGE: (u32, u32) = (172_227, 40_126);
/// Main's fill of `grpinva` from its own goal, from try_scan_cost.rs: the first row, the whole list and its longest idle call.
const MAIN_FILL: (u32, u32, u32) = (1_712_267, 46_329_560, 794_758);

/// The full draw by F2, to the blit and in it, with no table: 4,882 below the figure with the third key's label, 4,866 of the draw
/// (4,746 for the label and 120 for a shorter copy) and 16 of the dispatch (the F3 compare). The fill's first row and whole list
/// lose 120 and 240 to the shorter copy. Its four rows' ty_status are 15,208, 13,348, 11,354 and 14,805.
const FULL: (u32, u32) = (340_687, 73_775);
const FULL_ROWS: [u32; 4] = [15_208, 13_348, 11_354, 14_805];
/// The scroll by a page, the dearest over main's of the keys main has a figure for: its four rows' ty_status, the lookup that finds no table
/// (the OS's search of its whole symbol table) and the record's read, sum to 59,621 of which main's lookup of each row is part.
/// Main's window is 212,353 and this one 246,619, 34,266 more and 5.7 ms.
const PAGE: (u32, u32) = (206_493, 40_126);
const PAGE_ROWS: [u32; 4] = [19_127, 16_658, 13_398, 10_438];
/// The fill: the first row, the whole list and the longest idle call.
const FILL: (u32, u32, u32) = (1_715_820, 46_359_686, 794_855);

/// The T-states of each call of ty_status in the window of the key `scan` just tapped, from its entry to the instruction
/// after the call, less the handlers and their acceptance. `limit` is the window's length.
fn status_costs(w: &mut Walker, scan: u8, limit: u32) -> Vec<u32> {
    let status = w.list.run.shell.app.label("ty_status");
    let entered = tap_counting(&mut w.list, scan);
    let mut handled = entered.handled;
    let started = w.list.run.m().clock();
    let mut out = Vec::new();
    loop {
        let m = w.list.run.m();
        let spent = m.clock().wrapping_sub(started);
        if spent >= limit || !run_counting_page(m, TRY_PAGE, status, limit - spent, &mut handled) {
            return out;
        }
        let sp = m.regs().sp;
        let back = m.read_ram(sp, 2);
        let ret = u16::from_le_bytes([back[0], back[1]]);
        let before = (m.clock(), handled);
        let mut returned = false;
        for _ in 0..2_000_000 {
            if step_counting_to(m, ret, sp + 2, &mut handled) {
                returned = true;
                break;
            }
        }
        assert!(returned, "ty_status returned");
        let taken = handled.taken - before.1.taken;
        let handlers = handled.tstates - before.1.tstates;
        out.push(m.clock().wrapping_sub(before.0) - handlers - ACCEPTANCE * taken);
    }
}

/// The full draw and the scroll by a page of `b1`'s list of 200, in the order of try_cursor_cost.rs: the Hyps view and back
/// for the draw, then four moves, the last a scroll by a row, and the scroll by a page. Each key's window and the cost of
/// every ty_status call in it, measured on the machine as it was before the key.
fn keys(w: &mut Walker) -> [(Split, Vec<u32>); 2] {
    follow_scan(&mut w.list, "the list fills");
    let go = |w: &mut Walker, scan: u8, key: Key| {
        follow_scan(&mut w.list, "before the key");
        w.list.ui.press(key);
        w.list.log.push(key);
        let before = w.list.run.m().snapshot();
        let s = timed_split(w, scan);
        w.list.run.shell.forget_model();
        let after = w.list.run.m().snapshot();
        w.list.run.m().restore(&before);
        let calls = status_costs(w, scan, s.total() + 20_000);
        w.list.run.m().restore(&after);
        (s, calls)
    };
    go(w, F2, Key::F2);
    let full = go(w, F2, Key::F2);
    for _ in 0..4 {
        go(w, DOWN, Key::Down);
    }
    let page = go(w, RIGHT, Key::Right);
    [full, page]
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_candidates_keys_before_a_first_check_cost_what_they_print() {
    let mut none = opened_unchecked(built(), 0, number("b1"));
    assert!(none.key(F4, Key::F4), "Try draws");
    let mut all = try_of(true, "b1");
    let (none, all) = (keys(&mut none), keys(&mut all));
    for (what, a, n, pin, calls) in [
        ("full draw", &all[0], &none[0], FULL, 4),
        ("scroll by a page", &all[1], &none[1], PAGE, 0),
    ] {
        println!(
            "UNCHECKED {what}: ty_status per row {:?} with no table, {:?} with every row checked",
            n.1, a.1
        );
        let (a, n) = (a.0, n.0);
        println!(
            "UNCHECKED {what}: no table {} ({} to the blit, {} in it), all checked {} ({} and {}), {} more",
            n.total(),
            n.to_blit,
            n.blit,
            a.total(),
            a.to_blit,
            a.blit,
            i64::from(n.total()) - i64::from(a.total())
        );
        assert_eq!(n.calls, calls, "{what}: the engine calls in the window");
        within(&format!("{what}: to the blit"), n.to_blit, pin.0);
        within(&format!("{what}: the blit"), n.blit, pin.1);
    }
    assert_eq!(none[0].1, FULL_ROWS, "the full draw's four lookups");
    assert_eq!(none[1].1, PAGE_ROWS, "the scroll by a page's four lookups");
    let page = none[1].0.total();
    let main = MAIN_PAGE.0 + MAIN_PAGE.1;
    println!(
        "UNCHECKED scroll by a page: main {main}, {} more",
        i64::from(page) - i64::from(main)
    );
    assert!(
        page <= main + BUDGET,
        "the scroll by a page is over main's by 100 ms"
    );
}

/// The scan of ring's `grpinva` from its own goal, which has the longest whole list of the slowest goals, over `open`.
fn grpinva(open: &dyn Fn(&'static Built, bool, usize, usize) -> Walker) -> Listed {
    let sweep = Sweep::shipped("ring");
    let all = prefixes(&sweep);
    let picked: Vec<Prefix> = worst_prefixes(&all)
        .into_iter()
        .filter(|p| p.label == "grpinva" && p.close.step == 0)
        .collect();
    assert_eq!(picked.len(), 1, "grpinva's own goal");
    let refs: Vec<&Prefix> = picked.iter().collect();
    let mut out = None;
    each_prefix_opened(&sweep, true, &refs, open, &mut |w, p| {
        crate::try_sweeps::plant_prefix(w, &p.close);
        out = Some(list_costs(w));
        assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
        if crate::try_use::appvar(w, &crate::try_use::log_name(p.close.theorem)).is_some() {
            crate::try_sweeps::delete_log(w, p.close.theorem);
        }
    });
    out.expect("the scan was measured")
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_fill_of_a_ring_list_before_a_first_check_costs_what_it_prints() {
    let none = grpinva(&|b, _, stage, n| opened_unchecked(b, stage, n));
    let all = grpinva(&|b, real, stage, n| crate::try_screen::opened_on(b, real, stage, n));
    let first = (
        none.first_row.expect("a row").cost,
        all.first_row.expect("a row").cost,
    );
    let got = (first.0, none.whole.cost, none.longest().window.cost);
    for (what, n, a, main) in [
        ("first row", got.0, first.1, MAIN_FILL.0),
        ("whole list", got.1, all.whole.cost, MAIN_FILL.1),
        (
            "longest call",
            got.2,
            all.longest().window.cost,
            MAIN_FILL.2,
        ),
    ] {
        println!(
            "UNCHECKED grpinva {what}: no table {n}, all checked {a}, main {main}, {} more than main",
            i64::from(n) - i64::from(main)
        );
        assert!(n <= main + BUDGET, "{what}: over main's by 100 ms");
    }
    assert_eq!(
        (none.found, none.calls.len()),
        (197, 213),
        "the list and its calls"
    );
    assert_eq!(
        (all.found, all.calls.len()),
        (197, 213),
        "the list and its calls"
    );
    within("grpinva first row", got.0, FILL.0);
    within("grpinva whole list", got.1, FILL.1);
    within("grpinva longest call", got.2, FILL.2);
}
