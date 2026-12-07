//! The finish's paths a wrong Z80 could take without a fixture noticing: a refusal in the recheck,
//! a restart while cut, the lower bound of a cut, the scratch a resume must rebuild, the recheck's
//! per-condition count and the cap's boundary, the start's zeroes, the setup's reader status, two
//! typecodes and a back-up over an unknown a step bound.

use crate::finish::finish_with;
use crate::finish_case::Case;
use crate::finish_fix::{MARKS, STEPS, leaf, unknowns};
use crate::finish_fx::*;
use crate::finish_probe::done_when_reached;
use crate::finish_srcs::*;
use crate::rig::*;

const RECHECK: u8 = 3;
const READER_BAD: u8 = 3;

/// EG_DONE with a pattern in the bytes past the conditions' marks, and the copy's place, the first
/// bytes of EG_TRAIL, with another that differs from it at every byte. Gives both.
fn seed_patterns(eg: &mut Eg) -> (Vec<u8>, Vec<u8>) {
    let size = k("EG_DONE_SIZE");
    let done = eg.bytes(k("EG_DONE"), size);
    let marks: Vec<u8> = (0..size)
        .map(|i| if i < 8 { done[i] } else { 0xA5 ^ (i as u8) })
        .collect();
    let trail: Vec<u8> = marks.iter().map(|&b| !b).collect();
    eg.rig.poke(eg.base + k("EG_DONE") as u16, &marks);
    eg.rig.poke(eg.base + k("EG_TRAIL") as u16, &trail);
    (marks, trail)
}

/// A theorem whose one condition is dear and was marked by the step that made it, so that the
/// search never checks it and the recheck does, with the cap of visits at 256 in the image: the
/// refusal comes in the recheck, and EG_DONE is what it was.
fn recheck_refused(f: &Fx, steps: &[(u32, &str)], binds: bool) {
    let mut case = f.ended(f.eg(WS_ABOVE), "tw", steps);
    assert_eq!(
        case.unbound > 0,
        binds,
        "the finish binds when it has unknowns"
    );
    let done = case.run(&f.mirror, 128);
    let dear = case.stepped(128, &done.after);
    assert_eq!(
        dear, 272,
        "the dearest condition's visits, over 256 and under 2,048"
    );
    for budget in [128, 1] {
        let prepare = |eg: &mut Eg| {
            patch_visit_cap(eg, 1);
            let (marks, trail) = seed_patterns(eg);
            assert!(marks.iter().zip(&trail).all(|(a, b)| a != b));
        };
        case.restore();
        prepare(&mut case.eg);
        done_when_reached(&mut case.eg, budget, "FIN_REFUSE").expect("the cap refuses");
        assert_eq!(
            case.eg.var("V_FSTATE"),
            RECHECK,
            "the refusal is the recheck's"
        );
        case.refused(budget, TOO_LARGE, binds, prepare);
    }
}

/// A refusal inside the recheck puts EG_DONE back from the copy taken at the start, for a finish
/// that bound nothing as for one that bound.
#[test]
fn a_refusal_in_the_recheck_puts_back_the_marks() {
    recheck_refused(&fx(&chain_src(1, 30, (6, 6), false)), &CHAIN_STEPS, false);
    recheck_refused(
        &fx(&chain_src(1, 30, (6, 6), true)),
        &CHAIN_OPEN_STEPS,
        true,
    );
}

/// A restart while cut: at every call of a finish at a budget of 1 the next call is made with A = 1,
/// which takes the old finish back and starts over, and ends with what the model has. `left` is the
/// unknowns the model leaves unbound, and the cuts that come with a mark in EG_DONE are counted: a
/// restart that left that mark for the new finish's copy ends with EG_DONE other than at the start,
/// which `run_with` compares in a finish that leaves an unknown unbound.
fn restarts(src: &str, theorem: &str, steps: &[(u32, &str)], left: usize) -> ([usize; 4], usize) {
    let f = fx(src);
    let mut case = f.ended(f.eg(WS_ABOVE), theorem, steps);
    assert!(case.unbound > 0, "{theorem}: the finish has unknowns");
    let whole = case.run(&f.mirror, 1).run.calls;
    case.restore();
    let start = case.eg.bytes(k("EG_DONE"), k("EG_DONE_SIZE"));
    let (mut seen, mut marked) = ([0usize; 4], 0);
    for cut in 1..whole {
        let mut state = 0;
        let mut dirty = false;
        let done = case.run_with(&f.mirror, 1, |eg, budget| {
            finish_with(eg, budget, |eg, n| {
                if n == cut {
                    state = eg.var("V_FSTATE");
                    dirty = eg.bytes(k("EG_DONE"), k("EG_DONE_SIZE")) != start;
                    1
                } else {
                    0
                }
            })
        });
        assert!(
            (1..=3).contains(&state),
            "{theorem}: cut {cut} is a cut finish"
        );
        seen[usize::from(state)] += 1;
        marked += usize::from(dirty);
        assert_eq!(done.left, left, "{theorem}: restarted after {cut} calls");
    }
    println!("{theorem}: {whole} calls, restarts by state {seen:?}, {marked} with a mark");
    (seen, marked)
}

#[test]
fn a_restart_while_cut_takes_the_old_finish_back() {
    let marks = [(0, "mk"), (1, "axv")];
    for (src, theorem, steps, floor) in [
        (MARKS, "tm", &marks[..], [10, 8, 2]),
        (BACK, "tb", &BACK_STEPS[..], [10, 12, 2]),
    ] {
        let (seen, _) = restarts(src, theorem, steps, 0);
        assert!(
            seen[1..].iter().zip(floor).all(|(&n, f)| n >= f),
            "{theorem}: {seen:?}"
        );
    }
}

/// The same on a finish that ends with both unknowns unbound, where nothing empties EG_DONE
/// after the search: the old finish's marks must be put back by the restart itself.
#[test]
fn a_restart_while_cut_on_a_finish_that_binds_nothing_leaves_the_marks_as_they_were() {
    let (seen, marked) = restarts(STUCK, "ts", &STUCK_STEPS, 2);
    assert_eq!(
        seen[3], 0,
        "no recheck follows a search that leaves unknowns"
    );
    assert!(seen[1] >= 10 && seen[2] >= 6, "{seen:?}");
    assert!(marked >= 12, "{marked} cuts came with a mark made");
}

/// Every call that answers EG_MORE counted at least the budget, which `run` asserts for each call.
/// The first call counts what the first boundary adds: a budget equal to it, or under it, cuts
/// there (with more counted than a budget under it), and one over it goes on.
#[test]
fn a_cut_counts_at_least_its_budget_and_stops_at_an_equal_one() {
    let f = fx(MARKS);
    let mut case = f.ended(f.eg(WS_ABOVE), "tm", &[(0, "mk"), (1, "axv")]);
    let first = |case: &mut Case, budget: u16| {
        let run = case.run(&f.mirror, budget).run;
        assert!(run.calls > 1, "budget {budget}: the finish is cut");
        run.each[0].1
    };
    let at_one = first(&mut case, 1);
    assert_eq!(at_one, 5, "an assign and the visits of the first condition");
    for budget in 1..=at_one {
        assert_eq!(first(&mut case, budget), at_one, "budget {budget}");
    }
    for budget in at_one + 1..=2 * at_one {
        assert!(first(&mut case, budget) > at_one, "budget {budget} goes on");
    }
}

/// V_FSP and V_FRAMES spoiled before each resume of a finish at a budget of 1, and a finish whose
/// workspace is copied to another base between two calls: the resume rebuilds both.
#[test]
fn a_resume_rebuilds_the_frames_and_survives_a_move() {
    let f = fx(MARKS);
    let mut case = f.ended(f.eg(WS_ABOVE), "tm", &[(0, "mk"), (1, "axv")]);
    let spoil = |eg: &mut Eg, _: usize| {
        let at = eg.base + k("V_FSP") as u16;
        let inside = eg.base + k("EG_FRAMES") as u16 + 80;
        eg.rig.poke(at, &inside.to_le_bytes());
        eg.rig.poke(eg.base + k("V_FRAMES") as u16, &[0x7F]);
        0
    };
    let done = case.run_with(&f.mirror, 1, |eg, b| finish_with(eg, b, spoil));
    assert!(
        done.run.calls > 20,
        "{} calls were spoiled before",
        done.run.calls
    );
    for to in [WS_BELOW, WS_ACROSS] {
        let from = case.eg.base;
        let done = case.run_with(&f.mirror, 1, |eg, b| {
            finish_with(eg, b, |eg, n| {
                if n == 7 {
                    eg.move_to(to);
                }
                0
            })
        });
        assert_eq!(done.left, 0);
        assert_eq!(case.eg.base, to, "the finish ended in the new place");
        case.eg.base = from;
    }
}

/// The recheck's sum of visits passes the cap of 256 in the image and no condition does, so the
/// recheck accepts only by counting each condition from zero.
#[test]
fn the_recheck_counts_each_condition_from_zero() {
    let f = fx(&chain_src(5, 6, (3, 3), false));
    let mut case = f.ended(f.eg(WS_ABOVE), "tw", &CHAIN_STEPS);
    let done = case.run(&f.mirror, 128);
    let dear = case.stepped(128, &done.after);
    case.run(&f.mirror, 65535);
    let total = case.eg.word(k("V_SPENT"));
    assert_eq!(
        (dear, total),
        (53, 265),
        "visits: the dearest condition, all five"
    );
    for budget in [65535, 128, 1] {
        case.restore();
        patch_visit_cap(&mut case.eg, 1);
        let (out, _) = finish_end(&mut case.eg, budget);
        assert_eq!((out.status(), out.bc), (OK, 1), "budget {budget}");
    }
}

/// A condition of exactly 256 visits is accepted under a cap of 256 in the image and one of 257 is
/// refused. The 2,048 of the engine's own cap cannot be built: a condition costs 4 visits for each
/// node of its two terms and one for each pair of their variables, a term comes from a hypothesis
/// of at most 255 symbols, and the step that made a condition ground checked it against the same
/// cap before the finish could.
#[test]
fn a_condition_at_the_cap_is_accepted_and_one_over_is_refused() {
    for (pools, visits) in [((1, 20), 256), ((1, 21), 257), ((4, 5), 256), ((3, 7), 257)] {
        let f = fx(&chain_src(1, 30, pools, false));
        let mut case = f.ended(f.eg(WS_ABOVE), "tw", &CHAIN_STEPS);
        let done = case.run(&f.mirror, 128);
        assert_eq!(case.stepped(128, &done.after), visits, "{pools:?}");
        if visits == 256 {
            case.restore();
            patch_visit_cap(&mut case.eg, 1);
            let (out, _) = finish_end(&mut case.eg, 128);
            assert_eq!((out.status(), out.bc), (OK, 1), "{pools:?}: accepted");
            assert_eq!(case.eg.var("V_FIN"), 1);
        } else {
            case.refused(128, TOO_LARGE, false, |eg| patch_visit_cap(eg, 1));
        }
    }
}

/// eg_start zeroes V_FSTATE, V_FACT and V_FIN, refused or not.
#[test]
fn a_start_zeroes_the_state_of_a_finish() {
    let f = fx(&src(0));
    for theorem in [f.mirror.number("t") as u16, 0x7FFF] {
        let mut eg = f.eg(WS_ABOVE);
        eg.rig.poke(eg.base, &vec![0x5A; k("EG_SIZE")]);
        for (name, value) in [("V_FSTATE", 3), ("V_FACT", 1), ("V_FIN", 1)] {
            eg.rig.poke(eg.base + k(name) as u16, &[value]);
        }
        let regs = eg.regs(0xA5, theorem);
        let out = eg.call("EG_START", regs);
        assert_eq!(out.status() == OK, theorem != 0x7FFF);
        let zeroes: Vec<u8> = ["V_FSTATE", "V_FACT", "V_FIN"]
            .iter()
            .map(|n| eg.var(n))
            .collect();
        assert_eq!(zeroes, [0, 0, 0], "theorem {theorem:04X}");
    }
}

/// The index entry of the first variable's symbol points past the library, so the reader's
/// lib_typecodes fails its first read.
pub fn spoil_typecodes(eg: &mut Eg) {
    let first = usize::from(eg.var("V_NCONST"));
    let at = k("LIB_INDEX") + 2 * first;
    eg.rig.poke(at as u16, &[0xFF, 0xFF]);
}

/// A reader status from the setup's typecodes: nothing is bound, EG_DONE and the session are as
/// they were, and the status is the reader's.
#[test]
fn a_reader_status_in_the_setup_of_the_tables_leaves_the_session_as_it_was() {
    let f = fx(&src(0));
    let mut case = f.ended(f.eg(WS_ABOVE), "t", &STEPS);
    assert!(case.unbound > 0, "the finish reaches its tables");
    for budget in [128, 1] {
        case.refused(budget, READER_BAD, false, spoil_typecodes);
    }
    case.refused(128, READER_BAD, false, |eg| {
        spoil_typecodes(eg);
        eg.probe_stack();
    });
    let depth = case.eg.depths.take().unwrap()["EG_FINISH"];
    assert_eq!(depth, 10, "bytes written below the stack pointer");
}

/// Two typecodes. `tc` owns ph, A and B and declares the pair A C: the class unknowns take A
/// and then, B being no fit, C, which the theorem does not own, and the wff unknown takes ph.
#[test]
fn a_finish_with_two_typecodes_gives_each_unknown_a_variable_of_its_own() {
    let f = fx(TYPES);
    assert_eq!(f.mirror.variables, ["ph", "ps", "A", "B", "C"]);
    for budget in [128, 1] {
        let mut case = f.ended(f.eg(WS_ABOVE), "tc", &TYPES_STEPS);
        assert_eq!(case.unbound, 3, "a class unknown, another and a wff one");
        let done = case.run(&f.mirror, budget);
        assert_eq!((done.assigns, done.backups, done.left), (5, 0, 0));
        let eg = &mut case.eg;
        assert_eq!((eg.var("V_NPAIR"), eg.var("V_FDUM")), (0, 1));
        let terms = unknowns(eg, 7);
        let want: Vec<Vec<u8>> = ["A", "C", "ph"].iter().map(|v| leaf(&f, v)).collect();
        assert_eq!(terms[4..], want[..], "the terms of the three unknowns");
    }
}

/// A back-up that goes over an unknown a step bound to the one the finish bound before it: the
/// finish binds unknowns 4, 5 and 7 and unknown 6 is bound to ph by a step. Unknown 7 finds no
/// variable when 5 is ps and the finish goes back to 5, then 5 takes ch and 7 takes th.
#[test]
fn a_back_up_goes_over_an_unknown_a_step_bound() {
    let f = fx(BACK);
    for budget in [128, 1] {
        let mut case = f.ended(f.eg(WS_ABOVE), "tb", &BACK_STEPS);
        let leaves = k("EG_LENS")..k("EG_LENS") + 127;
        let word = |case: &mut Case, id: usize| usize::from(case.eg.word(k("EG_UNK") + 3 * id));
        assert_eq!(case.eg.var("V_NUNK"), 8);
        for id in [4, 5, 7] {
            assert_eq!(
                word(&mut case, id),
                0,
                "unknown {id} is left for the finish"
            );
        }
        let step = word(&mut case, 6);
        assert!(
            step != 0 && !leaves.contains(&step),
            "unknown 6 is bound by a step"
        );
        case.restore();
        done_when_reached(&mut case.eg, budget, "FS_EXHAUSTED").expect("unknown 7 exhausts");
        assert_eq!(case.eg.var("V_FUNK"), 7);
        case.restore();
        done_when_reached(&mut case.eg, budget, "FS_TAKEN").expect("the finish backs up");
        assert_eq!(case.eg.var("V_FUNK"), 5, "the back-up skips unknown 6");
        assert_eq!(word(&mut case, 6), step, "and leaves it bound");
        let done = case.run(&f.mirror, budget);
        assert_eq!((done.assigns, done.backups, done.left), (13, 1, 0));
        let terms = unknowns(&mut case.eg, 8);
        let want: Vec<Vec<u8>> = ["ph", "ch", "ph", "th"]
            .iter()
            .map(|v| leaf(&f, v))
            .collect();
        let got: Vec<Vec<u8>> = [4, 5, 6, 7].iter().map(|&i| terms[i].clone()).collect();
        assert_eq!(got, want, "the terms of unknowns 4 to 7");
    }
}
