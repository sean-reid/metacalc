//! What a landing on a goal that holds an unknown costs on the reference OS at 6 MHz: the last slice of a replay with the
//! draw of the goal it lands on, and Use on a hypothesis that lands on the next goal. Each window ends at the instruction
//! after the blit and is less the interrupt handlers and the acceptance of each, so the same code gives the same figure.
//! Taken on the goals of try_goals.rs and, with the built libraries, on ring's samples of try_prefixes.rs and of the closes
//! of its proofs; printed as median, 99th percentile and worst and pinned within 2% below and 1% above.

use crate::list_rig::within;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_exact::{Exact, exact_key, exact_replay};
use crate::try_goals::{prepared, steps};
use crate::try_pending::{PHASE, SETTLED, follow_scan, live_frame};
use crate::try_prefixes::*;
use crate::try_screen::*;
use crate::try_sweeps::*;
use crate::try_views::{ARITY_COPY, Account, BLANK_THIRD_KEY, SHAPE_NODE, SHORTER_COPY, order};
use mcui::Key;

const MS: f64 = 6000.0;
/// Every this many of ring's closes is taken, and those that land on a goal that holds an unknown are kept.
const EVERY: usize = 7;

/// A sample: the window, and the theorem or case it was taken on.
type Sample = (Exact, String);

/// A case's name, theorem and saved steps.
type Case = (&'static str, &'static str, Vec<(u8, u16)>);

fn holds_unknown(w: &Walker) -> bool {
    w.list
        .ui
        .goal_tokens()
        .is_some_and(|t| t.iter().any(|t| t.len() > 1 && t.starts_with('?')))
}

/// The median, the 99th percentile and the worst of the windows, printed with the sample of each and its account.
fn figures(what: &str, all: &[Sample]) -> ([u32; 3], [usize; 2]) {
    for (n, (e, case)) in all.iter().enumerate() {
        println!(
            "SAMPLE {what}: {n} {case} cost {} calls {} interrupts {}",
            e.cost, e.calls, e.interrupts
        );
    }
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|&i| (all[i].0.cost, i));
    let at = |p: usize| order[(order.len() - 1) * p / 100];
    let picks = [at(50), at(99), order[order.len() - 1]];
    let got = picks.map(|i| all[i].0.cost);
    println!(
        "{what}: {} samples, median {} p99 {} worst {} T-states ({:.1} / {:.1} / {:.1} ms); median is sample {} ({}), worst {} ({})",
        all.len(),
        got[0],
        got[1],
        got[2],
        f64::from(got[0]) / MS,
        f64::from(got[1]) / MS,
        f64::from(got[2]) / MS,
        picks[0],
        all[picks[0]].1,
        picks[2],
        all[picks[2]].1
    );
    (got, [picks[0], picks[2]])
}

/// The figures against their pins, and the median and the worst sample's window against its account.
fn pinned(what: &str, all: &[Sample], pin: [u32; 3], exact: [(usize, Account); 2]) {
    let (got, picks) = figures(what, all);
    for (k, part) in ["median", "p99", "worst"].iter().enumerate() {
        within(&format!("{what} {part}"), got[k], pin[k]);
    }
    for (pick, (ord, account)) in picks.into_iter().zip(exact) {
        assert_eq!(pick, ord, "{what}: the sample at the median or the worst");
        let e = all[ord].0;
        account.holds_figures(
            &format!("{what} sample {ord}"),
            e.cost,
            e.calls,
            e.interrupts,
        );
    }
}

/// The last slice of the replay of each case, which lands on a goal that holds an unknown, with its draw.
fn fixture_replays() -> Vec<Sample> {
    let cases: [Case; 6] = [
        ("one unknown", "t0", steps(&[("r1", 1)])),
        ("two unknowns", "t0", steps(&[("r2", 1)])),
        ("permuted", "t0", steps(&[("r4", 1)])),
        ("folds", "tlong", steps(&[("r1", 3)])),
        ("192 bytes", "t0", steps(&[("r9", 12), ("r6", 3)])),
        ("238 tokens", "t1", steps(&[("r7", 21)])),
    ];
    cases
        .into_iter()
        .map(|(name, theorem, chain)| {
            let mut w = prepared(true, theorem, &chain);
            let (_, last) = exact_replay(&mut w, F4, Key::F4);
            assert!(holds_unknown(&w), "{name}");
            (last, name.to_string())
        })
        .collect()
}

/// Use on the hypothesis that closes the first of two goals, landing on the second, which holds an unknown.
fn fixture_uses() -> Vec<Sample> {
    let cases: [Case; 2] = [
        ("small", "hy", steps(&[("r13", 1)])),
        ("folds", "hl", steps(&[("r13", 1)])),
    ];
    cases
        .into_iter()
        .map(|(name, theorem, chain)| {
            let mut w = prepared(true, theorem, &chain);
            exact_replay(&mut w, F4, Key::F4);
            assert!(w.key(F2, Key::F2), "{name}: the Hyps view");
            let used = exact_key(&mut w, ENTER, Key::Enter);
            assert_eq!(w.frame()[5], 2, "{name}: the second goal");
            assert!(holds_unknown(&w), "{name}");
            (used, name.to_string())
        })
        .collect()
}

#[test]
#[ignore = "needs the reference ROM image"]
fn a_landing_on_a_goal_with_an_unknown_costs_what_it_prints_on_the_fixture() {
    let (replays, uses) = (fixture_replays(), fixture_uses());
    figures("fixture replays", &replays);
    figures("fixture uses", &uses);
    pinned(
        "fixture replays",
        &replays,
        FIXTURE_REPLAYS,
        FIXTURE_REPLAYS_EXACT,
    );
    pinned("fixture uses", &uses, FIXTURE_USES, FIXTURE_USES_EXACT);
}

/// The last slice of the replay of ring's sampled prefixes whose goal holds an unknown, and Use over ring's sampled closes
/// that land on one.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn a_landing_on_a_goal_with_an_unknown_costs_what_it_prints_over_ring_s_samples() {
    let (sweep, all, picked) = crate::try_prefixes::ring_selection();
    let picked: Vec<&Prefix> = picked.into_iter().map(|i| &all[i]).collect();
    let mut replays: Vec<Sample> = Vec::new();
    each_prefix(&sweep, true, &picked, &mut |w, p| {
        plant_prefix(w, &p.close);
        let (_, last) = exact_replay(w, F4, Key::F4);
        if holds_unknown(w) {
            replays.push((last, format!("{} step {}", p.label, p.close.step)));
        }
        assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
        delete_log(w, p.close.theorem);
    });
    let mut uses: Vec<Sample> = Vec::new();
    visit(
        &sweep,
        true,
        0..sweep.len(),
        &|i| i % EVERY == 0,
        &mut |w, lib, c| {
            plant_prefix(w, c);
            exact_replay(w, F4, Key::F4);
            assert!(w.key(F2, Key::F2), "the Hyps view");
            for _ in 0..c.hyp {
                assert!(w.key(DOWN, Key::Down));
            }
            let used = exact_key(w, ENTER, Key::Enter);
            if w.list.run.top_kind() == KIND_TRY && holds_unknown(w) {
                uses.push((used, format!("{} step {}", lib.label(c.theorem), c.step)));
            }
            assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
            delete_log(w, c.theorem);
        },
    );
    figures("ring replays", &replays);
    figures("ring uses", &uses);
    pinned("ring replays", &replays, RING_REPLAYS, RING_REPLAYS_EXACT);
    pinned("ring uses", &uses, RING_USES, RING_USES_EXACT);
}

/// The entries of eg_finish in the replay of ring's tfrlem5 at step 63, each with the top frame's goal byte and its cost from
/// its entry to its return, and the whole window's figures. The machine is stepped one instruction at a time.
fn finish_calls_of_the_replay(w: &mut Walker) -> (Exact, Vec<(u8, u32)>) {
    use crate::handled::{Handled, step_counting};
    use crate::realos::BASE;
    use crate::try_exact::Mark;
    use crate::try_use::{FRAME_GOAL, ram_pages};
    follow_scan(&mut w.list, "before the key");
    let before = w.list.shown();
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap_counting(&mut w.list, F4);
    let (arm, finish) = {
        let app = &w.list.run.shell.app;
        (app.label("app_arm"), app.label("eg_finish"))
    };
    let mut handled: Handled = entered.handled;
    let mut calls = Vec::new();
    let mut open: Option<(Mark, u16, u16, u8)> = None;
    let mut blits = 0;
    let mut from_blit = Mark::at(entered.clock);
    for _ in 0..40_000_000 {
        step_counting(w.list.run.m(), &mut handled);
        let (pc, sp) = {
            let m = w.list.run.m();
            (m.pc(), m.regs().sp)
        };
        if let Some((from, ret, at, goal)) = open {
            if pc == ret && sp == at + 2 {
                let to = Mark {
                    clock: w.list.run.m().clock(),
                    handled,
                    calls: 0,
                };
                calls.push((goal, from.to(&to).cost));
                open = None;
            }
        } else if pc == finish && w.list.run.m().in_port(6) == crate::app::KERNEL_PAGE {
            let back = ram_pages(w.list.run.m(), sp, 2);
            let goal = live_frame(w)[FRAME_GOAL];
            let from = Mark {
                clock: w.list.run.m().clock(),
                handled,
                calls: 0,
            };
            open = Some((from, u16::from_le_bytes([back[0], back[1]]), sp, goal));
        } else if pc == arm && w.list.run.m().in_port(6) == BASE {
            blits += 1;
            let live = live_frame(w);
            let now = Mark {
                clock: w.list.run.m().clock(),
                handled,
                calls: 0,
            };
            let slice = from_blit.to(&now);
            from_blit = now;
            println!(
                "BLIT {blits} phase {} goal byte {:02X} eg_finish calls so far {}, slice {} T-states, {} interrupts",
                live[PHASE],
                live[FRAME_GOAL],
                calls.len(),
                slice.cost,
                slice.interrupts
            );
            if live[PHASE] == SETTLED {
                break;
            }
        }
    }
    assert!(open.is_none(), "an eg_finish call is open");
    let end = Mark {
        clock: w.list.run.m().clock(),
        handled,
        calls: 0,
    };
    w.list.run.run(300_000);
    (Mark::at(entered.clock).to(&end), calls)
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn the_ring_replay_of_tfrlem5_at_step_63_lands_on_an_open_goal_and_runs_no_finish() {
    let (sweep, all, picked) = crate::try_prefixes::ring_selection();
    let picked: Vec<&Prefix> = picked.into_iter().map(|i| &all[i]).collect();
    let mut seen = None;
    let mut n = 0;
    each_prefix(&sweep, true, &picked, &mut |w, p| {
        if seen.is_some() {
            return;
        }
        plant_prefix(w, &p.close);
        if p.label == "tfrlem5" && p.close.step == 63 {
            let (e, calls) = finish_calls_of_the_replay(w);
            assert!(holds_unknown(w));
            assert_ne!(
                w.frame()[crate::try_use::FRAME_GOAL],
                0xFF,
                "a goal is open"
            );
            seen = Some((n, e, calls));
        } else {
            let (_, last) = exact_replay(w, F4, Key::F4);
            if holds_unknown(w) {
                n += 1;
                println!("PRIOR {n} {} {}", p.label, last.cost);
            }
        }
        assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
        delete_log(w, p.close.theorem);
    });
    let (at, e, calls) = seen.expect("the replay ran");
    println!(
        "WINDOW sample {at} cost {} calls {} interrupts {}, {} entries of eg_finish",
        e.cost,
        e.calls,
        e.interrupts,
        calls.len()
    );
    assert_eq!(at, RING_REPLAYS_EXACT[1].0, "the sample");
    assert!(
        calls.is_empty(),
        "the replay lands on an open goal and runs no finish: {calls:?}"
    );
}

/// The replays' windows hold one landing: ARITY_COPY and the shape check's nodes are the terms, and `left` holds the 37
/// T-states a slice of the try flag eg_apply tests, the two engine calls and the resolve of the landing's check of the goal's
/// bytes, the busy mark's estimate at the landing and the goal's draw, not split. For a replay marked at its landing the last
/// window is the landing slice alone.
/// The three pins of a series hold the rig's status table and no Z80: the fixture's replays moved from 430,496, 7,040,623
/// and 14,357,677 by 3,198, 24,518 and 18,122, its uses from 380,776 (the median and the p99) and 609,723 by 3,198, ring's
/// replays from 981,153, 11,579,104 and 13,139,100 by 7,462, 60,762 and 69,290, and its uses from 501,145, 1,806,193 and
/// 2,434,902 by 3,198 (one more entry in the OS's symbol table for each lookup, create and delete in the window).
/// The fixture's median replay (two unknowns) moved from 428,828 to 428,881 (+53, in `left`, 42,597 to 42,650): ty_finish
/// zeroes bytes 10 and 11 of a key's frame before its first call, which tyi_key did after the finish.
/// Ring's median Use moved from 499,477 to 499,511 (+34, in `left`), as the fixture's did.
/// The worst replay (192 bytes) moved from 14,370,933 to 14,371,252 (+319, in `left`), the median ring replay from 983,749 to
/// 984,052 (+303) and the fixture's uses by 34 each (to 379,142 and 608,089). With the branch's changes to this path taken out
/// together (the finish's tests in try_facts, tyu_land, tyu_logged, te_opened, try_idle and try_draw_pending, ty_finish's
/// zeroing, and eg_dv, eg_declared and est_pair's added tests) the fixture's figures return to 14,370,933, 379,108 and 608,055.
const FIXTURE_REPLAYS: [u32; 3] = [428_881, 7_060_275, 14_371_252];
const FIXTURE_REPLAYS_EXACT: [(usize, Account); 2] = [
    (
        1,
        Account::new(381_543, 428_881, 11, 8)
            .table(3_198)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(3 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(42_650),
    ),
    (
        4,
        Account::new(14_127_473, 14_371_252, 23, 55)
            .table(18_122)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(64 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(214_542),
    ),
];
const FIXTURE_USES: [u32; 3] = [379_142, 379_142, 608_089];
const FIXTURE_USES_EXACT: [(usize, Account); 2] = [
    (
        0,
        Account::new(348_979, 379_142, 12, 8)
            .table(3_198)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::ENTER + order::DRAW)
            .moved(SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(25_600),
    ),
    (
        1,
        Account::new(565_561, 608_089, 12, 12)
            .table(3_198)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::ENTER + order::DRAW)
            .moved(6 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(37_420),
    ),
];
const RING_REPLAYS: [u32; 3] = [984_052, 11_635_000, 13_239_573];
const RING_REPLAYS_EXACT: [(usize, Account); 2] = [
    (
        43,
        // main's 966,102 is the branch's tip at 9d1e90ec, before the landing's busy mark, not a measurement of main
        Account::new(966_102, 984_052, 15, 17)
            .table(7_462)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(2 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(8_115),
    ),
    (
        155,
        // 13,203,524 with 242 interrupts before the finish. The replay runs no finish and lands on an open goal. Of
        // the 36,049 more, 31,981 are counted: the finish flag's test at the end of a condition, 1,317 times at 23;
        // eg_declared's call, 18 times at 28; the one more interrupt's handler, 1,186. 4,068 are not placed.
        Account::new(13_069_091, 13_239_573, 71, 243)
            .table(69_290)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::LAND_VIEW + order::DRAW)
            .moved(5 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(48_555 + 31_981 + 4_068),
    ),
];
const RING_USES: [u32; 3] = [499_511, 1_804_525, 2_433_234];
const RING_USES_EXACT: [(usize, Account); 2] = [
    (
        56,
        Account::new(457_408, 499_511, 12, 10)
            .table(3_198)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::ENTER + order::DRAW)
            .moved(3 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(37_322),
    ),
    (
        63,
        Account::new(2_272_175, 2_433_234, 12, 33)
            .table(3_198)
            .moved(SHORTER_COPY + BLANK_THIRD_KEY)
            .moved(order::ENTER + order::DRAW)
            .moved(41 * SHAPE_NODE)
            .moved(ARITY_COPY)
            .left(152_136),
    ),
];
