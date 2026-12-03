//! What the proving screen's keys cost on the reference OS at 6 MHz over ring's own proofs: for every 13th close of a
//! theorem's proof, the saved proof up to it is planted and Try on it, the Hyps key, the cursor moves down to the
//! hypothesis, Use and Undo are timed from the key's entry to scr_key to the end of the frame's blit, and Try on the
//! same theorem with no saved proof first. Printed as median, 99th percentile and worst, and pinned within `within`.

use crate::app::TRY_PAGE;
use crate::list_rig::within;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_exact::{exact_key, exact_replay};
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_sweeps::*;
use crate::try_views::{Account, timed_key};
use mcui::Key;

const MS: f64 = 6000.0;
const EVERY: usize = 13;

/// The cost of one window and the far calls from page 4 to the engine's page inside it, with the theorem it was taken on.
type Sample = (u32, u32, usize);

/// What `window` costs and how many engine calls it makes.
fn counted(w: &mut Walker, n: usize, window: impl FnOnce(&mut Walker) -> u32) -> Sample {
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let before = w.list.run.far_calls();
    let cost = window(w);
    (cost, w.list.run.far_calls() - before, n)
}

/// The median, the 99th percentile and the worst of `all`, printed, with the engine calls in the samples that give the
/// median and the worst.
fn figures(what: &str, all: Vec<Sample>) -> ([u32; 3], [u32; 2]) {
    for (n, (cost, calls, theorem)) in all.iter().enumerate() {
        println!("SAMPLE {what}: {n} theorem {theorem} cost {cost} calls {calls}");
    }
    let mut all: Vec<(u32, u32, usize, usize)> = all
        .into_iter()
        .enumerate()
        .map(|(ord, (cost, calls, theorem))| (cost, calls, theorem, ord))
        .collect();
    all.sort_unstable();
    let at = |p: usize| all[(all.len() - 1) * p / 100];
    let (median, p99, worst) = (at(50), at(99), all[all.len() - 1]);
    let got = [median.0, p99.0, worst.0];
    println!(
        "{what}: {} samples, median {} p99 {} worst {} T-states ({:.1} / {:.1} / {:.1} ms); engine calls {} in the median sample (theorem {}, sample {}), {} in the worst (theorem {}, sample {})",
        all.len(),
        got[0],
        got[1],
        got[2],
        f64::from(got[0]) / MS,
        f64::from(got[1]) / MS,
        f64::from(got[2]) / MS,
        median.1,
        median.2,
        median.3,
        worst.1,
        worst.2,
        worst.3
    );
    (got, [median.1, worst.1])
}

#[derive(Default)]
struct Series {
    fresh: Vec<Sample>,
    saved: Vec<Sample>,
    frame: Vec<Sample>,
    hyp: Vec<Sample>,
    moves: Vec<Sample>,
    used: Vec<Sample>,
    undone: Vec<Sample>,
    leave: Vec<Sample>,
}

/// Polled: all eight series end at the first 2,000 T-state poll after the blit starts, with the blit not in the window, banded by `within` (2% below and 1% above
/// the pin, for median, p99 and worst). `the_windows_of_the_keys_over_ring_s_own_proofs_that_end_at_the_blit_are_the_calls_times_the_crossing` is the exact test of the same keys, for the sample at the median and
/// the worst of each series; for the final draw it holds the last frame's window (the third series, `all[2]`), and no exact window starts
/// at the settled phase.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn the_keys_of_the_proving_screen_cost_what_they_print_over_ring_s_own_proofs() {
    let sweep = Sweep::shipped("ring");
    let mut s = Series::default();
    let taken = visit(
        &sweep,
        true,
        0..sweep.len(),
        &|i| i % EVERY == 0,
        &mut |w, _, c| {
            let n = c.theorem;
            s.fresh.push(counted(w, n, timed_try));
            assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves a new proof");
            plant_prefix(w, c);
            w.list.run.count_far_calls(TRY_PAGE, "far_page3");
            let r = timed_replay(w, F4, Key::F4);
            s.saved.push((r.total, r.calls.1, n));
            s.frame
                .push((r.total - r.settled, r.calls.1 - r.calls.0, n));
            s.hyp
                .push(counted(w, n, |w| timed_key(w, F2, Key::F2, "the Hyps key")));
            for _ in 0..c.hyp {
                s.moves
                    .push(counted(w, n, |w| timed_key(w, DOWN, Key::Down, "a move")));
            }
            s.used
                .push(counted(w, n, |w| timed_key(w, ENTER, Key::Enter, "Use")));
            s.undone
                .push(counted(w, n, |w| timed_key(w, F4, Key::F4, "Undo")));
            s.leave
                .push(counted(w, n, |w| timed_key(w, CLEAR, Key::Clear, "CLEAR")));
            assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
            delete_log(w, n);
        },
    );
    assert_eq!(
        taken,
        Taken {
            steps: 162,
            theorems: 160,
            leading: 0
        }
    );
    let got = [
        figures("Try on a new proof", s.fresh),
        figures("Try on a saved proof", s.saved),
        figures("the final draw of Try on a saved proof", s.frame),
        figures("the Hyps key", s.hyp),
        figures("a move in the Hyps list", s.moves),
        figures("Use", s.used),
        figures("Undo by restore", s.undone),
        figures("CLEAR with a step", s.leave),
    ];
    for (i, (what, pin)) in PINS.iter().enumerate() {
        assert_eq!(
            got[i].1, CALLS[i],
            "{what}: the engine calls in the median and the worst sample"
        );
        for (k, part) in ["median", "p99", "worst"].iter().enumerate() {
            within(&format!("{what} {part}"), got[i].0[k], pin[k]);
        }
    }
}

/// The median, p99 and worst measured, in the order of `got` above. Each window ends at the first 2,000 T-state poll
/// after the blit starts, so a figure moves by up to a poll when 248 T-states shift where the blit falls: these are
/// polled. The test of exact windows beside this one gives the sample at the median and at the worst of each series
/// a window that ends at the instruction after the blit, whose branch less main is exactly the calls times 248.
const PINS: [(&str, [u32; 3]); 8] = [
    ("Try on a new proof", [530679, 1021179, 1970063]),
    ("Try on a saved proof", [806165, 7581281, 13436408]),
    ("the final draw", [100534, 333581, 428212]),
    ("the Hyps key", [438276, 1622014, 2014344]),
    ("a move in the Hyps list", [22208, 209233, 472492]),
    ("Use", [303877, 872917, 1109759]),
    ("Undo by restore", [199320, 422551, 510839]),
    ("CLEAR with a step", [420171, 1652126, 1806772]),
];

/// The engine calls, far calls from page 4 to the engine's page, in the sample that gives the median and in the one that
/// gives the worst of each series.
const CALLS: [[u32; 2]; 8] = [
    [7, 7],
    [10, 52],
    [4, 4],
    [10, 12],
    [1, 3],
    [10, 10],
    [6, 6],
    [0, 0],
];

const SERIES: [&str; 8] = [
    "Try on a new proof",
    "Try on a saved proof",
    "the last frame of Try on a saved proof",
    "the Hyps key",
    "a move in the Hyps list",
    "Use",
    "Undo by restore",
    "CLEAR with a step",
];

/// The series of the polled test with each window ending at the first instruction after the blit, less handlers and
/// their acceptance, for the samples `EXACT` names: main's figure, the head's and the engine calls.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn the_windows_of_the_keys_over_ring_s_own_proofs_that_end_at_the_blit_are_the_calls_times_the_crossing()
 {
    use crate::try_exact::Exact;
    let sweep = Sweep::shipped("ring");
    let mut all: [Vec<(usize, Exact)>; 8] = Default::default();
    visit(
        &sweep,
        true,
        0..sweep.len(),
        &|i| i % EVERY == 0,
        &mut |w, _, c| {
            let n = c.theorem;
            all[0].push((n, exact_key(w, F4, Key::F4)));
            assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves a new proof");
            plant_prefix(w, c);
            let (total, last) = exact_replay(w, F4, Key::F4);
            all[1].push((n, total));
            all[2].push((n, last));
            all[3].push((n, exact_key(w, F2, Key::F2)));
            for _ in 0..c.hyp {
                all[4].push((n, exact_key(w, DOWN, Key::Down)));
            }
            all[5].push((n, exact_key(w, ENTER, Key::Enter)));
            all[6].push((n, exact_key(w, F4, Key::F4)));
            all[7].push((n, exact_key(w, CLEAR, Key::Clear)));
            assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
            delete_log(w, n);
        },
    );
    for (what, samples) in SERIES.iter().zip(&all) {
        for (ord, (theorem, e)) in samples.iter().enumerate() {
            println!(
                "EXACT {what}: {ord} theorem {theorem} cost {} calls {}",
                e.cost, e.calls
            );
        }
    }
    for (series, ord, account) in EXACT {
        let (_, e) = all[series][ord];
        account.holds_figures(
            &format!("{} sample {ord}", SERIES[series]),
            e.cost,
            e.calls,
            e.interrupts,
        );
    }
}

/// The series, the sample (as `figures` prints it for the median and the worst), and the account of its exact window.
const EXACT: [(usize, usize, Account); 16] = [
    (0, 33, Account::new(590_439, 592_175, 7, 11)),
    (0, 148, Account::new(2_009_232, 2_010_968, 7, 28)),
    (1, 98, Account::new(859_399, 861_879, 10, 15)),
    (1, 147, Account::new(13_211_714, 13_224_610, 52, 241)),
    (2, 118, Account::new(1_165_303, 1_167_287, 8, 21)),
    (2, 159, Account::new(4_016_393, 4_026_809, 42, 74)),
    (3, 5, Account::new(498_252, 500_732, 10, 11)),
    (3, 146, Account::new(2_045_663, 2_048_639, 12, 35)),
    (4, 32, Account::new(44_534, 44_782, 1, 1)),
    (4, 86, Account::new(501_299, 502_043, 3, 10)),
    (5, 19, Account::new(367_777, 370_257, 10, 8)),
    (5, 126, Account::new(1_159_013, 1_161_493, 10, 20)),
    (6, 112, Account::new(265_736, 267_224, 6, 6)),
    (6, 118, Account::new(569_910, 571_398, 6, 12)),
    (7, 53, Account::new(484_883, 484_883, 0, 9)),
    (7, 157, Account::new(1_869_087, 1_869_087, 0, 11)),
];
