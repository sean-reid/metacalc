//! An interrupt forced at the deepest instruction of one idle call of each class of the checking screen,
//! with the timer's interrupt pending, so that the depth with interrupts on is measured at its top: the
//! masked figure plus everything the handler writes, not the most a sampled run happened to see.
//!
//! The deepest instructions come from a trace of the stack pointer taken with interrupts on and no source
//! enabled (port 3 at 0), which shows where the code itself runs with them off. The forced run is masked
//! from the call, so that the timer's interrupt stays pending, and takes it after one of those
//! instructions by turning interrupts on for that one instruction. The code sees interrupts on all the
//! way (LD A,I reads the second flip-flop), so it takes the paths it takes live, and returns with them on.

use crate::checking_depth::*;
use crate::checking_idle::STUB;
use crate::checking_play::*;
use crate::checkrig::{Run, WAIT};
use crate::dist_forced::{Deepest, Forced, deepest_from, take_from};
use crate::timer_spacing::STUB_STACK;
use std::collections::BTreeMap;

/// A run of idle calls, replayable: stopped at the call of scr_idle of the call numbered by the argument
/// when given, else to its end.
pub type Source = dyn Fn(Option<usize>) -> (Run, Vec<Sample>);
pub type Replay<'a> = &'a Source;

/// A call of each class: the replay it is in, its number in that run, and what it returned.
pub fn first_of_each<'a>(replays: &[Replay<'a>]) -> BTreeMap<Class, (usize, usize, Sample)> {
    let mut found = BTreeMap::new();
    for (n, replay) in replays.iter().enumerate() {
        let (_, calls) = replay(None);
        for (i, s) in calls.iter().enumerate() {
            found.entry(s.class()).or_insert((n, i + 1, *s));
        }
    }
    found
}

/// The run stopped at the entry of scr_idle in its call number `k`, the call made, after an interrupt that
/// was due at the call.
fn at_entry(replay: Replay, k: usize) -> Run {
    let (mut run, before) = replay(Some(k));
    assert_eq!(before.len(), k - 1, "the run reaches call {k}");
    let entry = run.shell.app.label("scr_idle");
    let mut steps = 0;
    run.m().resume(1);
    while run.m().regs().pc != entry {
        run.m().resume(1);
        steps += 1;
        assert!(steps < 100_000, "the call of scr_idle was made");
    }
    run
}

type Shown = (Vec<Vec<u8>>, Vec<u8>, u8);

/// What the shell holds after the call: the frames, the canvas and the phase, at the next idle call when the
/// screen stays and at the return when the call left it.
fn shown(run: &mut Run, stays: bool) -> Shown {
    if stays {
        let call = run.shell.app.label("app_work") + 5;
        run.run_to_addr("the next call of scr_idle", call, WAIT);
    }
    (run.frames(), run.frame(), run.byte("CKS_PHASE"))
}

/// The call unforced and live from its entry.
fn unforced(replay: Replay, k: usize, stays: bool) -> Shown {
    let mut run = at_entry(replay, k);
    let back = run.shell.app.label("app_work") + 8;
    run.run_to_addr("the return of scr_idle", back, WAIT);
    shown(&mut run, stays)
}

/// Every deepest instruction of the call, taken once, after the clock ran on only where the timer was
/// not pending without. Each run's shell afterwards is `want`.
fn forced(
    replay: Replay,
    speed: u8,
    k: usize,
    d: &Deepest,
    want: &Shown,
    stays: bool,
) -> Vec<Forced> {
    let mut all = Vec::new();
    for &target in &d.reachable {
        let mut got = None;
        for idle in [false, true] {
            let mut run = at_entry(replay, k);
            let Some(f) = take_from(&mut run, "scr_idle", speed, d, target, idle, (true, false))
            else {
                continue;
            };
            run.m().out_port(0x20, speed);
            assert_eq!(
                &shown(&mut run, stays),
                want,
                "the shell after the forced interrupt is the unforced run's"
            );
            got = Some(f);
            break;
        }
        all.push(got.unwrap_or_else(|| {
            panic!(
                "call {k}: the timer is pending once the clock runs on after {target:06X?}, of {:06X?}",
                d.reachable
            )
        }));
    }
    all
}

/// One call of `class`, number `k` of its replay, with an interrupt forced after each of its deepest
/// instructions: asserts each adds exactly `handler` bytes to `masked`, the call answers as `sample` did, the
/// speed is `speed` and the shell afterwards is the unforced run's. Returns what each did, and how many
/// deepest instructions run with interrupts off or just after an EI.
pub fn force_class(
    replay: Replay,
    speed: u8,
    class: Class,
    (k, sample): (usize, Sample),
    (masked, handler): (u16, u16),
) -> (Vec<Forced>, usize) {
    let mut run = at_entry(replay, k);
    let d = deepest_from(&mut run, "scr_idle", speed);
    println!(
        "speed {speed}, {class:?}: call {k}, {} deepest instructions with interrupts on, {} off or after an EI, sp {:04X} to {:04X}",
        d.reachable.len(),
        d.unreachable,
        d.entry,
        d.low
    );
    assert_eq!(
        d.entry + 2 - d.low,
        masked,
        "{class:?}: the trace's depth is the masked figure"
    );
    if d.reachable.is_empty() {
        assert!(
            d.unreachable > 0,
            "{class:?}: instructions at the deepest point"
        );
        return (Vec::new(), d.unreachable);
    }
    // The run ends with a key that leaves the screen, so no idle call follows the last one.
    let goes_on = sample.stays && class != Class::AfterFinish;
    let want = unforced(replay, k, goes_on);
    let found = forced(replay, speed, k, &d, &want, goes_on);
    assert_eq!(
        found.len(),
        d.reachable.len(),
        "{class:?}: an interrupt after each"
    );
    for f in &found {
        println!(
            "   after {:06X} with sp {:04X}: depth {}, handler {} bytes lowest at {:04X}, clock run on {}",
            f.at.0, f.at.1, f.depth, f.handler, f.handler_at, f.waited
        );
        assert_eq!(f.handler, handler, "{class:?}: the handler's bytes");
        assert_eq!(
            f.depth,
            masked + handler,
            "{class:?}: the masked depth and the handler"
        );
        assert_eq!(
            (f.answer, f.carry),
            (sample.action, sample.carry),
            "{class:?}: what the call answers"
        );
        assert_eq!(f.speed, speed, "{class:?}: the speed the shell had");
        assert_eq!(f.iff2, 1, "{class:?}: interrupts on as at the call");
    }
    (found, d.unreachable)
}

/// For each class, how many deepest instructions it has and, at speed 0 and 1, the fewest of them that have
/// the timer's interrupt pending without running the clock on. Both outcomes are the same behaviour: the
/// timer ticks on a fixed grid of the clock (55,666 T-states at speed 0), so where a tick falls in a call
/// depends on every T-state run since the boot, and the rig's hooks, which cost a T-state more per
/// instruction in flash than in RAM, move it. The floors are the instructions that follow a kernel call,
/// which runs with interrupts off for longer than the grid's period, so a tick is always pending there.
const WAITS: [(Class, usize, [usize; 2]); 11] = [
    (Class::StepStays, 36, [0, 0]),
    (Class::StepRedraws, 36, [0, 0]),
    (Class::Chunk, 10, [3, 3]),
    (Class::EndsCrcRun, 1, [1, 1]),
    (Class::Finishing, 36, [0, 0]),
    (Class::AfterFinish, 21, [0, 0]),
    (Class::StopOn, 11, [0, 0]),
    (Class::PausedStep, 11, [0, 0]),
    (Class::PausedRead, 11, [11, 11]),
    (Class::FailedStep, 36, [0, 0]),
    (Class::Damaged, 10, [10, 10]),
];

/// The classes whose every deepest instruction runs with interrupts off.
const MASKED_TOP: usize = 0;

#[test]
fn an_interrupt_at_a_deepest_instruction_of_each_idle_call_adds_what_its_handler_writes() {
    let mut waits: BTreeMap<Class, [(usize, usize); 2]> = BTreeMap::new();
    let mut masked_top = Vec::new();
    for speed in [0u8, 1] {
        let replays: Vec<Box<Source>> = PLAYS
            .iter()
            .map(|&kind| {
                Box::new(move |halt| play(kind, speed, false, Fill::Odd, 0, halt)) as Box<Source>
            })
            .collect();
        let refs: Vec<Replay> = replays.iter().map(|r| r.as_ref()).collect();
        let firsts = first_of_each(&refs);
        assert_eq!(
            firsts.keys().copied().collect::<Vec<_>>(),
            STUB.map(|c| c.0).to_vec(),
            "speed {speed}: the classes of call, none unclassified"
        );
        for (class, (_, masked, _)) in STUB {
            let (n, k, sample) = firsts[&class];
            let (found, off) =
                force_class(refs[n], speed, class, (k, sample), (masked, STUB_STACK));
            if found.is_empty() {
                masked_top.push((speed, class, off));
                continue;
            }
            let waited = found.iter().filter(|f| f.waited).count();
            waits.entry(class).or_default()[usize::from(speed)] = (found.len() - waited, waited);
        }
    }
    println!("waits {waits:?}, masked top {masked_top:?}");
    assert_eq!(
        masked_top.len(),
        MASKED_TOP,
        "classes whose masked depth is their top: {masked_top:?}"
    );
    assert_eq!(
        waits.keys().copied().collect::<Vec<_>>(),
        WAITS.map(|c| c.0).to_vec(),
        "every class has deepest instructions"
    );
    for (class, total, floors) in WAITS {
        for (speed, floor) in floors.into_iter().enumerate() {
            let (pending, waited) = waits[&class][speed];
            assert_eq!(
                pending + waited,
                total,
                "{class:?} at speed {speed}: the deepest instructions"
            );
            assert!(
                pending >= floor,
                "{class:?} at speed {speed}: {pending} have the timer pending by itself, at least {floor} follow a kernel call"
            );
        }
    }
}
