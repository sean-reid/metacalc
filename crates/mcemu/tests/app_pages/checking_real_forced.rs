//! An interrupt forced at the deepest instruction of one idle call of each class of the checking screen on the
//! reference OS, as checking_forced.rs does on the stub: each adds the keypad scan's 10 bytes to the masked
//! depth, ignored in the default run.

use crate::checking_depth::{Class, Fill};
use crate::checking_forced::{Replay, first_of_each, force_class};
use crate::checking_real_cost::{prop_run, stop_run};
use crate::checkrig::without_kernel_hooks;
use crate::timer_spacing::REFERENCE_STACK;

/// The masked depth of each class on the reference OS.
const MASKED: [(Class, u16); 8] = [
    (Class::StepStays, 50),
    (Class::StepRedraws, 50),
    (Class::Chunk, 14),
    (Class::EndsCrcRun, 52),
    (Class::Finishing, 50),
    (Class::AfterFinish, 10),
    (Class::StopOn, 40),
    (Class::PausedRead, 40),
];

/// How many deepest instructions of each class have the timer's interrupt pending without running the clock on,
/// and how many only after it.
const WAITS: [(Class, (usize, usize)); 8] = [
    (Class::StepStays, (8, 0)),
    (Class::StepRedraws, (8, 0)),
    (Class::Chunk, (3, 11)),
    (Class::EndsCrcRun, (7, 0)),
    (Class::Finishing, (8, 0)),
    (Class::AfterFinish, (0, 21)),
    (Class::StopOn, (8, 0)),
    (Class::PausedRead, (8, 0)),
];

/// With no counter or hook in the kernel's entries, so that every deepest instruction is the app's.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_an_interrupt_at_a_deepest_instruction_of_each_idle_call_adds_the_keypad_scans_10_bytes()
 {
    without_kernel_hooks(forced_interrupts);
}

fn forced_interrupts() {
    let prop = |halt: Option<usize>| prop_run(false, Fill::Odd, 0, halt.or(Some(usize::MAX)));
    let on = |halt: Option<usize>| stop_run(false, false, Fill::Odd, 0, halt.or(Some(usize::MAX)));
    let paused =
        |halt: Option<usize>| stop_run(true, false, Fill::Odd, 0, halt.or(Some(usize::MAX)));
    let replays: [Replay; 3] = [&prop, &on, &paused];
    let firsts = first_of_each(&replays);
    assert_eq!(
        firsts.keys().copied().collect::<Vec<_>>(),
        MASKED.map(|c| c.0).to_vec(),
        "the classes of call, none unclassified"
    );
    let mut waits = std::collections::BTreeMap::new();
    for (class, masked) in MASKED {
        let (n, k, sample) = firsts[&class];
        let (found, off) = force_class(
            replays[n],
            0,
            class,
            (k, sample),
            (masked, REFERENCE_STACK),
            false,
        );
        println!(
            "{class:?}: {} forced, {off} deepest off or after an EI",
            found.len()
        );
        assert!(
            !found.is_empty(),
            "{class:?}: a deepest instruction takes an interrupt"
        );
        for f in &found {
            assert_eq!(f.handler_at, 0x047D, "{class:?}: the keypad scan");
        }
        let waited = found.iter().filter(|f| f.waited).count();
        waits.insert(class, (found.len() - waited, waited));
    }
    println!("waits {waits:?}");
    assert_eq!(
        waits,
        WAITS.into_iter().collect(),
        "the deepest instructions with the timer pending by itself and after the clock ran on"
    );
}
