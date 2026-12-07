//! What the Tree view's arrows cost on the reference OS at 6 MHz, less the interrupt handlers and the acceptance of each: a move
//! inside the window with and without a change of the Go key, a scroll by a row and by a page, from the key to the end of its blit
//! and then each formula, and the call of eg_row for the new row's standing; then the longest stretch with no key read over the
//! rows of ring the probe found dearest and over a sample of opens spread over ring. Printed on every run and pinned within `within`
//! (2% below, 1% above).

use crate::app::TRY_PAGE;
use crate::handled::{ACCEPTANCE, Handled, run_counting_page};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::*;
use crate::try_goals::{opened_with, steps};
use crate::try_pending::live_frame_of;
use crate::try_tree_cost::{
    AUDIBLE, Opened, model_rows, ms, timed_fill, timed_fill_or_stay, timed_open,
};
use mcui::Key;

fn report(what: &str, got: &Opened) {
    println!(
        "{what}: key's frame {} ({:.1} ms), formulas {:?}, whole {} ({:.1} ms)",
        got.key_frame,
        ms(got.key_frame),
        got.rows,
        got.whole,
        ms(got.whole)
    );
}

fn at_and_top(w: &mut Walker) -> (u8, u8) {
    let live = live_frame_of(&mut w.list);
    (live[AT], live[TOP])
}

/// The pins: the key's frame of each case and, for the scrolls, the first formula after it. The moves inside the window are
/// 1,066 more than main's, the scrolls by a row 3,198 and by a page 8,528: the OS's lookups walk one more entry. The Z80 adds
/// nothing, the arrows ask for no status. The first formula after a scroll by a row, from 672,463, takes 2,132 and the one after
/// a page, from 231,172, 1,066. The longest stretches with no key read, from 4,610,167 (isring), 3,290,123 (tfrlem5) and
/// 2,467,029 (dfrecs3), take 2,132, 2,132 and 1,066, and the sample's median, p99 and worst, from 304,743, 976,153 and
/// 1,220,848, take 2,132, 2,132 and 1,066.
const PINS: [(&str, u32); 7] = [
    ("inside, Go changes", 81_311),
    ("inside, Go stays", 55_630),
    ("scroll by a row, Go stays", 166_404),
    ("scroll by a row, Go changes", 192_135),
    ("scroll by a row, its formula", 674_595),
    ("by a page", 302_984),
    ("by a page, its first formula", 232_238),
];

fn pinned(what: &str, got: u32) {
    let (_, pin) = *PINS.iter().find(|p| p.0 == what).expect("a pin");
    within(what, got, pin);
}

/// On the chain of 16 rows (each goal a few bytes, so a formula costs little) only the last row is open: the arrows between it and
/// the one above change the Go key, the others do not.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_arrows_cost_what_they_print() {
    let (mut w, _) = opened_with(true, "t0", &steps(&[("r6", 15)]));
    open_tree(&mut w, "the chain");
    assert_eq!(at_and_top(&mut w), (15, 10));
    let go = timed_fill(&mut w, UP);
    assert_eq!(at_and_top(&mut w), (14, 10));
    let stays = timed_fill(&mut w, UP);
    assert_eq!(at_and_top(&mut w), (13, 10));
    for _ in 0..3 {
        timed_fill(&mut w, UP);
    }
    assert_eq!(at_and_top(&mut w), (10, 10));
    let scroll = timed_fill(&mut w, UP);
    assert_eq!(at_and_top(&mut w), (9, 9));
    let scroll_go = timed_fill(&mut w, RIGHT);
    assert_eq!(at_and_top(&mut w), (15, 10));
    timed_fill(&mut w, LEFT);
    assert_eq!(at_and_top(&mut w), (9, 9));
    let page = timed_fill(&mut w, LEFT);
    assert_eq!(at_and_top(&mut w), (3, 3));
    for (what, got) in [
        ("inside, Go changes", &go),
        ("inside, Go stays", &stays),
        ("scroll by a row, Go stays", &scroll),
        ("scroll by a row, Go changes", &scroll_go),
        ("by a page", &page),
    ] {
        report(what, got);
    }
    assert!(
        go.rows.is_empty() && stays.rows.is_empty(),
        "a move inside the window draws no formula"
    );
    assert_eq!(
        (scroll.rows.len(), scroll_go.rows.len(), page.rows.len()),
        (1, 1, 6)
    );
    pinned("inside, Go changes", go.key_frame);
    pinned("inside, Go stays", stays.key_frame);
    pinned("scroll by a row, Go stays", scroll.key_frame);
    pinned("scroll by a row, Go changes", scroll_go.key_frame);
    pinned("scroll by a row, its formula", scroll.rows[0]);
    pinned("by a page", page.key_frame);
    pinned("by a page, its first formula", page.rows[0]);
}

/// The call of eg_row that asks the new row's standing, which the key makes in a move inside the window: from the stub's entry to the
/// instruction after it, and the lookup of the workspace that came before it in the same key.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_standing_of_the_new_row_costs_what_it_prints() {
    let (mut w, _) = opened_with(true, "t0", &steps(&[("r6", 15)]));
    open_tree(&mut w, "the chain");
    pause(&mut w);
    let entered = tap_counting(&mut w.list, UP);
    let (standing, row, asked) = {
        let app = &w.list.run.shell.app;
        (
            app.label("tta_standing"),
            app.label("tyf_eg_row"),
            app.label("tta_asked"),
        )
    };
    let mut handled: Handled = entered.handled;
    let m = w.list.run.m();
    let mut stretch = |at: u16, handled: &mut Handled| {
        let (clock, taken, took) = (m.clock(), handled.taken, handled.tstates);
        assert!(
            run_counting_page(m, TRY_PAGE, at, 2_000_000, handled),
            "{at:04X} was reached"
        );
        m.clock().wrapping_sub(clock)
            - (handled.tstates - took)
            - ACCEPTANCE * (handled.taken - taken)
    };
    let before = stretch(standing, &mut handled);
    let setup = stretch(row, &mut handled);
    let call = stretch(asked, &mut handled);
    println!(
        "from the key's entry to the question {before} T-states (the lookup of the workspace, eg_counts and the move), the question's setup {setup}, the call of eg_row {call} ({:.1} ms)",
        ms(call)
    );
    within("the call of eg_row", call, 9_351);
}

/// Every row of a tree takes the arrows' one idle call each when the window reaches it: the cost of the dearest, over the whole
/// tree, from the cursor's row up to the first and down to the last. A key that draws no frame is accepted only at an end row,
/// where it moves nothing and comes to no blit; each direction takes as many presses as rows to cross.
fn walk_the_tree(w: &mut Walker) -> (Vec<u32>, usize) {
    let rows = model_rows(w);
    assert!(rows > 1, "a tree of more than one row");
    let mut idle = Vec::new();
    let mut presses = 0;
    for (scan, end, name) in [(UP, 0, "up"), (DOWN, rows - 1, "down")] {
        let start = usize::from(at_and_top(w).0);
        let mut taken = 0;
        loop {
            let before = at_and_top(w);
            let Some(got) = timed_fill_or_stay(w, scan) else {
                assert_eq!(
                    (usize::from(before.0), at_and_top(w)),
                    (end, before),
                    "{name}: a key that draws no frame stays at the end row"
                );
                break;
            };
            taken += 1;
            idle.extend(got.rows.iter().copied());
            idle.push(got.key_frame);
            assert_ne!(at_and_top(w), before, "a key that draws moves the cursor");
            assert!(taken < 400, "the walk ends");
        }
        assert_eq!(taken, start.abs_diff(end), "{name}: a press for each row");
        presses += taken;
    }
    (idle, presses)
}

/// The theorems of ring whose rows the probe found dearest and the step each proof is cut at to put the goal on screen.
const DEAREST: [(&str, usize); 3] = [("isring", 54), ("tfrlem5", 23), ("dfrecs3", 9)];

/// The longest idle call of each, over every row of its tree.
const DEAREST_PINS: [u32; 3] = [4_612_299, 3_292_255, 2_468_095];

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding ring.mclib and ring.mm>"]
fn the_dearest_rows_of_ring_keep_no_key_unread_for_this_long() {
    use crate::built::shipped_staged;
    use crate::try_open::plant;
    use crate::try_sample::ring_logs_where;
    use crate::try_use::{log_name, saved};
    use mcui::SavedProof;
    let logs = ring_logs_where(|_, label| DEAREST.iter().any(|d| d.0 == label));
    let built = shipped_staged();
    let mut h = lib_of(built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    let mut worsts = Vec::new();
    for (name, cut) in DEAREST {
        let (n, steps) = logs
            .iter()
            .find(|(n, _)| lib_of(built).label(*n) == name)
            .unwrap_or_else(|| panic!("{name} has a driven proof"));
        let mut w = crate::try_screen::opened_on(built, true, 2, *n);
        let bytes = saved(&h, *n, 0xFF, &steps[..cut]);
        plant(&mut w, &log_name(*n), &bytes);
        w.list
            .ui
            .restore_proof(SavedProof { library: 0, bytes })
            .expect("the model takes the log");
        crate::try_pending::timed_replay(&mut w, F4, Key::F4);
        let opened = timed_open(&mut w);
        let (walked, presses) = walk_the_tree(&mut w);
        let worst = walked
            .iter()
            .copied()
            .chain(opened.rows.iter().copied())
            .chain([opened.key_frame])
            .max()
            .unwrap();
        println!(
            "{name} cut at step {cut}: the open's longest stretch {} ({:.1} ms), then {presses} arrows over the whole tree, the longest idle call {} ({:.1} ms), a key waits more than 750 ms: {}",
            opened.longest(),
            ms(opened.longest()),
            worst,
            ms(worst),
            worst >= AUDIBLE
        );
        worsts.push((name, worst));
    }
    for ((name, worst), pin) in worsts.into_iter().zip(DEAREST_PINS) {
        within(
            &format!("{name}: the longest stretch with no key read"),
            worst,
            pin,
        );
    }
}

/// A sample of opens spread over ring: the proofs of every `EVERY`th theorem, each cut at a third, two thirds and one step short.
const EVERY: usize = 90;

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding ring.mclib and ring.mm>"]
fn a_sample_of_opens_over_ring_keeps_no_key_unread_for_this_long() {
    use crate::built::shipped_staged;
    use crate::try_open::plant;
    use crate::try_sample::ring_logs_where;
    use crate::try_use::{log_name, saved};
    use mcui::SavedProof;
    let logs = ring_logs_where(|i, _| i % EVERY == 0);
    let built = shipped_staged();
    let mut h = lib_of(built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    let mut longest = Vec::new();
    for (n, steps) in &logs {
        for cut in [
            steps.len() / 3,
            2 * steps.len() / 3,
            steps.len().saturating_sub(1),
        ] {
            if cut == 0 {
                continue;
            }
            let mut w = crate::try_screen::opened_on(built, true, 2, *n);
            let bytes = saved(&h, *n, 0xFF, &steps[..cut]);
            plant(&mut w, &log_name(*n), &bytes);
            w.list
                .ui
                .restore_proof(SavedProof { library: 0, bytes })
                .expect("the model takes the log");
            crate::try_pending::timed_replay(&mut w, F4, Key::F4);
            let got = timed_open(&mut w);
            println!(
                "ring {} steps {cut}: longest stretch {} ({:.1} ms)",
                lib_of(built).label(*n),
                got.longest(),
                ms(got.longest())
            );
            longest.push(got.longest());
        }
    }
    assert!(
        longest.len() >= 60,
        "{} opens, at least 60 are asked for",
        longest.len()
    );
    longest.sort_unstable();
    let at = |p: usize| longest[(longest.len() - 1) * p / 100];
    println!(
        "ring sample, longest stretch with no key read: {} opens, median {} ({:.1} ms), p99 {} ({:.1} ms), worst {} ({:.1} ms), over 750 ms: {}",
        longest.len(),
        at(50),
        ms(at(50)),
        at(99),
        ms(at(99)),
        longest[longest.len() - 1],
        ms(longest[longest.len() - 1]),
        longest.iter().filter(|&&t| t >= AUDIBLE).count()
    );
    within("ring sample median", at(50), 306_875);
    within("ring sample p99", at(99), 978_285);
    within("ring sample worst", longest[longest.len() - 1], 1_221_914);
}
