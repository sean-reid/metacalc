//! What the proving screen's keys cost on the reference OS at 6 MHz over ring's own proofs: for every 13th close of a
//! theorem's proof, the saved proof up to it is planted and Try on it, the Hyps key, the cursor moves down to the
//! hypothesis, Use and Undo are timed from the key's entry to scr_key to the end of the frame's blit, and Try on the
//! same theorem with no saved proof first. Printed as median, 99th percentile and worst, and pinned within `within`.

use crate::app::TRY_PAGE;
use crate::list_rig::within;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_sweeps::*;
use crate::try_views::{CROSSING, timed_key};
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
fn figures(what: &str, mut all: Vec<Sample>, old: [u32; 3]) -> ([u32; 3], [u32; 2]) {
    for (n, (cost, calls, theorem)) in all.iter().enumerate() {
        println!("SAMPLE {what}: {n} theorem {theorem} cost {cost} calls {calls}");
    }
    all.sort_unstable();
    let at = |p: usize| all[(all.len() - 1) * p / 100];
    let (median, p99, worst) = (at(50), at(99), all[all.len() - 1]);
    let got = [median.0, p99.0, worst.0];
    println!(
        "{what}: {} samples, median {} p99 {} worst {} T-states ({:.1} / {:.1} / {:.1} ms); engine calls {} in the median sample (theorem {}), {} in the worst (theorem {})",
        all.len(),
        got[0],
        got[1],
        got[2],
        f64::from(got[0]) / MS,
        f64::from(got[1]) / MS,
        f64::from(got[2]) / MS,
        median.1,
        median.2,
        worst.1,
        worst.2
    );
    for (part, new, calls, was) in [
        ("median", got[0], median.1, old[0]),
        ("worst", got[2], worst.1, old[2]),
    ] {
        println!(
            "CALLS {what} {part}: old {was} new {new} engine calls {calls}, difference less calls times {CROSSING}: {}",
            i64::from(new) - i64::from(was) - i64::from(calls) * i64::from(CROSSING)
        );
    }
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
        figures("Try on a new proof", s.fresh, OLD[0]),
        figures("Try on a saved proof", s.saved, OLD[1]),
        figures("the final draw of Try on a saved proof", s.frame, OLD[2]),
        figures("the Hyps key", s.hyp, OLD[3]),
        figures("a move in the Hyps list", s.moves, OLD[4]),
        figures("Use", s.used, OLD[5]),
        figures("Undo by restore", s.undone, OLD[6]),
        figures("CLEAR with a step", s.leave, OLD[7]),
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

/// The measured median, p99 and worst, in the order of `got` above.
const PINS: [(&str, [u32; 3]); 8] = [
    ("Try on a new proof", [530679, 1021179, 1970063]),
    ("Try on a saved proof", [806165, 7581281, 13436408]),
    ("the final draw", [100486, 333552, 428063]),
    ("the Hyps key", [438276, 1622014, 2014344]),
    ("a move in the Hyps list", [22199, 209236, 470532]),
    ("Use", [303877, 872917, 1109759]),
    ("Undo by restore", [199320, 422551, 510839]),
    ("CLEAR with a step", [420171, 1652077, 1806744]),
];

/// The median, p99 and worst of the same series on main, before the engine was a far call away.
const OLD: [[u32; 3]; 8] = [
    [528_644, 1_019_305, 1_968_000],
    [804_036, 7_563_121, 13_424_036],
    [100_482, 333_582, 428_100],
    [434_253, 1_620_285, 2_012_182],
    [22_199, 209_204, 472_522],
    [301_879, 870_619, 1_108_024],
    [197_319, 422_528, 508_915],
    [420_171, 1_652_126, 1_806_772],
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
