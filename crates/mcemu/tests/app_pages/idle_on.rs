//! ON and a pending 2nd at the idle point of a screen with work pending. Times are milliseconds
//! from the start of the rig.

use crate::builds::*;
use crate::idle_keys::{begun_over, in_slice, ms, slices};
use crate::idlerig::*;
use crate::shellrig::*;
use mcemu::Machine;

fn os_name(real: bool) -> &'static str {
    if real { "reference" } else { "stub" }
}

/// ON held 600 ms from 20 ms into slice 1 of eight: the work goes on while it is down and ON
/// reaches no screen.
fn on_held_through_slices(real: bool) {
    let mut rig = in_slice(real, &slices(8, false), 1, 20_000);
    let keys = rig.shell.scr_keys();
    assert!(rig.state().in_slice, "the slice was running at the press");
    rig.m().press_key(Machine::KEY_ON);
    let pressed = rig.t;
    let mut flagged: Vec<u32> = Vec::new();
    let mut was_set = false;
    let begun = {
        let mut seen = usize::from(rig.state().logged);
        let mut at = Vec::new();
        rig.watch(600_000, |r| {
            let set = r.on_flag();
            if set && !was_set {
                flagged.push(r.t);
            }
            was_set = set;
            let logged = usize::from(r.state().logged);
            while seen < logged {
                at.push(r.t);
                seen += 1;
            }
        });
        at
    };
    println!(
        "{} OS: ON pressed {}, break flag seen set at {:?}, slices begun while it was down {:?}",
        os_name(real),
        ms(pressed),
        flagged.iter().map(|&t| ms(t)).collect::<Vec<_>>(),
        begun.iter().map(|&t| ms(t)).collect::<Vec<_>>()
    );
    assert_eq!(
        flagged.len(),
        1,
        "the OS flags the press once and the shell clears the flag at the next idle point"
    );
    assert!(
        begun.len() >= 3,
        "{}: the work went on while ON was down",
        begun.len()
    );
    assert_eq!(rig.shell.scr_keys(), keys, "ON reached no screen");
    rig.m().release_key(Machine::KEY_ON);
    let after = begun_over(&mut rig, 2_000_000);
    println!("slices begun after the release: {}", after.len());
    assert_eq!(rig.state().logged, 8, "every slice ran");
    assert_eq!(rig.shell.scr_keys(), keys, "ON reached no screen");
}

twin!(
    on_held_through_several_slices_neither_parks_the_work_nor_reaches_a_screen,
    on_the_reference_os_on_held_through_several_slices_neither_parks_the_work_nor_reaches_a_screen,
    on_held_through_slices
);

/// ON pressed for `hold` ms 20 ms into slice 1 of eight.
fn on_tap(real: bool, hold: u32) {
    let mut rig = in_slice(real, &slices(8, false), 1, 20_000);
    let keys = rig.shell.scr_keys();
    assert!(rig.state().in_slice, "the slice was running at the press");
    rig.m().press_key(Machine::KEY_ON);
    let mut flagged = None;
    rig.watch(hold * 1000, |r| {
        if flagged.is_none() && r.on_flag() {
            flagged = Some(r.t);
        }
    });
    rig.m().release_key(Machine::KEY_ON);
    let after = begun_over(&mut rig, 2_000_000);
    println!(
        "{} OS: ON tapped {hold} ms, flag set at {:?}, slices begun after the tap {}",
        os_name(real),
        flagged.map(ms),
        after.len()
    );
    assert_eq!(
        flagged.is_some(),
        hold >= 100,
        "both flag only a press held about 47 ms"
    );
    assert_eq!(rig.state().logged, 8, "every slice ran");
    assert_eq!(rig.shell.scr_keys(), keys, "ON reached no screen");
}

fn on_tapped_during_work(real: bool) {
    on_tap(real, 30);
    on_tap(real, 100);
}

twin!(
    on_tapped_during_work_neither_parks_it_nor_reaches_a_screen,
    on_the_reference_os_on_tapped_during_work_neither_parks_it_nor_reaches_a_screen,
    on_tapped_during_work
);

/// The OS's state with ON still down and with it up, for ON held while `work` is pending and
/// released after the work ends, or pressed on a screen with nothing pending. The work run takes its
/// times from the moment its wait in app_key began for good, when the OS's power down timer starts to
/// count: ON down 300 ms after it, ON up 700 ms after it. The plain shell waits from the boot; it presses ON
/// 100 ms after `plain_from` us into the rig, which is the T-state the work run's wait began at, and
/// takes its snapshots at the same 300 ms and 700 ms after `plain_from` as the work run takes its own
/// after its wait began. The work run presses ON 30 ms into its first slice and ignores `plain_from`. Returns the two
/// snapshots, the masks after the second and the microsecond the times are counted from.
fn on_state(real: bool, work: bool, plain_from: u32) -> (OsState, OsState, Vec<u8>, u32) {
    let script = if work {
        slices(4, false)
    } else {
        script(&[], &[])
    };
    let mut rig = Rig::new(real, three_stages(), Enter::Real, &script);
    let waiting_since = if work {
        rig.until("the work", 3_000_000, |r| r.state().logged == 1);
        rig.step(30_000);
        rig.m().press_key(Machine::KEY_ON);
        rig.until("the work ends", 3_000_000, |r| {
            let s = r.state();
            s.logged == 4 && !s.in_slice
        });
        rig.t
    } else {
        rig.step(plain_from + 100_000);
        rig.m().press_key(Machine::KEY_ON);
        plain_from
    };
    println!(
        "{} OS, work {work}: the snapshots are timed from {waiting_since} us ({} T-states) into the rig",
        os_name(real),
        u64::from(waiting_since) * 6
    );
    let to = |rig: &mut Rig, since: u32| {
        let now = rig.t;
        rig.step((waiting_since + since).saturating_sub(now));
    };
    to(&mut rig, 300_000);
    let down = rig.os_state();
    rig.m().release_key(Machine::KEY_ON);
    to(&mut rig, 700_000);
    let up = rig.os_state();
    let masks = (0..MASK_SAMPLES)
        .map(|_| {
            rig.step(MASK_STEP);
            rig.os_state().mask
        })
        .collect();
    (down, up, masks, waiting_since)
}

/// The OS drops a bit of the interrupt mask for a moment every 11 ms, and deeper (to 9 and 8) in bursts that repeat about
/// every 4.04 s with up to 3.1 s between two deep dips, at a phase that follows the start. The window is two periods, 8 s,
/// so it holds deep dips at any phase. The mask is read every millisecond: a dip is shorter than 5 ms, and a coarser step
/// misses it or one of its levels by the phase.
const MASK_STEP: u32 = 1_000;
const MASK_SAMPLES: usize = 8_000;
/// The fewest deep episodes (clusters of dips) an 8 s window held in the measured runs is 4.
const DEEP_EPISODES: usize = 3;
/// The ticks of the power down timer over the 400 ms between the snapshots: 38 in steady state at every phase measured,
/// 39 at the odd phase. A wait that began at the boot counted 44 where the work run, which began after 672.5 ms of work,
/// counted 38, so the plain run takes its snapshots at the work run's T-states and the two are read at
/// one phase of the OS's timers.
const TICKS: std::ops::RangeInclusive<i32> = 37..=39;

fn distinct(masks: &[u8]) -> Vec<u8> {
    let mut seen = masks.to_vec();
    seen.sort_unstable();
    seen.dedup();
    seen
}

/// The dips in a window of masks: runs of readings below `level`, counted when a reading at `level` or above comes
/// before the run and another after it, so the window holds the dip's start and its end.
fn whole_dips(masks: &[u8], level: u8) -> usize {
    let mut count = 0;
    let mut start = None;
    for (i, &m) in masks.iter().enumerate() {
        match (m < level, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                count += usize::from(s > 0);
                start = None;
            }
            _ => {}
        }
    }
    count
}

/// Where the runs of readings below `level` begin, each after a reading at `level` or above.
fn dip_starts(masks: &[u8], level: u8) -> Vec<usize> {
    (1..masks.len())
        .filter(|&i| masks[i] < level && masks[i - 1] >= level)
        .collect()
}

/// The first start of each cluster of starts less than `GAP` readings apart: a deep episode is a few dips close together.
fn episodes(starts: &[usize]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut previous = None;
    for &s in starts {
        if previous.is_none_or(|p| s - p >= GAP) {
            out.push(s);
        }
        previous = Some(s);
    }
    out
}

const GAP: usize = 150;

/// The mean readings between the first start and the last.
fn period(starts: &[usize]) -> f64 {
    assert!(starts.len() >= 2, "{} starts: no period", starts.len());
    (starts[starts.len() - 1] - starts[0]) as f64 / (starts.len() - 1) as f64
}

fn most_common(masks: &[u8]) -> u8 {
    *distinct(masks)
        .iter()
        .max_by_key(|m| masks.iter().filter(|x| x == m).count())
        .unwrap()
}

/// What differs from the state a plain wait is in, and nothing else does: while ON is still down
/// after the work, the break flag is clear (the shell cleared it at an idle point and the OS flags
/// a press once), where the plain wait holds it set until ON goes up; on the reference OS the
/// interrupt mask port also reads 15 where the plain wait reads 11. Once ON is up the two agree
/// in the mask they hold and the ones they pass through, but for the power down timer, which
/// counts from when each began to wait.
fn on_after_the_work_ends_leaves_the_os_state_of_a_plain_wait(real: bool) {
    let (work_down, work_up, work_masks, began) = on_state(real, true, 0);
    let (plain_down, plain_up, plain_masks, _) = on_state(real, false, began);
    println!("{} OS, ON down, work: {work_down:?}", os_name(real));
    println!("{} OS, ON down, none: {plain_down:?}", os_name(real));
    println!("{} OS, ON up, work: {work_up:?}", os_name(real));
    println!("{} OS, ON up, none: {plain_up:?}", os_name(real));
    let flag = crate::realos::ON_INTERRUPT;
    assert_eq!(
        plain_down.flags & flag,
        flag,
        "the plain wait holds the flag"
    );
    assert_eq!(work_down.flags & flag, 0, "the work case cleared it");
    assert_eq!(
        work_down.flags,
        plain_down.flags & !flag,
        "no other flag differs"
    );
    let (work_mask, plain_mask) = if real { (15, 11) } else { (11, 11) };
    assert_eq!(
        (work_down.mask, plain_down.mask),
        (work_mask, plain_mask),
        "the interrupt mask while ON is down"
    );
    for (work, plain, what) in [(work_down, plain_down, "down"), (work_up, plain_up, "up")] {
        assert_eq!(
            (work.scan, work.key),
            (plain.scan, plain.key),
            "{what}: key bytes"
        );
    }
    assert_eq!(
        work_up.flags, plain_up.flags,
        "ON up: the OS's flags are the same"
    );
    println!(
        "{} OS, ON up, masks over {} us: work {:?}, none {:?}",
        os_name(real),
        MASK_STEP * MASK_SAMPLES as u32,
        distinct(&work_masks),
        distinct(&plain_masks)
    );
    let dips = |masks: &[u8]| (whole_dips(masks, 15), whole_dips(masks, 11));
    let (work_dips, plain_dips) = (dips(&work_masks), dips(&plain_masks));
    println!(
        "{} OS, ON up: whole dips below 15 and below 11 in the window, work {work_dips:?}, none {plain_dips:?}",
        os_name(real)
    );
    assert_eq!(
        most_common(&work_masks),
        most_common(&plain_masks),
        "ON up: the interrupt mask"
    );
    let stated: &[u8] = if real { &[8, 9, 11, 13, 15] } else { &[11] };
    for (masks, what) in [(&work_masks, "work"), (&plain_masks, "none")] {
        assert_eq!(
            distinct(masks),
            stated,
            "ON up, {what}: the masks the OS passes through"
        );
    }
    if real {
        let reach = |masks: &[u8]| (dip_starts(masks, 15), episodes(&dip_starts(masks, 11)));
        let (shallow, deep) = reach(&plain_masks);
        let shallow_ms = period(&shallow);
        println!(
            "ON up: the shallow dips (below 15) come every {shallow_ms:.1} ms, measured on the plain wait; {} deep episodes (below 11) start at {deep:?}",
            deep.len()
        );
        let window = MASK_SAMPLES as f64;
        let counts = |masks: &[u8]| (whole_dips(masks, 15), reach(masks).1.len());
        let (work, plain) = (counts(&work_masks), counts(&plain_masks));
        println!("ON up: shallow dips and deep episodes counted, work {work:?}, none {plain:?}");
        for (counts, what) in [(work, "work"), (plain, "none")] {
            // a window holds whole dips only: up to one is lost at each end
            assert!(
                (counts.0 as f64 - window / shallow_ms).abs() <= 2.0,
                "ON up, {what}: {} shallow dips in {window} ms at one every {shallow_ms:.1} ms",
                counts.0
            );
            assert!(
                counts.1 >= DEEP_EPISODES,
                "ON up, {what}: {} deep episodes in {window} ms",
                counts.1
            );
        }
        assert!(
            work.0.abs_diff(plain.0) <= 1,
            "the shallow dips of the two runs"
        );
        assert!(
            work.1.abs_diff(plain.1) <= 1,
            "the deep episodes of the two runs"
        );
    } else {
        assert_eq!(
            (work_dips, plain_dips),
            ((0, 0), (0, 0)),
            "the stub OS's mask never dips"
        );
    }
    let ticks = |s: OsState, t: OsState| {
        let both = |o: OsState| i32::from(o.timers.1) << 8 | i32::from(o.timers.0);
        both(s) - both(t)
    };
    let (work_ticks, plain_ticks) = (ticks(work_down, work_up), ticks(plain_down, plain_up));
    println!(
        "{} OS: the power down timer ticked {work_ticks} (work) and {plain_ticks} (none) between the snapshots",
        os_name(real)
    );
    if real {
        assert!(
            [work_ticks, plain_ticks].iter().all(|t| TICKS.contains(t)),
            "the timer counted down between the two snapshots"
        );
        assert!(
            work_ticks.abs_diff(plain_ticks) <= 1,
            "the power down timers count down alike"
        );
    } else {
        assert_eq!(
            work_ticks, plain_ticks,
            "the power down timers count down alike"
        );
    }
}

twin!(
    on_after_the_work_ends_leaves_the_os_state_an_on_press_leaves_on_a_screen_with_no_work,
    on_the_reference_os_on_after_the_work_ends_leaves_the_os_state_of_a_plain_wait,
    on_after_the_work_ends_leaves_the_os_state_of_a_plain_wait
);

/// 2nd tapped so that its code is still held when slice 1 ends.
fn a_pending_2nd_parks_the_work_until_the_next_key(real: bool) {
    let mut rig = in_slice(real, &slices(8, false), 1, 0);
    let begin = rig.t;
    let keys = rig.shell.scr_keys();
    rig.until("the tap", 400_000, |r| r.t >= begin + SLICE_US - 45_000);
    rig.m().press_key(SECOND);
    rig.step(30_000);
    rig.m().release_key(SECOND);
    assert!(
        rig.state().in_slice,
        "the slice was still running at the release"
    );
    assert_ne!(rig.scan_code(), 0, "the OS holds the 2nd's code");
    rig.until("the slice ends", 400_000, |r| !r.state().in_slice);
    let logged = rig.state().logged;
    rig.step(900_000);
    println!(
        "{} OS: 2nd pending, slices begun in the next 0.9 s: {}",
        os_name(real),
        rig.state().logged - logged
    );
    assert_eq!(rig.state().logged, logged, "no slice runs");
    assert_eq!(rig.shell.scr_keys(), keys, "2nd is no key");
    rig.tap_when_taken(F4);
    rig.step(1_000);
    assert_eq!(
        rig.shell.scr_keys(),
        keys + 1,
        "the key after it reached the screen once"
    );
    let after = begun_over(&mut rig, 2_000_000);
    println!("after the key, slices begun {}", after.len());
    assert_eq!(rig.state().logged, 8, "and the work went on");
    assert_eq!(rig.shell.scr_keys(), keys + 1);
}

/// One slice, in microseconds, with the 8 ms the stub and the reference OS add to a 150 ms one.
const SLICE_US: u32 = 158_000;

twin!(
    a_pending_2nd_holds_the_work_until_the_key_after_it,
    on_the_reference_os_a_pending_2nd_holds_the_work_until_the_key_after_it,
    a_pending_2nd_parks_the_work_until_the_next_key
);
