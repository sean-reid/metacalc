//! The Dist screen's draws traced over a pair with a token of 127 or 128 glyph codes, which dist_ink
//! reads again through dist_token: the stack each draw writes with the long pair in the window, entered by a
//! scroll down and up, and in the fallback after a refusal there.

use crate::dist_depth::traced_draw;
use crate::dist_more::*;
use crate::dist_rig::*;
use crate::frame_rig::Mask;
use crate::shellrig::*;
use crate::theorem_depth::{Trace, kept};
use crate::theorem_rig::*;
use mcui::Key;
use std::collections::BTreeMap;

const LABELS: [&str; 4] = [
    LONG_FIRST_127,
    LONG_FIRST_128,
    LONG_SECOND_127,
    LONG_SECOND_128,
];
/// The window's first row when the long pair, on row `ABOVE`, has just entered at the bottom, and the last
/// first row the assertion has: 13 rows, six above the long pair and six below.
const BOTTOM: usize = 1;
const LAST: usize = 7;

fn on_theorem_stub(label: &str) -> Walker {
    let built = built();
    let n = index_of(&lib_of(built), label);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker
}

/// The Dist screen of `label` scrolled to first row `top` by keys, every frame checked.
pub fn at_top(on_theorem: &dyn Fn(&str) -> Walker, label: &str, top: usize) -> Walker {
    let mut walker = on_theorem(label);
    open_dist(&mut walker);
    for step in 1..=top {
        assert!(press(&mut walker, DOWN, Key::Down), "Down to {step}");
    }
    assert_eq!(model_top(&walker), top);
    walker
}

/// The glyph calls a partial draw makes entering the long pair's row: the first and second token, and for a
/// token of 128 codes or more the two again for the drawing.
fn glyph_calls(label: &str) -> u8 {
    if big(label) { 4 } else { 2 }
}

/// Whether the long pair has a token of 128 codes or more, which dist_ink reads again.
fn big(label: &str) -> bool {
    label == LONG_FIRST_128 || label == LONG_SECOND_128
}

/// What each draw of the long pair did on each path, at `speed`, as its stack depth and answer.
pub fn figures_long(
    on_theorem: &dyn Fn(&str) -> Walker,
    speed: u8,
    mask: bool,
) -> BTreeMap<String, (u16, u8)> {
    let mut found = BTreeMap::new();
    let both = (speed, mask);
    for label in LABELS {
        let mut put = |what: &str, t: Trace| {
            let depth = kept(what, &[t], speed, mask);
            found.insert(format!("{label}: {what}"), (depth, t.action));
        };
        let mut walker = at_top(on_theorem, label, 0);
        let (_, drawn) = traced_draw(&mut walker, DOWN, Key::Down, both, None);
        put("partial draw down", drawn);
        assert_eq!(model_top(&walker), BOTTOM);
        walker.list.run.run(600_000);
        walker.list.run.shell.power_down();
        let shown = walker.list.shown();
        walker.list.run.shell.expect_model(shown.clone(), shown);
        walker.list.run.press(LETTER);
        let t = walker.trace("dist_draw", mask, speed);
        walker.list.run.release(LETTER);
        walker.list.run.run(3_000_000);
        walker.list.ui.press(Key::Letter('A'));
        walker.list.log.push(Key::Letter('A'));
        let want = walker.list.shown();
        walker
            .list
            .run
            .shell
            .check_frame("the traced refresh", Some(&want), Mask::Full);
        put("full draw", t);
        for step in BOTTOM + 1..=LAST {
            assert!(press(&mut walker, DOWN, Key::Down), "Down to {step}");
        }
        let (_, drawn) = traced_draw(&mut walker, UP, Key::Up, both, None);
        put("partial draw up", drawn);
        assert_eq!(model_top(&walker), LAST - 1);
        for down in [true, false] {
            let (scan, key, top, way) = if down {
                (DOWN, Key::Down, 0, "down")
            } else {
                (UP, Key::Up, LAST, "up")
            };
            for call in 1..=glyph_calls(label) {
                let mut walker = at_top(on_theorem, label, top);
                let refusal = Some(("far_lib_glyph", call));
                let (_, drawn) = traced_draw(&mut walker, scan, key, both, refusal);
                assert!(
                    walker.list.fail_calls(0) >= u16::from(call),
                    "{label}: glyph call {call} was reached"
                );
                put(&format!("refused at glyph {call}, {way}"), drawn);
            }
        }
    }
    found
}

/// The figures the header gives for the long pair: 22 for a partial draw over a pair copied aside, 24 over a
/// pair with a token of 128 codes or more, 26 for the full draw and for the fallback after any refusal.
fn expected_long() -> BTreeMap<String, (u16, u8)> {
    let mut want = BTreeMap::new();
    for label in LABELS {
        let partial = if big(label) { 24 } else { 22 };
        want.insert(format!("{label}: full draw"), (26, 0));
        want.insert(format!("{label}: partial draw down"), (partial, 0));
        want.insert(format!("{label}: partial draw up"), (partial, 0));
        for way in ["down", "up"] {
            for call in 1..=glyph_calls(label) {
                want.insert(format!("{label}: refused at glyph {call}, {way}"), (26, 0));
            }
        }
    }
    want
}

pub fn same_long(got: &BTreeMap<String, (u16, u8)>, mask: bool, real: bool, what: &str) {
    let want = expected_long();
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>(),
        "{what}: the paths"
    );
    for (name, &(depth, answer)) in got {
        let (masked, status) = want[name];
        assert_eq!(answer, status, "{what}: {name}: the answer");
        if mask {
            assert_eq!(depth, masked, "{what}: {name}");
        } else {
            assert!(
                (masked..=masked + crate::dist_depth::handler_held(real)).contains(&depth),
                "{what}: {name}: {depth} is not {masked} to {masked} and a handler"
            );
        }
    }
}

#[test]
fn on_the_stub_a_partial_draw_over_a_long_token_is_two_bytes_deeper_and_the_others_are_as_before() {
    crate::frame_rig::reset_mask_counts();
    for mask in [true, false] {
        for speed in [0, 1] {
            let got = figures_long(&on_theorem_stub, speed, mask);
            println!("stub, speed {speed}, masked {mask}: {got:?}");
            same_long(
                &got,
                mask,
                false,
                &format!("stub, masked {mask}, speed {speed}"),
            );
        }
    }
    let all = crate::frame_rig::thread_counts();
    assert_eq!(
        all.forced, all.frames,
        "every checked frame had a forced draw"
    );
    assert_eq!(
        all.bounded, all.frames,
        "and a model pair: no refusal is armed at a checked frame"
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_a_partial_draw_over_a_long_token_is_two_bytes_deeper_and_the_others_are_as_before()
 {
    let built = built();
    let lib = lib_of(built);
    let on_theorem = |label: &str| {
        let mut list = crate::list_rig::Lister::on_rom_of(built, 0);
        list.open_on_rom();
        let mut walker = Walker::new(list, 0, built);
        walker.gap = 600_000;
        walker.mirrored = false;
        walker.goto(index_of(&lib, label));
        walker.hold_preview();
        walker.open();
        walker
    };
    crate::frame_rig::reset_mask_counts();
    for mask in [true, false] {
        for speed in [0, 1] {
            let got = figures_long(&on_theorem, speed, mask);
            println!("ROM, speed {speed}, masked {mask}: {got:?}");
            same_long(
                &got,
                mask,
                true,
                &format!("ROM, masked {mask}, speed {speed}"),
            );
        }
    }
}
