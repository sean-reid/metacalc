//! What a whole check costs the user: Run on a stage of the shipped libraries from the Libraries
//! screen to its last frame, on the stub OS with the OS's wait states, the clock read at the key and
//! at the finished frame. The kernel calls inside it cross to the kernel page.

use crate::app::*;
use crate::checking_real::{launched, run_stage};
use crate::checkrig::*;
use crate::shellrig::*;

/// T-states the app may take to reach its next frame.
const FRAME_LIMIT: u32 = 50_000_000;
/// The least and the most T-states a whole check of prop and of ring may take, about 2 percent
/// either side of what the four page app measures (158,582,691 and 970,757,383).
const BOUNDS: [(&str, usize, u32, u32); 2] = [
    ("prop", 0, 155_400_000, 161_800_000),
    ("ring", 2, 951_300_000, 990_000_000),
];

fn whole_check(row: usize) -> (u32, u16, usize) {
    let built = shipped_staged();
    let end = built.stages[row].end;
    let mut run = Run::boot(built, None);
    for _ in 0..row {
        run.tap(DOWN);
    }
    let start = run.m().clock();
    run.m().press_key(F2);
    for _ in 0..20_000 {
        run.run_to("far_ui_blit", FRAME_LIMIT);
        run.m().resume(1);
        let table = run
            .m()
            .read_var(crate::table::VAR)
            .map(|var| values_of(&var.data));
        if table.is_some_and(|v| v[..end].iter().all(|&x| x != 0)) {
            let cost = run.m().clock().wrapping_sub(start);
            run.m().release_key(F2);
            return (cost, run.verifies(), end);
        }
    }
    panic!("the check never finished");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn a_whole_check_of_prop_and_of_ring_costs_what_the_ceilings_say() {
    for (name, row, floor, ceiling) in BOUNDS {
        let (cost, verifies, end) = whole_check(row);
        println!(
            "{name}: a whole check takes {cost} T-states, {verifies} kernel verifies, {end} assertions"
        );
        assert_eq!(
            usize::from(verifies),
            end,
            "{name}: the check verifies each assertion of the stage once"
        );
        assert!(cost >= floor, "{name}: {cost} T-states, under {floor}");
        assert!(cost <= ceiling, "{name}: {cost} T-states, over {ceiling}");
    }
}

/// A whole check of stage `row` from the APPS menu on the reference OS, from the Libraries screen
/// with the cursor on the stage to the frame that shows every assertion checked, polled every
/// half millisecond: the T-states, the kernel verifies and the stage's assertions.
fn whole_check_on_the_rom(row: usize) -> (u32, u16, usize) {
    let built = shipped_staged();
    let end = built.stages[row].end;
    let mut run = launched(built, row, &[]);
    let start = run.m().clock();
    let timing = run_stage(&mut run, end);
    let cost = run.m().clock().wrapping_sub(start);
    assert_eq!(
        timing.values,
        expected_values(built, &host_verdicts(built.library.as_ref().unwrap()), end),
        "the marks are the host's"
    );
    (cost, run.verifies(), end)
}

/// The least and the most T-states a whole check of prop and of ring may take on the reference
/// OS, about 2 percent either side of what the four page app measures (160,829,253 and
/// 978,394,049).
const ROM_BOUNDS: [(&str, usize, u32, u32); 2] = [
    ("prop", 0, 157_600_000, 164_000_000),
    ("ring", 2, 958_800_000, 997_900_000),
];

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn a_whole_check_of_prop_and_of_ring_costs_what_the_pins_say_on_the_reference_os() {
    for (name, row, floor, ceiling) in ROM_BOUNDS {
        let (cost, verifies, end) = whole_check_on_the_rom(row);
        println!(
            "{name} on the reference OS: {cost} T-states, {verifies} kernel verifies, {end} assertions"
        );
        assert_eq!(
            usize::from(verifies),
            end,
            "{name}: each assertion verified once"
        );
        assert!(cost >= floor, "{name}: {cost} T-states, under {floor}");
        assert!(cost <= ceiling, "{name}: {cost} T-states, over {ceiling}");
    }
}
