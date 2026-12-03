//! What Try on a saved proof and Undo by replay cost on the reference OS at 6 MHz, key to the settled frame: for the fixture's
//! one-step and longest proofs with the parts of the replay, and over a sample of ring's own proofs, each saved as the log
//! the model's driver takes for it. Printed, and pinned within the allowance of `within`.

use crate::app::TRY_PAGE;
use crate::built::shipped_staged;
use crate::checkrig::WAIT;
use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_exact::{Exact, exact_replay};
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use crate::try_views::Account;
use mcedit::oracle::drive;
use mcedit::{Act, Catalog};
use mcpack::mm::{self, Grammar};
use mcui::{Key, SavedProof};

const MS: f64 = 6000.0;

/// The parts of Try on the saved proof of `steps` steps of the chain, in T-states: the open (the key to the first idle
/// call), the first and the last idle call, the final draw and the whole, and the far calls from page 4 to the engine's
/// page in each of the five windows.
fn parts(steps: usize) -> ([u32; 5], [u32; 5]) {
    let run = |count: usize| {
        let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
        w.list.run.count_far_calls(TRY_PAGE, "far_page3");
        w.list.ui.press(Key::F4);
        w.list.log.push(Key::F4);
        let entered = tap(&mut w.list, F4);
        let before = w.list.run.far_calls();
        let mut hits = Vec::new();
        let mut at_hits = Vec::new();
        while hits.len() < count {
            w.list.run.run_to("try_idle_far", WAIT);
            if live_frame(&mut w)[PHASE] == SETTLED {
                break;
            }
            hits.push(w.list.run.m().clock().wrapping_sub(entered.clock));
            at_hits.push(w.list.run.far_calls() - before);
            w.list.run.m().resume(1);
        }
        (hits, at_hits)
    };
    let (hits, at_hits) = run(usize::MAX);
    let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let r = timed_replay(&mut w, F4, Key::F4);
    let n = hits.len();
    let first = if n > 1 { hits[1] - hits[0] } else { 0 };
    let last = if n > 1 { hits[n - 1] - hits[n - 2] } else { 0 };
    let (first_calls, last_calls) = if n > 1 {
        (at_hits[1] - at_hits[0], at_hits[n - 1] - at_hits[n - 2])
    } else {
        (0, 0)
    };
    (
        [hits[0], first, last, r.total - r.settled, r.total],
        [
            at_hits[0],
            first_calls,
            last_calls,
            r.calls.1 - r.calls.0,
            r.calls.1,
        ],
    )
}

/// Undo by replay on the reopened proof of `steps` steps of the chain: the T-states and the phases of its frames.
fn undo_of(steps: usize) -> (u32, Vec<u8>) {
    let (mut w, _, _) = kept(true, "nv", steps as u8, &chain(steps));
    try_settled(&mut w, "the open");
    let r = timed_replay(&mut w, F4, Key::F4);
    (r.total, r.phases)
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_saved_proof_costs_what_it_prints_on_the_fixture() {
    let long = longest();
    for (steps, idle, polled) in [(1, IDLE_ONE, PARTS_ONE), (long, IDLE_LONG, PARTS_LONG)] {
        let (p, calls) = parts(steps);
        println!(
            "Try on a saved proof of {steps} steps: open {} first call {} last call {} final draw {} total {} ({:.0} ms); engine calls {calls:?}",
            p[0],
            p[1],
            p[2],
            p[3],
            p[4],
            f64::from(p[4]) / MS
        );
        for (i, what) in ["open", "first call", "last call"].iter().enumerate() {
            idle[i].holds_figures(&format!("{steps} steps: {what}"), p[i], calls[i]);
        }
        assert_eq!(calls[3], 4, "{steps} steps: the final draw's calls");
        assert_eq!(
            calls[4],
            if steps == 1 { 8 } else { 40 },
            "{steps} steps: the whole"
        );
        for (what, (got, want)) in ["final draw", "total"]
            .iter()
            .zip(p[3..].iter().zip(polled))
        {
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
        for ((what, e), account) in ["Try", "Try's last frame", "Undo", "Undo's last frame"]
            .iter()
            .zip(got)
            .zip(accounts)
        {
            account.holds_figures(&format!("{steps} steps: {what}"), e.cost, e.calls);
        }
    }
}

/// Main's figure, the head's and the engine calls of the four windows of `exact_saved`.
const EXACT_ONE: [Account; 4] = [
    Account::new(485_279, 487_263, 8),
    Account::new(229_718, 231_454, 7),
    Account::new(408_053, 410_533, 10),
    Account::new(252_621, 254_357, 7),
];
const EXACT_LONG: [Account; 4] = [
    Account::new(3_558_682, 3_568_602, 40),
    Account::new(2_956_388, 2_966_060, 39),
    Account::new(3_120_991, 3_131_159, 41),
    Account::new(2_845_316, 2_854_740, 38),
];

/// The open, first call and last call of Try on a saved proof of one step and of the longest: main's figure, the head's
/// and the engine calls in the window. They end at an idle call's entry, so they are exact.
const IDLE_ONE: [Account; 3] = [
    Account::new(262_796, 263_044, 1),
    Account::new(0, 0, 0),
    Account::new(0, 0, 0),
];
const IDLE_LONG: [Account; 3] = [
    Account::new(496_148, 496_396, 1),
    Account::new(120_497, 120_497, 0),
    Account::new(108_345, 108_593, 1),
];
/// The final draw and the total of Try on a saved proof of one step and of the longest, measured. Both end at the first
/// 2,000 T-state poll after the blit, so they are polled; the windows of `exact_saved` give the account of the total.
const PARTS_ONE: [u32; 2] = [94_466, 424_169];
const PARTS_LONG: [u32; 2] = [205_046, 3_571_759];
/// Undo by replay of the longest, measured at the same poll.
const UNDO_LONG: u32 = 3_123_970;

/// The saved logs of every `every`th theorem of ring from the model's own driver.
fn ring_logs(every: usize) -> Vec<(usize, Vec<(u8, u16)>)> {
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
        if i % every != 0 {
            continue;
        }
        let label = db.stmt(theorem).label.clone();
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
        let (_, work) = appvar(&mut w, "MCWORK").expect("the workspace");
        let syntax = work[usize::from(w.list.run.shell.app.label("V_NSYN"))];
        println!(
            "replay try {} {syntax} {} {}",
            steps.len(),
            r.total,
            r.phases.contains(&MARKED)
        );
        tries.push(Sample {
            steps: steps.len(),
            total: r.total,
            marked: r.phases.contains(&MARKED),
        });
        let r = timed_replay(&mut w, F4, Key::F4);
        let (_, kept) = appvar(&mut w, &log_name(*n)).expect("the log");
        let replayed = usize::from(u16::from_le_bytes([kept[12], kept[13]]));
        println!(
            "replay undo {replayed} {syntax} {} {}",
            r.total,
            r.phases.contains(&MARKED)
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

/// The proofs of the sample and the measured median, p99 and worst of Try and of Undo.
const PINS: (usize, [u32; 3], [u32; 3]) = (
    180,
    [910_663, 4_642_244, 12_756_391],
    [766_098, 4_191_809, 11_750_912],
);
const COUNTS: [usize; 8] = [43, 4, 0, 0, 35, 8, 2, 0];
