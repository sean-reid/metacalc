//! What Try on a saved proof and Undo by replay cost on the reference OS at 6 MHz, key to the settled frame: for the fixture's
//! one-step and longest proofs with the parts of the replay, and over a sample of ring's own proofs, each saved as the log
//! the model's driver takes for it. Printed. The open and the idle calls are exact; the rest is pinned within the allowance of `within`.

use crate::app::TRY_PAGE;
use crate::built::shipped_staged;
use crate::checkrig::WAIT;
use crate::handled::{run_counting, step_counting};
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_exact::{Exact, Mark, exact_replay, start_counting};
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_ring_cost::SAVED_OPEN;
use crate::try_screen::*;
use crate::try_use::*;
use crate::try_views::{
    ARITY_COPY, Account, BLANK_THIRD_KEY, SHAPE_NODE, SHORTER_COPY, TRY_FLAG_START, TRY_FLAG_STEP,
    order,
};
use mcedit::oracle::drive;
use mcedit::{Act, Catalog};
use mcpack::mm::{self, Grammar};
use mcui::{Key, SavedProof};

const MS: f64 = 6000.0;

/// The windows of Try on the saved proof of `steps` steps of the chain that end at an idle call's entry: the open (the
/// key to the first idle call), the first idle call and the last, each less its handlers and their acceptance. The
/// final draw and the whole end at a poll after the blit starts, so they are raw clock differences with handlers inside:
/// they and the far calls to the engine's page in each of the two.
fn parts(steps: usize) -> ([Exact; 3], [u32; 2], [u32; 2], Vec<u8>) {
    let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let entered = tap_counting(&mut w.list, F4);
    let first = start_counting(&mut w);
    let idle = w.list.run.shell.app.label("try_idle_far");
    let mut handled = entered.handled;
    let (mut marks, mut phases) = (Vec::new(), Vec::new());
    loop {
        assert!(
            run_counting(w.list.run.m(), idle, WAIT, &mut handled),
            "an idle call was reached"
        );
        let phase = live_frame(&mut w)[PHASE];
        if phase == SETTLED {
            break;
        }
        phases.push(phase);
        marks.push(Mark {
            clock: w.list.run.m().clock(),
            handled,
            calls: w.list.run.far_calls() - first,
        });
        step_counting(w.list.run.m(), &mut handled);
    }
    let n = marks.len();
    assert!(n > 0, "{steps} steps: the open reached an idle call");
    let none = Exact {
        whole: 0,
        cost: 0,
        calls: 0,
        interrupts: 0,
    };
    let idles = [
        Mark::at(entered.clock).to(&marks[0]),
        if n > 1 { marks[0].to(&marks[1]) } else { none },
        if n > 1 {
            marks[n - 2].to(&marks[n - 1])
        } else {
            none
        },
    ];
    let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let r = timed_replay(&mut w, F4, Key::F4);
    (
        idles,
        [r.total - r.settled, r.total],
        [r.calls.1 - r.calls.0, r.calls.1],
        phases,
    )
}

/// Undo by replay on the reopened proof of `steps` steps of the chain: the T-states and the phases of its frames.
fn undo_of(steps: usize) -> (u32, Vec<u8>) {
    let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
    try_settled(&mut w, "the open");
    let r = timed_replay(&mut w, F4, Key::F4);
    (r.total, r.phases)
}

/// The open, the first and the last idle call are exact, as the accounts say. Polled: the final draw and the total, and
/// Undo by replay of the longest, end at the first 2,000 T-state poll after the blit starts and are banded by `within` (2% below,
/// 1% above). `the_saved_proof_windows_that_end_at_the_blit_are_the_calls_times_the_crossing` is the exact test of Try's
/// total and Undo's total for the same proofs, and of the last frame, a window that contains the final draw and does not measure it alone.
#[test]
#[ignore = "needs the reference ROM image"]
fn a_saved_proof_costs_what_it_prints_on_the_fixture() {
    let long = longest();
    for (steps, idle, polled) in [(1, IDLE_ONE, PARTS_ONE), (long, IDLE_LONG, PARTS_LONG)] {
        let (windows, p, calls, phases) = parts(steps);
        println!(
            "Try on a saved proof of {steps} steps: open {} first call {} last call {} final draw {} total {} ({:.0} ms); engine calls in the final draw and the whole {calls:?}, {} idle calls",
            windows[0].cost,
            windows[1].cost,
            windows[2].cost,
            p[0],
            p[1],
            f64::from(p[1]) / MS,
            phases.len()
        );
        for ((what, e), account) in ["open", "first call", "last call"]
            .iter()
            .zip(windows)
            .zip(idle)
        {
            account.holds_figures(
                &format!("{steps} steps: {what}"),
                e.cost,
                e.calls,
                e.interrupts,
            );
        }
        if steps == 1 {
            assert!(
                phases.iter().all(|&p| p == REPLAYING),
                "{steps} steps: no mark: {phases:?}"
            );
        } else {
            assert_eq!(
                phases[..2],
                [REPLAYING, MARKED],
                "{steps} steps: the first call is the one that puts the mark up, with no step run"
            );
        }
        assert_eq!(calls[0], 4, "{steps} steps: the final draw's calls");
        assert_eq!(
            calls[1],
            if steps == 1 { 12 } else { 42 },
            "{steps} steps: the whole"
        );
        for (what, (got, want)) in ["final draw", "total"].iter().zip(p.iter().zip(polled)) {
            within(&format!("{steps} steps: {what}"), *got, want);
        }
    }
    let (total, phases) = undo_of(long);
    println!(
        "Undo by replay of {long} steps: {total} T-states ({:.0} ms), phases {phases:?}",
        f64::from(total) / MS
    );
    within("Undo by replay of the longest", total, UNDO_LONG);
    assert_eq!(phases, [REPLAYING, MARKED, SETTLED]);
}

/// Try on the saved proof of `steps` steps of the chain, then Undo by replay: each key's window to the end of the blit
/// of the settled frame and the window of that frame's blit alone, less handlers and their acceptance.
fn exact_saved(steps: usize) -> [Exact; 4] {
    let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
    let (tried, tried_last) = exact_replay(&mut w, F4, Key::F4);
    let (undone, undone_last) = exact_replay(&mut w, F4, Key::F4);
    [tried, tried_last, undone, undone_last]
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_saved_proof_windows_that_end_at_the_blit_are_the_calls_times_the_crossing() {
    let long = longest();
    for (steps, accounts) in [(1, EXACT_ONE), (long, EXACT_LONG)] {
        let got = exact_saved(steps);
        for e in got {
            println!(
                "EXACT {steps} steps: cost {} calls {} interrupts {}",
                e.cost, e.calls, e.interrupts
            );
        }
        for ((what, e), account) in ["Try", "Try's last frame", "Undo", "Undo's last frame"]
            .iter()
            .zip(got)
            .zip(accounts)
        {
            account.holds_figures(
                &format!("{steps} steps: {what}"),
                e.cost,
                e.calls,
                e.interrupts,
            );
        }
    }
}

/// Main's figure, the head's and the engine calls of the four windows of `exact_saved`. Try lands on a goal that holds
/// an unknown: main drew the ellipsis row there and the head draws the goal, which is most of Try's `left` (the
/// longest proof's goal is a term nested 33 deep). Undo lands on the goal before, which holds none; its `left` is not
/// accounted for. A replay that ends under the line makes the landing's check of the goal's bytes: two engine calls and
/// about 10,000 T-states in `left`. The one step's Try moved from 646,562 to 646,701 (+139, in `left`, 151,289 to 151,428):
/// the open's +86 of ty_finish's zeroing and the +53 of a second entry to it in the window; the last frame's window moved from
/// 385,509 to 385,562 (+53, `left` 151,212 to 151,265).
/// The longest proof's windows moved by one compare of try_idle's TYF_FINISH test, 19 T-states, on each idle call, 34 of Try's (646)
/// and 33 of Undo's (627), and 15 more: Try's last frame by 661 (8,263,060 to 8,263,721), Undo's by 642 (7,850,717 to 7,851,359), Undo by 748
/// (8,063,358 to 8,064,106, 642 and 106, the zeroing's 86 and 20) and Try by 771 (8,840,962 to 8,841,733: 661, the open's 86 and
/// the first call's 24).
const EXACT_ONE: [Account; 4] = [
    Account::new(485_279, 646_701 + SAVED_OPEN as u32, 12, 12)
        .moved(2 * SHORTER_COPY + BLANK_THIRD_KEY)
        .moved(SAVED_OPEN)
        .table(7_522)
        .z80(963)
        .moved(order::LAND_VIEW + order::DRAW)
        .moved(2 * SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(151_428),
    Account::new(229_718, 385_562, 11, 7)
        .moved(SHORTER_COPY + BLANK_THIRD_KEY)
        .table(3_198)
        .moved(order::LAND_VIEW + order::DRAW)
        .moved(2 * SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(151_265),
    Account::new(408_053, 431_650, 14, 8)
        .moved(2 * SHORTER_COPY + BLANK_THIRD_KEY)
        .table(4_264)
        .moved(order::UNDO + order::UNDO_REPLAY + order::LAND_VIEW + order::DRAW)
        .moved(SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(17_410),
    Account::new(252_621, 274_342, 11, 4)
        .moved(SHORTER_COPY + BLANK_THIRD_KEY)
        .table(3_198)
        .moved(order::LAND_VIEW + order::DRAW)
        .moved(SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(17_251),
];
const EXACT_LONG: [Account; 4] = [
    Account::new(3_558_682, 8_841_733 + SAVED_OPEN as u32, 42, 82)
        .moved(3 * SHORTER_COPY + BLANK_THIRD_KEY)
        .moved(SAVED_OPEN)
        .table(66_476)
        .z80(12_131)
        .moved(order::LAND_VIEW + order::DRAW)
        .moved(34 * SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(5_192_127),
    Account::new(2_956_388, 8_263_721, 41, 71)
        .moved(SHORTER_COPY + BLANK_THIRD_KEY)
        .table(37_310)
        .moved(order::LAND_VIEW + order::DRAW)
        .moved(34 * SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(5_257_714),
    Account::new(3_120_991, 8_064_106, 43, 73)
        .moved(3 * SHORTER_COPY + BLANK_THIRD_KEY)
        .table(38_376)
        .moved(order::UNDO + order::UNDO_REPLAY + order::LAND_VIEW + order::DRAW)
        .moved(33 * SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(4_892_256),
    Account::new(2_845_316, 7_851_359, 40, 68)
        .moved(SHORTER_COPY + BLANK_THIRD_KEY)
        .table(36_244)
        .moved(order::LAND_VIEW + order::DRAW)
        .moved(33 * SHAPE_NODE)
        .moved(ARITY_COPY)
        .left(4_957_847),
];

/// The open, first call and last call of Try on a saved proof of one step and of the longest: main's figure, the head's,
/// the engine calls and the interrupts in the window, less the handlers and their acceptance. They end at an idle call's
/// entry, so they are exact. None draws the goal. The long proof's first call is the one that puts the mark up and runs
/// no step: main redrew the whole pending frame for it (118,125) and the head patches row 0 alone (TYP_TITLE, 52,351), so
/// that window is 65,774 shorter and holds one interrupt less. The open's 77 is eg_start's try flag (22) and 55 not
/// accounted for; the last call's 42 is a step's try flag (37) and 5 not accounted for. The one step's open moved from
/// 262,413 to 262,499 and the longest's from 525,965 to 526,051 (+86 each, in `left`, 55 to 141): ty_finish zeroes bytes 10 and 11
/// of a key's frame before its first call.
const IDLE_ONE: [Account; 3] = [
    Account::new(256_921, 262_499 + SAVED_OPEN as u32, 1, 5)
        .moved(SHORTER_COPY)
        .moved(SAVED_OPEN)
        .table(4_324)
        .z80(963)
        .moved(TRY_FLAG_START)
        .left(141),
    Account::new(0, 0, 0, 0),
    Account::new(0, 0, 0, 0),
];
const IDLE_LONG: [Account; 3] = [
    Account::new(485_529, 526_051 + SAVED_OPEN as u32, 1, 10)
        .moved(SHORTER_COPY)
        .moved(SAVED_OPEN)
        .table(28_100)
        .z80(12_131)
        .moved(TRY_FLAG_START)
        .left(141),
    Account::new(118_125, 53_321, 0, 1)
        .moved(SHORTER_COPY)
        .table(1_066)
        .left(-65_750),
    Account::new(105_973, 107_348, 1, 2)
        .table(1_066)
        .moved(TRY_FLAG_STEP)
        .left(24),
];
/// The final draw and the total of Try on a saved proof of one step and of the longest, measured. Both end at the first
/// poll after the blit starts and the settled frame is found at a poll too (334 µs, 2,004 T-states each), so they are polled;
/// the windows of `exact_saved` give the account of the total. The final draw is of a goal that holds an unknown, which main
/// drew as the ellipsis row (94,466 and 205,046 there).
/// From main's 223,072 and 579,034 for one step the rig's status table adds 4,146 and 12,217, and the Z80, which adds 963 to
/// the open (ty_library's 611, the step's 349 and 3), reads -95 and -170: the open ends before the blit and the ends stay at
/// their polls. For the longest, from 5,353,192 and 8,780,437, the table adds 4,483 and 73,203 and the Z80 1,573 and 15,447,
/// where the open's exact 12,131 is 611, 349 for each of 33 steps and 3 and the rest, 3,316, is the two polls.
/// The final draw and the total lose the full draw's 4,866 (the third key's label 4,746, a shorter copy 120) and the polled end moves
/// by up to a poll, 2,004 T-states; the total of the longest also loses the copies of the open and of the first call, 240.
const PARTS_ONE: [u32; 2] = [223_160, 587_086];
const PARTS_LONG: [u32; 2] = [5_355_063, 8_863_298];
/// Undo by replay of the longest, measured at the same polls: from 8,033,019 the table adds 46,711 and the Z80 nothing.
const UNDO_LONG: u32 = 8_075_500;

/// The saved logs of every `every`th theorem of ring from the model's own driver.
fn ring_logs(every: usize) -> Vec<(usize, Vec<(u8, u16)>)> {
    ring_logs_where(|i, _| i % every == 0)
}

/// The saved logs of the theorems of ring, the index in the source and the label given, that `wanted` accepts.
pub fn ring_logs_where(wanted: impl Fn(usize, &str) -> bool) -> Vec<(usize, Vec<(u8, u16)>)> {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES");
    let src = std::fs::read_to_string(format!("{dir}/ring.mm")).expect("the source");
    let bytes = std::fs::read(format!("{dir}/ring.mclib")).expect("the library");
    let db = mm::parse(src.into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(
        &db,
        &grammar,
        u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
    );
    let lib = lib_of(shipped_staged());
    let number = |label: &str| (0..lib.len()).find(|&i| lib.label(i) == label);
    let mut out = Vec::new();
    for (i, theorem) in db.theorems().enumerate() {
        let label = db.stmt(theorem).label.clone();
        if !wanted(i, &label) {
            continue;
        }
        let (Ok(driven), Some(n)) = (drive(&catalog, theorem), number(&label)) else {
            continue;
        };
        let hyps = driven.trial.session().hypotheses();
        let steps: Vec<(u8, u16)> = driven
            .trial
            .log()
            .iter()
            .map(|logged| {
                let goal = 0x80 | logged.step.goal as u8;
                match logged.step.act {
                    Act::Apply(a) => (goal, number(&db.stmt(a).label).expect("numbered") as u16),
                    Act::Close(h) => (
                        goal,
                        0x4000 + hyps.iter().position(|&(s, _)| s == h).unwrap() as u16,
                    ),
                }
            })
            .collect();
        if !steps.is_empty() && steps.len() < 97 {
            out.push((n, steps));
        }
    }
    out
}

/// The log in the AppVar starts with the model's saved bytes, and holds no step when the model keeps no proof.
#[track_caller]
fn same_saved(w: &mut Walker, n: usize, what: &str) {
    let (_, bytes) = appvar(w, &log_name(n)).expect("the log");
    match model_bytes(w) {
        Some(want) => assert_eq!(
            &bytes[..want.len()],
            &want[..],
            "theorem {n} {what}: the saved bytes"
        ),
        None => assert_eq!(bytes[12..14], [0, 0], "theorem {n} {what}: no step kept"),
    }
}

struct Sample {
    steps: usize,
    total: u32,
    marked: bool,
}

fn figures(what: &str, mut all: Vec<Sample>, design: [f64; 3]) -> [u32; 3] {
    all.sort_by_key(|s| s.total);
    let at = |p: usize| all[(all.len() - 1) * p / 100].total;
    let got = [at(50), at(99), all[all.len() - 1].total];
    let late = all.iter().filter(|s| s.total > LINE && !s.marked).count();
    let early = all.iter().filter(|s| s.total <= LINE && s.marked).count();
    let over = all.iter().filter(|s| s.total > LINE).count();
    println!(
        "{what}: {} proofs, median {} p99 {} worst {} T-states ({:.0} / {:.0} / {:.0} ms against the design's {} / {} / {}), \
         {} steps at the worst; over 200 ms {over}: {late} without the mark, {early} marked under 200 ms",
        all.len(),
        got[0],
        got[1],
        got[2],
        f64::from(got[0]) / MS,
        f64::from(got[1]) / MS,
        f64::from(got[2]) / MS,
        design[0],
        design[1],
        design[2],
        all[all.len() - 1].steps
    );
    got
}

const LINE: u32 = 1_200_000;
const EARLY: u32 = 900_000;

/// Polled and banded: the median, p99 and worst of the sample of 180 proofs end at the first 2,000 T-state poll after the
/// blit starts and are banded by `within` (2% below, 1% above). No exact test covers this sample: the same keys are exact on the
/// fixture's proofs in `the_saved_proof_windows_that_end_at_the_blit_are_the_calls_times_the_crossing` and on two proofs of
/// ring's sweep (the saved proof and the last frame series, `all[1]` and `all[2]`) in try_ring_cost.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding ring.mclib and ring.mm>"]
fn try_and_undo_on_a_saved_proof_over_a_sample_of_ring() {
    let logs = ring_logs(17);
    let built = shipped_staged();
    let mut h = lib_of(built).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    let (mut tries, mut undos) = (Vec::new(), Vec::new());
    for (n, steps) in &logs {
        let mut w = opened_on(built, true, 2, *n);
        let bytes = saved(&h, *n, 0xFF, steps);
        plant(&mut w, &log_name(*n), &bytes);
        w.list
            .ui
            .restore_proof(SavedProof { library: 0, bytes })
            .expect("the model takes the log");
        let r = timed_replay(&mut w, F4, Key::F4);
        same_saved(&mut w, *n, "Try");
        let (_, work) = appvar(&mut w, "MCWORK").expect("the workspace");
        let syntax = work[usize::from(w.list.run.shell.app.label("V_NSYN"))];
        println!(
            "replay try {} {syntax} {} {} {:?} theorem {n}",
            steps.len(),
            r.total,
            r.phases.contains(&MARKED),
            r.phases
        );
        if r.total > LINE && !r.phases.contains(&MARKED) {
            println!(
                "over 200 ms with no mark: theorem {n}, {} steps, {} T-states",
                steps.len(),
                r.total
            );
        }
        tries.push(Sample {
            steps: steps.len(),
            total: r.total,
            marked: r.phases.contains(&MARKED),
        });
        let r = timed_replay(&mut w, F4, Key::F4);
        same_saved(&mut w, *n, "Undo");
        let (_, kept) = appvar(&mut w, &log_name(*n)).expect("the log");
        let replayed = usize::from(u16::from_le_bytes([kept[12], kept[13]]));
        println!(
            "replay undo {replayed} {syntax} {} {} {:?}",
            r.total,
            r.phases.contains(&MARKED),
            r.phases
        );
        undos.push(Sample {
            steps: replayed,
            total: r.total,
            marked: r.phases.contains(&MARKED),
        });
        assert!(w.key(CLEAR, Key::Clear));
    }
    let count = logs.len();
    let mut counted = Vec::new();
    for all in [&tries, &undos] {
        counted.push(all.iter().filter(|s| s.total > LINE).count());
        counted.push(all.iter().filter(|s| s.total > LINE && !s.marked).count());
        counted.push(all.iter().filter(|s| s.total <= LINE && s.marked).count());
        counted.push(all.iter().filter(|s| s.total <= EARLY && s.marked).count());
    }
    let got = figures("Try on a saved proof", tries, [151.0, 1243.0, 2679.0]);
    let undone = figures("Undo by replay", undos, [144.0, 1236.0, 2672.0]);
    assert_eq!(count, PINS.0, "the proofs of the sample");
    assert_eq!(
        counted, COUNTS,
        "over 200 ms, without the mark, marked under 200 ms, marked under 150 ms: Try and Undo"
    );
    for (i, what) in ["median", "p99", "worst"].iter().enumerate() {
        within(&format!("Try {what}"), got[i], PINS.1[i]);
        within(&format!("Undo {what}"), undone[i], PINS.2[i]);
    }
}

/// The proofs of the sample and the measured median, p99 and worst of Try and of Undo. A replay is marked when its estimate
/// passes 200 ms, and a replay that ends past the line when the bytes of the goal it lands on, drawn at 82 units each, take
/// it over. A saved proof that ends finished runs its finish again at the reopen, after the replay: that is Try's p99
/// (theorem 2543, 60 steps; 4,654,283 before the finish) and its worst (theorem 2980, 29 steps; 12,924,684 before), and
/// the median's 24,194 over 928,850. The replay's estimate does not count the finish that follows, so of the replays over
/// 200 ms Try's 9 unmarked (2 before the finish) are of 2 to 5 steps and land on no goal, Undo's 1 is of 3 steps and
/// ends 275 T-states over the line; no replay under 150 ms shows the mark. From 914,761, 4,586,036 and 12,750,168 for Try and
/// 868,458 for Undo's median: the rig's status table adds 12,164, 58,294 and 145,185 to Try and 10,131 to Undo's median (the
/// OS's lookups walk one more entry), the Z80 adds 1,925, 9,953 and 29,331 to Try, ty_library's 611 and 349 a step the scan
/// takes, and nothing to Undo, whose median reads -38 (the polls). Undo's p99 and worst, from 4,296,881 and 12,983,359, take
/// the table's 40,121 and 92,262. A polled figure moves in whole polls of 2,004 T-states, so a Z80 term under a poll reads as
/// nothing or as a poll, and a window of two polls reads either end's.
const PINS: (usize, [u32; 3], [u32; 3]) = (
    180,
    [953_044, 10_027_425, 46_849_737],
    [878_551, 4_337_002, 13_075_621],
);
const COUNTS: [usize; 8] = [57, 9, 1, 0, 55, 1, 2, 0];
