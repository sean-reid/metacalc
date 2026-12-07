//! What the Tree view costs on the reference OS at 6 MHz, less the interrupt handlers and the acceptance of each: F5 to the end of
//! the blit of the key's frame (the rows' marks, no formula), each formula's idle call to the end of its blit, the longest stretch
//! in which no key is read, F5 to the settled frame, and Go from the key to the end of the blit of the landing. Printed on every
//! run and pinned within 2% below and 1% above.

use crate::frame_rig::set_forced_draw;
use crate::handled::{Handled, run_counting, step_counting};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::*;
use crate::try_aply::{aply, settled_try};
use crate::try_exact::Mark;
use crate::try_goals::{opened_with, steps};
use crate::try_pending::{follow_scan, live_frame_of};

pub const MS: f64 = 6000.0;
/// The owner hears of a key that is not read for this long.
pub const AUDIBLE: u32 = 4_500_000;

/// The windows of one F5: the key's frame, each formula's frame, and the whole.
#[derive(Debug)]
pub struct Opened {
    pub key_frame: u32,
    pub rows: Vec<u32>,
    pub whole: u32,
}

impl Opened {
    /// The longest stretch with no key read: the key's frame and every row are each one.
    pub fn longest(&self) -> u32 {
        self.rows
            .iter()
            .copied()
            .chain([self.key_frame])
            .max()
            .unwrap_or(0)
    }
}

/// F5 on the settled Try screen, the model not asked: the T-states of each frame from the one before it to the end of its blit.
#[track_caller]
pub fn timed_open(w: &mut Walker) -> Opened {
    follow_scan(&mut w.list, "before F5");
    timed_fill(w, F5)
}

/// `scan` on the Tree view, the model not asked: the T-states of the key's frame and then of each formula's frame, each from the one
/// before it to the end of its blit, to the settled frame. A key that draws nothing is not followed.
#[track_caller]
pub fn timed_fill(w: &mut Walker, scan: u8) -> Opened {
    timed_fill_or_stay(w, scan).expect("the key drew a frame")
}

/// `timed_fill`, or none when the key draws no frame within 3,000,000 T-states: the full draw of a window is the dearest first frame.
#[track_caller]
pub fn timed_fill_or_stay(w: &mut Walker, scan: u8) -> Option<Opened> {
    let _plain = set_forced_draw(false);
    pause(w);
    let entered = tap_counting(&mut w.list, scan);
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled = entered.handled;
    let mut last = Mark::at(entered.clock);
    last.handled = handled;
    let first = last;
    let (mut windows, mut left) = (Vec::new(), 1);
    for n in 0..40 {
        let limit = if n == 0 { 3_000_000 } else { 60_000_000 };
        if !run_counting(w.list.run.m(), arm, limit, &mut handled) {
            assert_eq!(n, 0, "the blit's end");
            assert!(
                !run_counting(w.list.run.m(), arm, 300_000, &mut handled),
                "a key that draws nothing comes to no blit"
            );
            return None;
        }
        let now = Mark {
            clock: w.list.run.m().clock(),
            handled,
            calls: 0,
        };
        windows.push(last.to(&now).cost);
        let bits = live_frame_of(&mut w.list)[BITS];
        left = bits.count_ones();
        last = now;
        if left == 0 {
            break;
        }
        step_counting(w.list.run.m(), &mut handled);
    }
    assert_eq!(left, 0, "the fill ended");
    let whole = first.to(&last).cost;
    w.list.run.run(300_000);
    Some(Opened {
        key_frame: windows[0],
        rows: windows[1..].to_vec(),
        whole,
    })
}

/// Go on the cursor's row of the view, the model not asked: the key to the end of the blit of the landing.
#[track_caller]
pub fn timed_go(w: &mut Walker) -> u32 {
    assert_eq!(
        live_frame_of(&mut w.list)[VIEW],
        TREE,
        "Go in the Tree view"
    );
    pause(w);
    let entered = tap_counting(&mut w.list, ENTER);
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled: Handled = entered.handled;
    assert!(
        run_counting(w.list.run.m(), arm, 60_000_000, &mut handled),
        "the blit's end"
    );
    let mut start = Mark::at(entered.clock);
    start.handled = entered.handled;
    let end = Mark {
        clock: w.list.run.m().clock(),
        handled,
        calls: 0,
    };
    w.list.run.run(300_000);
    assert_eq!(
        live_frame_of(&mut w.list)[VIEW],
        0,
        "the Go landed, in the Candidates view"
    );
    start.to(&end).cost
}

/// The rows of the tree the app has just opened, as the model counts them; the model takes F5 here, which it was not asked.
#[track_caller]
pub fn model_rows(w: &mut Walker) -> usize {
    w.list.ui.press(mcui::Key::F5);
    w.list.ui.tree_rows().len()
}

pub fn ms(t: u32) -> f64 {
    f64::from(t) / MS
}

/// The pins: what each case measured, whole and key's frame. From 304,381 and 180,989, 1,016,602 and 276,036, and the 306,881
/// of sixteen rows' key's frame: the rig's status table adds 6,486 and 4,420, 16,730 and 8,684, and 8,684 (the OS's lookups
/// walk one more entry), the Z80 adds nothing, the view asks for no status. Sixteen rows' whole, from 70,963,695, takes the
/// table's 16,730 too; Go over seven rows, from 364,118, takes 2,782, and so does each of the sample's Go median, p99 and worst,
/// from 388,938, 794,006 and 1,380,302; the sample's whole median, p99 and worst, from 3,166,479, 6,669,618 and 7,949,603,
/// take 16,730 each and its longest stretch, from 1,570,756, 1,196.
const PINS: [(&str, u32, u32); 3] = [
    ("one goal", 310_867, 185_409),
    ("seven rows", 1_033_332, 284_720),
    ("sixteen rows", 70_980_425, 315_565),
];

fn pin(what: &str, got: &Opened) {
    println!(
        "{what}: key's frame {} ({:.1} ms), rows {:?}, longest stretch {} ({:.1} ms), whole {} ({:.1} ms)",
        got.key_frame,
        ms(got.key_frame),
        got.rows,
        got.longest(),
        ms(got.longest()),
        got.whole,
        ms(got.whole)
    );
    println!(
        "{what}: a stretch past 750 ms: {}",
        got.longest() >= AUDIBLE
    );
    let (_, whole, key) = *PINS.iter().find(|p| p.0 == what).expect("a pin");
    within(&format!("{what}: whole"), got.whole, whole);
    within(&format!("{what}: key's frame"), got.key_frame, key);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_view_costs_what_it_prints() {
    let (mut w, _) = settled_try(true, "tmp");
    pin("one goal", &timed_open(&mut w));
    assert_eq!(model_rows(&mut w), 1, "one goal: its rows");
    let (mut w, n) = settled_try(true, "tmp");
    for _ in 0..3 {
        aply(&mut w, n, "ax-mp");
    }
    pin("seven rows", &timed_open(&mut w));
    assert_eq!(model_rows(&mut w), 7, "seven rows: its rows");
    let go = timed_go(&mut w);
    println!("Go on the goal on screen: {go} ({:.1} ms)", ms(go));
    within("Go on seven rows", go, 366_900);
    let (mut w, _) = opened_with(true, "t0", &steps(&[("r9", 12), ("r6", 3)]));
    pin("sixteen rows", &timed_open(&mut w));
    assert_eq!(model_rows(&mut w), 16, "sixteen rows: its rows");
    let go = timed_go(&mut w);
    println!("Go on the last row of sixteen: {go} ({:.1} ms)", ms(go));
}

/// The theorems of ring with the most goals in their trees (the probe of the tree's sizes), whose proofs the sample cuts at three
/// places so that the goal on screen lies deep in a big tree.
const LARGEST: [&str; 9] = [
    "rnglz",
    "addrid",
    "ringnegl",
    "00id",
    "oprabidw",
    "tz7.44-2",
    "mul02lem1",
    "ringcom",
    "cnegex",
];

/// The rows of each tree opened by the sample below, in its order.
const TREE_SIZES: [usize; 27] = [
    29, 54, 85, 29, 61, 85, 29, 57, 85, 29, 57, 81, 37, 65, 92, 32, 58, 78, 36, 64, 96, 33, 59, 79,
    30, 56, 86,
];

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding ring.mclib and ring.mm>"]
fn the_view_over_the_theorems_of_ring_with_the_largest_trees() {
    use crate::built::shipped_staged;
    use crate::try_open::plant;
    use crate::try_sample::ring_logs_where;
    use crate::try_use::{log_name, saved};
    use mcui::SavedProof;
    let logs = ring_logs_where(|_, label| LARGEST.contains(&label));
    assert_eq!(
        logs.len(),
        LARGEST.len(),
        "every theorem of the sample has a driven proof"
    );
    let built = shipped_staged();
    let mut h = lib_of(built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    let (mut wholes, mut longest, mut sizes, mut gos) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (n, steps) in &logs {
        for cut in [
            steps.len() / 3,
            2 * steps.len() / 3,
            steps.len().saturating_sub(1),
        ] {
            let mut w = crate::try_screen::opened_on(built, true, 2, *n);
            let bytes = saved(&h, *n, 0xFF, &steps[..cut]);
            plant(&mut w, &log_name(*n), &bytes);
            w.list
                .ui
                .restore_proof(SavedProof { library: 0, bytes })
                .expect("the model takes the log");
            crate::try_pending::timed_replay(&mut w, F4, mcui::Key::F4);
            let got = timed_open(&mut w);
            println!(
                "ring {} steps {cut}: {} rows drawn, key's frame {}, longest {}, whole {}",
                lib_of(built).label(*n),
                got.rows.len() + 1,
                got.key_frame,
                got.longest(),
                got.whole
            );
            sizes.push(model_rows(&mut w));
            assert!(cut > 0, "a proof of the sample is cut after a step");
            let go = timed_go(&mut w);
            println!("ring {} steps {cut}: Go {go}", lib_of(built).label(*n));
            gos.push(go);
            wholes.push(got.whole);
            longest.push(got.longest());
        }
    }
    for (what, all) in [
        ("whole", &mut wholes),
        ("longest stretch", &mut longest),
        ("Go (a landing on main: 77 / 279 / 379 ms)", &mut gos),
    ] {
        all.sort_unstable();
        let at = |p: usize| all[(all.len() - 1) * p / 100];
        println!(
            "ring sample, {what}: {} samples, median {} ({:.1} ms), p99 {} ({:.1} ms), worst {} ({:.1} ms)",
            all.len(),
            at(50),
            ms(at(50)),
            at(99),
            ms(at(99)),
            all[all.len() - 1],
            ms(all[all.len() - 1])
        );
    }
    assert_eq!(sizes, TREE_SIZES, "the rows of each tree of the sample");
    for (what, got, pinned) in [
        ("whole median", wholes[(wholes.len() - 1) / 2], 3_183_209),
        (
            "whole p99",
            wholes[(wholes.len() - 1) * 99 / 100],
            6_686_348,
        ),
        ("whole worst", wholes[wholes.len() - 1], 7_966_333),
        (
            "longest stretch worst",
            longest[longest.len() - 1],
            1_571_952,
        ),
        ("Go median", gos[(gos.len() - 1) / 2], 391_720),
        ("Go p99", gos[(gos.len() - 1) * 99 / 100], 796_788),
        ("Go worst", gos[gos.len() - 1], 1_383_084),
    ] {
        within(&format!("ring sample {what}"), got, pinned);
    }
}
