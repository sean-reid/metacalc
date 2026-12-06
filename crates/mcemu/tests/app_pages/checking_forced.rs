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
use crate::checkrig::{Run, WAIT, without_kernel_hooks};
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

/// T-states left before timer 1's next tick when an aligned run enters scr_idle, to within the 12 T-states
/// of the `jr` that `align` spins in: an entry lands in the 4,988 to 5,000 before the tick.
const AHEAD: u32 = 5_000;

/// Timer 1's ticks as `align` saw them, and the clock when it handed the call over.
pub struct Ticks {
    pub first: u32,
    pub second: u32,
    pub third: u32,
    pub entered: u32,
}

impl Ticks {
    /// The period from the second tick to the third.
    pub fn period(&self) -> u32 {
        self.third.wrapping_sub(self.second)
    }

    /// T-states from the handed-over entry to the tick after the third.
    pub fn ahead(&self) -> u32 {
        self.third
            .wrapping_add(self.period())
            .wrapping_sub(self.entered)
    }

    /// Asserts the entry is at the phase `align` sets.
    #[track_caller]
    pub fn assert_phase(&self) {
        assert!(
            (AHEAD - 12..=AHEAD).contains(&self.ahead()),
            "the entry is {} T-states before a tick, not within one JR of {AHEAD}",
            self.ahead()
        );
    }
}

/// Brings the machine to a fixed phase of timer 1's ticks: masked, in a JR to itself in erased flash, it
/// lets three ticks pass, the first of which may be a flag that was already set, and runs on until `AHEAD`
/// T-states are left before the tick after the third, with the pending flag clear. The registers and the
/// two bytes of the loop are put back.
fn align(run: &mut Run) -> Ticks {
    let kept = run.m().regs();
    let spin = run
        .m()
        .read_flash(0, 0, 0x4000)
        .windows(2)
        .position(|w| w == [0xFF, 0xFF])
        .expect("two erased bytes in the first page");
    run.m().load_flash(0, spin, &[0x18, 0xFE]);
    let mut looping = kept;
    looping.pc = spin as u16;
    looping.iff1 = 0;
    run.m().set_regs(&looping);
    let mask = run.m().in_port(3);
    let next_tick = |run: &mut Run| {
        for _ in 0..100_000 {
            run.m().resume(1);
            if run.m().in_port(4) & 2 != 0 {
                let at = run.m().clock();
                run.m().out_port(3, mask & !2);
                run.m().out_port(3, mask);
                return at;
            }
        }
        panic!("no tick of timer 1 in 100,000 instructions");
    };
    let first = next_tick(run);
    let second = next_tick(run);
    let third = next_tick(run);
    let period = third.wrapping_sub(second);
    assert!(period > 2 * AHEAD, "timer 1's period is {period} T-states");
    while run.m().clock().wrapping_sub(third) < period - AHEAD {
        run.m().resume(1);
    }
    assert_eq!(run.m().in_port(4) & 2, 0, "no tick yet");
    run.m().load_flash(0, spin, &[0xFF, 0xFF]);
    run.m().set_regs(&kept);
    Ticks {
        first,
        second,
        third,
        entered: run.m().clock(),
    }
}

/// The run stopped at the entry of scr_idle in its call number `k`, the call made, after an interrupt that
/// was due at the call, brought to the fixed phase of timer 1 when `aligned`.
fn at_entry(replay: Replay, k: usize, aligned: bool) -> (Run, Option<Ticks>) {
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
    let ticks = aligned.then(|| align(&mut run));
    (run, ticks)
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
fn unforced(replay: Replay, k: usize, aligned: bool, stays: bool) -> Shown {
    let (mut run, ticks) = at_entry(replay, k, aligned);
    if let Some(t) = ticks {
        println!(
            "   ticks {} {} {}, period {} (from the first {}), entered {} T-states before the next",
            t.first,
            t.second,
            t.third,
            t.period(),
            t.second.wrapping_sub(t.first),
            t.ahead()
        );
        t.assert_phase();
    }
    let back = run.shell.app.label("app_work") + 8;
    run.run_to_addr("the return of scr_idle", back, WAIT);
    shown(&mut run, stays)
}

/// Every deepest instruction of the call, taken once, after the clock ran on only where the timer was
/// not pending without. Each run's shell afterwards is `want`.
fn forced(
    replay: Replay,
    speed: u8,
    (k, aligned): (usize, bool),
    d: &Deepest,
    want: &Shown,
    stays: bool,
) -> Vec<Forced> {
    let mut all = Vec::new();
    for &target in &d.reachable {
        let mut got = None;
        for idle in [false, true] {
            let (mut run, ticks) = at_entry(replay, k, aligned);
            assert_eq!(ticks.is_some(), aligned, "the entry is aligned when asked");
            if let Some(t) = ticks {
                t.assert_phase();
            }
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
/// speed is `speed` and the shell afterwards is the unforced run's. With `aligned` the call is entered at
/// the fixed phase of timer 1 that `align` sets, else at the phase the replay left. Returns what each did,
/// and how many deepest instructions run with interrupts off or just after an EI.
pub fn force_class(
    replay: Replay,
    speed: u8,
    class: Class,
    (k, sample): (usize, Sample),
    (masked, handler): (u16, u16),
    aligned: bool,
) -> (Vec<Forced>, usize) {
    let (mut run, _) = at_entry(replay, k, false);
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
    let want = unforced(replay, k, aligned, goes_on);
    let found = forced(replay, speed, (k, aligned), &d, &want, goes_on);
    assert_eq!(
        found.len(),
        d.reachable.len(),
        "{class:?}: an interrupt after each"
    );
    for f in &found {
        println!(
            "   after {:06X} with sp {:04X}: depth {}, handler {} bytes lowest at {:04X}, {} T-states into the call, clock run on {}",
            f.at.0, f.at.1, f.depth, f.handler, f.handler_at, f.offset, f.waited
        );
        if aligned {
            assert!(
                f.offset > AHEAD,
                "{class:?}: the tick is {AHEAD} T-states into the call, a deepest instruction at {}",
                f.offset
            );
        }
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

/// For each class at speed 0 and 1, how many of its deepest instructions have the timer's interrupt pending
/// without running the clock on, and how many only after it. The classes with none that need the clock run
/// on are entered at the phase `align` sets, `AHEAD` T-states before a tick, so that the call's own ticks
/// decide the count and not what ran before it; the others are entered where the replay left the timer. At speed 1
/// StepRedraws is entered with the timer pending (main's replay left it with none pending): the fixture library carries
/// the candidate order section, so the replay reads other bytes before the call and reaches it at another phase.
const WAITS: [(Class, [(usize, usize); 2]); 11] = [
    (Class::StepStays, [(0, 36), (0, 36)]),
    (Class::StepRedraws, [(36, 0), (36, 0)]),
    (Class::Chunk, [(3, 11), (3, 11)]),
    (Class::EndsCrcRun, [(1, 0), (1, 0)]),
    (Class::Finishing, [(36, 0), (36, 0)]),
    (Class::AfterFinish, [(0, 21), (0, 21)]),
    (Class::StopOn, [(0, 36), (0, 36)]),
    (Class::PausedStep, [(0, 36), (0, 36)]),
    (Class::PausedRead, [(11, 0), (11, 0)]),
    (Class::FailedStep, [(0, 36), (0, 36)]),
    (Class::Damaged, [(14, 0), (14, 0)]),
];

/// The classes whose every deepest instruction runs with interrupts off.
const MASKED_TOP: usize = 0;

/// With no counter or hook in the kernel's entries, so that every deepest instruction is the app's.
#[test]
fn an_interrupt_at_a_deepest_instruction_of_each_idle_call_adds_what_its_handler_writes() {
    without_kernel_hooks(forced_interrupts);
}

/// The replays above pass `usize::MAX` for no halt, which skips play's end-of-play assertions; the
/// only use idle_calls_to makes of a halt is to stop at the call it numbers, so the samples are those
/// of a run with none.
#[test]
fn the_sentinel_the_forced_replays_pass_for_no_halt_samples_what_none_samples() {
    for kind in [Play::Full, Play::Paused, Play::OnAtIdle] {
        let (_, none) = play(kind, 0, false, Fill::Odd, 0, None);
        let (_, sentinel) = play(kind, 0, false, Fill::Odd, 0, Some(usize::MAX));
        assert!(none.len() > 3, "{kind:?}: {} calls", none.len());
        assert_eq!(none, sentinel, "{kind:?}");
    }
}

fn forced_interrupts() {
    let mut waits: BTreeMap<Class, [(usize, usize); 2]> = BTreeMap::new();
    let mut masked_top = Vec::new();
    for speed in [0u8, 1] {
        let replays: Vec<Box<Source>> = PLAYS
            .iter()
            .map(|&kind| {
                Box::new(move |halt: Option<usize>| {
                    play(kind, speed, false, Fill::Odd, 0, halt.or(Some(usize::MAX)))
                }) as Box<Source>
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
            let aligned = WAITS
                .iter()
                .any(|w| w.0 == class && w.1[usize::from(speed)].1 == 0);
            let (found, off) = force_class(
                refs[n],
                speed,
                class,
                (k, sample),
                (masked, STUB_STACK),
                aligned,
            );
            if speed == 0 && class == Class::Finishing {
                assert!(
                    aligned,
                    "the class entered both ways is aligned in the table"
                );
                let (unaligned, _) = force_class(
                    refs[n],
                    speed,
                    class,
                    (k, sample),
                    (masked, STUB_STACK),
                    false,
                );
                assert!(
                    !unaligned.is_empty(),
                    "{class:?}: the unaligned run took some"
                );
                assert_eq!(
                    unaligned.len(),
                    found.len(),
                    "{class:?}: the deepest instructions taken, entered with the timer due at the call"
                );
                for (u, a) in unaligned.iter().zip(&found) {
                    assert_eq!(
                        (u.at, u.depth, u.handler, u.handler_at),
                        (a.at, a.depth, a.handler, a.handler_at),
                        "{class:?}: the place, depth and handler's writes, entered with the timer due"
                    );
                }
            }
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
        waits,
        WAITS.into_iter().collect::<BTreeMap<_, _>>(),
        "the deepest instructions with the timer pending by itself and after the clock ran on"
    );
}
