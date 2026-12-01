//! The interrupt state, speed and stack of every idle call of the checking screen.

use crate::checking_depth::*;
use crate::checking_play::*;
use crate::timer_spacing::STUB_STACK;

/// Every idle call of every scenario below with `fill` under the stack pointer: the calls made with
/// interrupts off, then the calls made with them on. Each scenario waits `lead_us` microseconds
/// after the boot before its first key goes down, which moves where the timer interrupt falls in
/// the calls that follow.
fn scenarios(fill: Fill, lead_us: u32) -> (Vec<Sample>, Vec<Sample>) {
    let (mut masked, mut live) = (Vec::new(), Vec::new());
    for (speed, mask) in [(0u8, false), (1, false), (0, true)] {
        let sink = if mask { &mut masked } else { &mut live };
        for kind in PLAYS {
            sink.extend(play(kind, speed, mask, fill, lead_us, None).1);
        }
    }
    (masked, live)
}

/// The least and greatest depth and the fewest calls of each class on the stub OS, interrupts off.
pub const STUB: [(Class, (u16, u16, usize)); 11] = [
    (Class::StepStays, (36, 36, 100)),
    (Class::StepRedraws, (36, 36, 2)),
    (Class::Chunk, (16, 16, 10)),
    (Class::EndsCrcRun, (38, 38, 2)),
    (Class::Finishing, (36, 36, 1)),
    (Class::AfterFinish, (10, 10, 1)),
    (Class::StopOn, (32, 32, 1)),
    (Class::PausedStep, (34, 34, 1)),
    (Class::PausedRead, (28, 28, 1)),
    (Class::FailedStep, (34, 34, 2)),
    (Class::Damaged, (16, 16, 1)),
];

fn assert_masked(what: &str, classes: &std::collections::BTreeMap<Class, (u16, u16, usize)>) {
    assert_eq!(
        classes.keys().copied().collect::<Vec<_>>(),
        STUB.map(|c| c.0).to_vec(),
        "{what}: the classes of call, none unclassified"
    );
    for (class, (least, most, calls)) in STUB {
        let got = classes
            .get(&class)
            .unwrap_or_else(|| panic!("{what}: no call of {class:?}"));
        assert_eq!(
            (got.0, got.1),
            (least, most),
            "{what}, {class:?}: bytes of depth"
        );
        if LEAVES.contains(&class) {
            assert_eq!(got.2, calls, "{what}, {class:?}: calls");
        } else {
            assert!(
                got.2 >= calls,
                "{what}, {class:?}: {} calls, at least {calls}",
                got.2
            );
        }
    }
}

/// Every idle call of the checking screen returns with interrupts on and the speed the shell had, at
/// 6 and at 15 MHz, for every status the job answers: more, done, a chunk, the CRC run ending, ON
/// at the idle point, CK_PAUSED, a CRC that is wrong, a table lost and a reader that fails. Run once
/// more with interrupts off at each call, each class of call writes the depths the header gives, and
/// once more with interrupts on and the depth recorded too, which an interrupt in the call deepens. The
/// runs with interrupts on land anywhere from the masked depth to it plus the handler's bytes; the top of
/// that range is reached in checking_forced.rs.
#[test]
fn every_idle_call_of_the_checking_screen_returns_with_interrupts_on_and_the_speed_it_had() {
    let [odd, inverse] = Fill::BOTH.map(|f| scenarios(f, 0));
    let every = agreed("interrupts off", &odd.0, &inverse.0);
    let live = agreed("interrupts on", &odd.1, &inverse.1);
    let deepest = every.iter().map(|s| s.depth).max().unwrap();
    println!(
        "{} idle calls, the deepest wrote {deepest} bytes",
        every.len()
    );
    let classes = by_class(&every);
    for (class, (least, most, calls)) in &classes {
        println!("{class:?}: {calls} calls, {least} to {most} bytes");
    }
    assert_masked("lead 0", &classes);
    let inside = inside_by_class(&every);
    println!("the depth at the return of checking_idle, by class: {inside:?}");
    let expected: std::collections::BTreeMap<Class, std::collections::BTreeSet<u16>> =
        STUB_INSIDE.map(|(c, v)| (c, v.into())).into();
    assert_eq!(inside, expected, "the depth at the return of checking_idle");
    assert_eq!(
        deepest, 38,
        "the deepest call is the one that ends the CRC run"
    );
    let shell: std::collections::BTreeSet<u16> =
        every.iter().map(|s| s.shell).filter(|&b| b > 0).collect();
    println!("the shell's share of the stack at checking_idle: {shell:?}");
    assert_eq!(
        shell,
        [SHELL_STACK].into(),
        "the shell's share of the depth"
    );
    let mut swept = live.clone();
    for lead in LEADS_US {
        let (off, on) = scenarios(Fill::Odd, lead);
        assert_masked(&format!("lead {lead} us"), &by_class(&off));
        assert_eq!(
            inside_by_class(&off),
            expected,
            "lead {lead} us: the depth at the return of checking_idle"
        );
        swept.extend(on);
    }
    let live_most = live_depths(&every, &swept);
    let masked = by_class(&every);
    let on = by_class(&swept);
    println!(
        "class: masked greatest, interrupts on least to greatest over {} leads",
        LEADS_US.len() + 1
    );
    for (class, most) in &live_most {
        let least_on = on[class].0;
        let (least, greatest, _) = masked[class];
        println!("{class:?}: {greatest}, {least_on} to {most}");
        assert!(
            least_on >= least,
            "{class:?}: a call with interrupts on wrote {least_on}, under the least masked {least}"
        );
        assert!(
            (greatest..=greatest + STUB_STACK).contains(most),
            "{class:?}: {most} bytes with interrupts on, masked {greatest}, the handler holds {STUB_STACK}"
        );
    }
    assert_eq!(
        live_most.len(),
        masked.len(),
        "every class was seen with interrupts on"
    );
}

/// Microseconds the scenarios wait before the first key, across the stub's timer period of 1953.
const LEADS_US: [u32; 7] = [250, 500, 750, 1000, 1250, 1500, 1750];

/// The depth of each class when checking_idle returns, before the shell acts on its answer: the
/// screen's own share, which a push around check_end at ki_leave deepens.
const STUB_INSIDE: [(Class, [u16; 1]); 11] = [
    (Class::StepStays, [36]),
    (Class::StepRedraws, [36]),
    (Class::Chunk, [16]),
    (Class::EndsCrcRun, [38]),
    (Class::Finishing, [36]),
    (Class::AfterFinish, [10]),
    (Class::StopOn, [32]),
    (Class::PausedStep, [34]),
    (Class::PausedRead, [16]),
    (Class::FailedStep, [34]),
    (Class::Damaged, [16]),
];
