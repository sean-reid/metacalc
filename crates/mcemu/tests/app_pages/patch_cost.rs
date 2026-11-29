//! What the instructions that clear scr_patch cost on the stub OS, one instruction at a time, and the
//! loop's whole trip for a key no screen answers: the clock read as the machine reaches each address.

use crate::app::*;
use crate::builds::*;
use crate::realos::BASE;
use crate::shell_cost::spinning;
use mcemu::Reached;

/// The clock each address in `at` is reached at, in order, less the first's.
fn clocks(app: &mut App, at: &[u16]) -> Vec<u32> {
    let mut out = Vec::new();
    for &addr in at {
        assert_eq!(
            app.m.run_to(BASE, addr, 5_000_000),
            Reached::Target,
            "{addr:04X}"
        );
        out.push(app.m.clock());
    }
    let first = out[0];
    out.iter().map(|c| c.wrapping_sub(first)).collect()
}

/// The T-states of one trip of the loop for a key no screen answers, from one visit of `app_keyed` to the
/// next, which is the same every trip.
fn trip(app: &mut App) -> u32 {
    let keyed = app.label("app_keyed");
    let c = clocks(app, &[keyed, keyed, keyed]);
    assert_eq!(c[1], c[2] - c[1], "a trip takes the same every time");
    c[1]
}

const TRIP: u32 = 3_129;

/// `ld c,id`, `ld hl,scr_patch` and `ld (hl),0` at the start of scr_key and of scr_idle, and `ld hl,scr_patch`,
/// `bit 0,d` and the taken `jr z,app_kept` after scr_key in the shell, as the stub's clock counts them.
const KEY_STEPS: [u32; 3] = [8, 11, 12];
const SHELL_STEPS: [u32; 3] = [11, 10, 13];

#[test]
fn the_instructions_that_clear_the_flag_and_the_trip_that_runs_them_cost_this_on_the_stub() {
    let mut app = spinning(plain());
    let (key, idle, kept) = (
        app.label("scr_key"),
        app.label("scr_idle"),
        app.label("app_kept"),
    );
    let at = [
        key,
        key + 2,
        key + 5,
        key + 7,
        kept - 9,
        kept - 6,
        kept - 4,
        kept,
        idle,
        idle + 2,
        idle + 5,
        idle + 7,
    ];
    let c = clocks(&mut app, &at);
    let steps: Vec<u32> = c.windows(2).map(|w| w[1] - w[0]).collect();
    println!("clock at each address: {c:?}");
    assert_eq!(steps[0..3], KEY_STEPS, "scr_key: ld c, ld hl, ld (hl),0");
    assert_eq!(
        steps[4..7],
        SHELL_STEPS,
        "the shell: ld hl, bit, jr z taken"
    );
    assert_eq!(steps[8..11], KEY_STEPS, "scr_idle: ld c, ld hl, ld (hl),0");
    let t = trip(&mut app);
    println!("one trip of the loop for a key no screen answers: {t} T-states");
    assert_eq!(t, TRIP);
}
