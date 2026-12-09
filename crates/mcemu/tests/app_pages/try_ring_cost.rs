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
use crate::try_views::{
    ARITY_COPY, Account, BLANK_THIRD_KEY, SHAPE_NODE, SHORTER_COPY, VIEW_CHECK, order, timed_key,
};
use mcui::Key;

const MS: f64 = 6000.0;
const EVERY: usize = 13;

/// The cost of one window and the far calls from page 4 to the engine's page inside it, with the theorem it was taken on.
type Sample = (u32, u32, usize);

/// What `window` costs and how many engine calls it makes.
fn counted(w: &mut Walker, n: usize, window: impl FnOnce(&mut Walker) -> u32) -> Sample {
    follow_scan(&mut w.list, "before the window");
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let before = w.list.run.far_calls();
    let cost = window(w);
    let end = take_window_calls().unwrap_or_else(|| w.list.run.far_calls());
    (cost, end - before, n)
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

/// The model holds the proof the last close planted for `n` after the app's log is deleted; a proof with no step makes
/// it open the theorem as a new one, which is what the app does.
fn as_new(w: &mut Walker, sweep: &Sweep, n: usize) {
    let mut h = lib_of(sweep.built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    w.list
        .ui
        .restore_proof(mcui::SavedProof {
            library: 0,
            bytes: crate::try_use::saved(&h, n, 0xFF, &[]),
        })
        .expect("the model takes a proof with no step as a new one");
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
            as_new(w, &sweep, n);
            let (cost, calls) = timed_try_counted(w);
            s.fresh.push((cost, calls, n));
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

/// The median, p99 and worst measured, in the order of `got` above. Each window ends at the first poll after the blit starts,
/// a poll being 334 µs, 2,004 T-states at 6 MHz, so a term shorter than a poll moves the end by nothing or by one whole poll
/// and a figure carries each term only to the nearest poll: these are polled. The test of exact windows beside this one gives
/// the sample at the median and at the worst of each series a window that ends at the instruction after the blit, whose branch
/// less main is exactly the calls times 248, and there ty_library's 611 shows whole.
/// The medians, from main's, take from the rig's status table (one more entry in the OS's symbol table for each lookup,
/// create and delete) and from the Z80: Try on a new proof 6,217 and -37, Try on a saved proof 12,232 and -39, the final draw
/// 2,058 and 1,984, the Hyps key 4,025 and 0, a move in the Hyps list 4 and 0, Use 4,075 and 0, Undo by restore 2,047 and 16,
/// CLEAR with a step 10,012 and 0. The Z80 adds ty_library's 611 and 349 a step the scan takes to the two Try series and
/// nothing to the others: in the Try series the end of the window stays at its poll (-37, -39) or goes to the next, and in a
/// series the Z80 adds nothing to (the final draw's 1,984 is one poll, Undo's 16 the drift) that is the poll alone. The p99 and worst, table and Z80: Try on a new proof 1,087,535 to 1,095,693 (6,183, 1,975) and 2,078,523 to
/// 2,086,294 (7,649, 122); Try on a saved proof 7,951,027 to 8,077,852 (102,853, 23,972) and 13,640,403 to 13,738,831
/// (83,907, 14,521); the final draw 970,524 to 976,785 (6,210, 51) and 1,517,486 to 1,519,028 (1,567, -25); the Hyps key
/// 1,921,790 to 1,931,583 (10,178, -385) and 2,894,266 to 2,902,426 (8,160, 0). The other series take the table alone: a move
/// 470,511 to 472,488 and 641,226 to 645,227, Use 1,377,527 to 1,381,222 and 2,749,915 to 2,751,990, Undo by restore
/// 1,115,741 to 1,117,694 and 1,698,615 to 1,702,556, CLEAR with a step 1,652,126 to 1,664,269 and 1,806,772 to 1,816,685.
/// A full draw of the Candidates or Hyps view spends 4,866 less (the label of the third key no longer drawn, 4,746, and a
/// copy of 5 fewer bytes, 120); a polled figure moves by that and by the poll its end falls on, 2,004 T-states at most, and the
/// sample at a percentile can be another.
/// Use's median moved from 394,322 to 408,374 (+14,052), its p99 from 1,375,243 to 1,377,077 and its worst from 2,747,994 to
/// 2,747,688: a Use that closes the last goal now runs the finish (6,936 T-states when it binds nothing, more when it
/// binds), and the median sample is another. The first exact Try window (sample 33) moved from 633,680 to 633,746 (+66,
/// `left` 35,655 to 35,721): ty_finish zeroes bytes 10 and 11 of a key's frame before its first call.
const PINS: [(&str, [u32; 3]); 8] = [
    ("Try on a new proof", [572_990, 1_089_692, 2_082_208]),
    ("Try on a saved proof", [948_833, 8_071_516, 13_734_110]),
    ("the final draw", [227_127, 970_674, 1_515_238]),
    ("the Hyps key", [496_647, 1_925_713, 2_898_364]),
    ("a move in the Hyps list", [24_214, 472_488, 645_227]),
    ("Use", [408_374, 1_377_077, 2_747_688]),
    ("Undo by restore", [348_139, 1_113_692, 1_696_517]),
    ("CLEAR with a step", [438_156, 1_664_269, 1_816_685]),
];

/// The engine calls, far calls from page 4 to the engine's page, in the sample that gives the median and in the one that
/// gives the worst of each series.
const CALLS: [[u32; 2]; 8] = [
    [9, 9],
    [13, 54],
    [4, 4],
    [8, 8],
    [1, 3],
    [12, 12],
    [8, 8],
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
            as_new(w, &sweep, n);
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

/// Try on a new proof calls ts_count once: 7,226 T-states over the ring table's three entries, where main's walk cost 6,254.
pub const TS_COUNT_WALK: i32 = 7_226 - 6_254;

/// Try on a saved proof tests for an archived log in ts_open (5 T-states) and calls ts_handed from te_saved (303 with its loads).
pub const SAVED_OPEN: i32 = 5 + 303;

/// The series, the sample (as `figures` printed it for the median and the worst when main was measured, so the number
/// is fixed and not the median now), and the account of its exact window. A window that draws a goal holding an
/// unknown has main's ellipsis row in its main figure and the goal's draw in `left`; one that does not has the
/// builder's saving, a negative `left`.
/// Try on a saved proof moved by 177 T-states in sample 98 (3 steps) and by 36,915 in sample 147 (grpinva, 45 steps: a long
/// replay that lands on an open goal and runs no finish), both in `left`. Sample 98's 177 are the open's 86, the first call's
/// 24 and the idle calls' 19 each, to within 10. In sample 147 the finish flag's test after each condition in
/// eg_dv and eg_declared's call, which every step of a replay pays, is part of it and the rest is not placed.
/// Use moved by 34 T-states in samples 19 and 126, in `left`, as the fixture's uses did.
/// This unit's tests added to the draw and to the landing (try_facts's status and verdict, the landing's test of the goal
/// byte), as the fixture's +319, which went back to main's figure with them taken out: the last frame of Try on a saved
/// proof moved by 324 in sample 118 and 718 in sample 159, and Undo by restore by 18 in samples 112 and 118, all in `left`.
/// The window of Try on a new proof, sample 148 (ismnd), sits on the edge of an interrupt period and takes 30 interrupts in
/// three runs; try_screen's own ismnd window takes 31.
/// The Hyps key of sample 5 and the Undo of sample 112 cost 37 T-states less than main's figures. A flat profile of
/// sample 5's window by routine differs from main's in lw_seek alone, 2,133 against 2,170. 37 is what lw_seek takes
/// when the offset lies below the window's base (220) over when the window holds it (183), so one seek of the window
/// went from a miss to a hit; the library's offsets after the new section moved. Which seek it is has not been found.
const EXACT: [(usize, usize, Account); 16] = [
    (
        0,
        33,
        Account::new(590_439, 633_746 + TS_COUNT_WALK as u32, 9, 11)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(6_045)
            .z80(611)
            .moved(order::DRAW)
            .moved(3 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .moved(TS_COUNT_WALK)
            .left(35_721),
    ),
    (
        0,
        148,
        Account::new(2_009_232, 2_120_769 + TS_COUNT_WALK as u32, 9, 30)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(6_045)
            .z80(611)
            .moved(order::DRAW)
            .moved(36 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .moved(TS_COUNT_WALK)
            .left(100_354),
    ),
    (
        1,
        98,
        Account::new(859_399, 921_089 + SAVED_OPEN as u32, 14, 15)
            .moved(2 * SHORTER_COPY + BLANK_THIRD_KEY)
            .table(10_695)
            .z80(1_661)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(SHAPE_NODE)
            .moved(ARITY_COPY)
            .moved(SAVED_OPEN)
            .left(47_438),
    ),
    (
        1,
        147,
        Account::new(13_211_714, 13_551_321 + SAVED_OPEN as u32, 54, 247)
            .moved(3 * SHORTER_COPY + BLANK_THIRD_KEY)
            .table(79_593)
            .z80(16_319)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(4 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .moved(SAVED_OPEN)
            .left(231_672),
    ),
    (
        2,
        118,
        Account::new(1_165_303, 1_251_838, 12, 22)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(4_264)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(8 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(79_988),
    ),
    (
        2,
        159,
        Account::new(4_016_393, 4_255_677, 44, 78)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(40_508)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(3 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(189_102),
    ),
    (
        3,
        5,
        Account::new(498_252, 595_167, 10, 12)
            .table(4_264)
            .moved(order::VIEW + order::DRAW)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(6 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(91_120),
    ),
    (
        3,
        146,
        Account::new(2_045_663, 2_034_316, 12, 36)
            .table(5_330)
            .moved(order::VIEW + order::DRAW)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(43 * SHAPE_NODE)
            .left(-19_533),
    ),
    (
        4,
        32,
        Account::new(44_534, 45_924, 1, 1)
            .table(1_066)
            .moved(order::HYPS_MOVE)
            .moved(VIEW_CHECK)
            .left(21),
    ),
    (
        4,
        86,
        Account::new(501_299, 501_662, 3, 10)
            .table(2_132)
            .moved(order::HYPS_SCROLL)
            .moved(9 * SHAPE_NODE)
            .left(-3_422),
    ),
    (
        5,
        19,
        Account::new(367_777, 406_581, 12, 9)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(3_198)
            .moved(order::ENTER + order::DRAW)
            .moved(SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(34_241),
    ),
    (
        5,
        126,
        Account::new(1_159_013, 1_239_438, 12, 21)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(3_198)
            .moved(order::ENTER + order::DRAW)
            .moved(18 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(74_009),
    ),
    (
        6,
        112,
        Account::new(265_736, 421_764, 8, 9)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(3_198)
            .moved(order::UNDO + order::LAND_VIEW + order::DRAW)
            .moved(2 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(152_169),
    ),
    (
        6,
        118,
        Account::new(569_910, 626_017, 8, 13)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .table(3_198)
            .moved(order::UNDO + order::LAND_VIEW + order::DRAW)
            .moved(8 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(51_594),
    ),
    (
        7,
        53,
        Account::new(484_883, 494_747, 0, 9)
            .table(9_840)
            .moved(order::CLEAR),
    ),
    (
        7,
        157,
        Account::new(1_869_087, 1_878_951, 0, 11)
            .table(9_840)
            .moved(order::CLEAR),
    ),
];
