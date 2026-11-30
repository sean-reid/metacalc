//! The Dist screen's routines traced one call at a time: the stack each writes on each path, counting the
//! caller's return address, whether interrupts and the speed are as they were at the call, and that the
//! stack comes back balanced. Each call is traced with interrupts masked for its length, so that no
//! handler's pushes are in the figure.

use crate::dist_corrupt::{BAD, INDEX, MakePatch, count_limit, pair_count, pair_id, symbols};
use crate::dist_lib::{self, EMPTY, SEVEN};
use crate::dist_rig::*;
use crate::shellrig::*;
use crate::theorem_depth::{Trace, kept};
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;
use std::collections::BTreeMap;

pub const SCR_STAY: u8 = 0;
pub const SCR_REDRAW: u8 = 1;
pub const SCR_PUSH: u8 = 2;
pub const SCR_POP: u8 = 3;

/// The theorem screen of `label` on the stub OS, with the keys not yet pressed.
fn on_theorem_stub(label: &str) -> Walker {
    let built = dist_lib::built();
    let n = index_of(&lib_of(built), label);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker
}

/// A key traced on `routine`, then let finish and the model told: the frame the app shows is the model's.
pub fn traced(
    walker: &mut Walker,
    routine: &str,
    scan: u8,
    key: Key,
    (speed, mask): (u8, bool),
) -> Trace {
    walker.list.run.press(scan);
    let t = walker.trace(routine, mask, speed);
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(key);
    walker.list.log.push(key);
    same_frame(
        &format!("after the traced {scan:02X}"),
        &walker.list.run.frame(),
        &walker.list.shown(),
    );
    t
}

/// A key traced on `dist_key`, and the draw that follows it traced on `dist_draw` with the reader's `refusal`
/// armed when there is one, then let finish and the model told: the frame the app shows is the model's.
pub fn traced_draw(
    walker: &mut Walker,
    scan: u8,
    key: Key,
    (speed, mask): (u8, bool),
    refusal: Option<(&str, u8)>,
) -> (Trace, Trace) {
    walker.list.run.press(scan);
    let moved = walker.trace("dist_key", mask, speed);
    assert_eq!(moved.action, SCR_REDRAW, "{scan:02X}: the key moves");
    if let Some((stub, call)) = refusal {
        walker.list.fail_at(0, stub, call, 0x6A);
    }
    let drawn = walker.trace("dist_draw", mask, speed);
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(key);
    walker.list.log.push(key);
    same_frame(
        &format!("after the traced {scan:02X}"),
        &walker.list.run.frame(),
        &walker.list.shown(),
    );
    (moved, drawn)
}

/// Opens the theorem screen of an assertion by label.
pub type Source<'a> = &'a dyn Fn(&str) -> Walker;

/// What each routine of the screen did on each path, at `speed`, with the interrupts masked for each call
/// or on at it: `on_theorem` gives the theorem screen of an assertion by label, `label` being the
/// assertion of 7 rows, `on_five` the one of dist_more's library, which has FIVE, and `on_large` the too
/// large screen of an assertion that has pairs.
pub fn figures_on(
    (on_theorem, on_five): (Source, Source),
    on_large: &dyn Fn() -> Walker,
    label: &str,
    speed: u8,
    mask: bool,
) -> BTreeMap<String, (u16, u8)> {
    let mut found = BTreeMap::new();
    let mut put = |name: &str, t: Trace| {
        let depth = kept(name, &[t], speed, mask);
        found.insert(name.to_string(), (depth, t.action));
    };
    let mut walker = on_large();
    assert_eq!(walker.var("TV_LARGE"), 1, "the too large screen");
    walker.list.run.press(F2);
    put(
        "key f2 on the too large screen",
        walker.trace("theorem_key", mask, speed),
    );
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    assert_eq!(
        walker.list.run.top_kind(),
        KIND_DIST,
        "F2 pushed the screen"
    );
    let mut walker = on_theorem(label);
    walker.list.run.press(F2);
    put(
        "key f2 on the theorem screen",
        walker.trace("theorem_key", mask, speed),
    );
    put("enter", walker.trace("dist_enter", mask, speed));
    put("draw", walker.trace("dist_draw", mask, speed));
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::F2);
    walker.list.log.push(Key::F2);
    same_frame(
        "after the traced F2",
        &walker.list.run.frame(),
        &walker.list.shown(),
    );
    assert_eq!(walker.list.run.top_kind(), KIND_DIST);
    for (name, stub) in [
        (
            "draw, a partial scroll refused at the record",
            "far_lib_record",
        ),
        ("draw, a partial scroll refused at a read", "far_lib_read"),
        ("draw, a partial scroll refused at a glyph", "far_lib_glyph"),
    ] {
        let both = (speed, mask);
        let (_, drawn) = traced_draw(&mut walker, DOWN, Key::Down, both, Some((stub, 1)));
        put(name, drawn);
        traced_draw(&mut walker, UP, Key::Up, both, None);
    }
    let both = (speed, mask);
    let (moved, drawn) = traced_draw(&mut walker, DOWN, Key::Down, both, None);
    put("key down, a move", moved);
    put("draw, a partial scroll down", drawn);
    put(
        "key down, at the end",
        traced(&mut walker, "dist_key", DOWN, Key::Down, both),
    );
    let (moved, drawn) = traced_draw(&mut walker, UP, Key::Up, both, None);
    put("key up, a move", moved);
    put("draw, a partial scroll up", drawn);
    for (name, scan, key) in [
        ("key up, at the start", UP, Key::Up),
        ("key f1", F1, Key::F1),
        ("key letter", LETTER, Key::Letter('A')),
        ("key clear", CLEAR, Key::Clear),
    ] {
        put(name, traced(&mut walker, "dist_key", scan, key, both));
    }
    for (name, stub, call) in [
        ("enter refused at the record", "far_lib_record", 1),
        ("enter refused at a read", "far_lib_read", 1),
        ("enter refused at a glyph", "far_lib_glyph", 7),
    ] {
        let mut walker = on_theorem(label);
        walker.list.fail_at(0, stub, call, 0x6A);
        walker.list.run.press(F2);
        walker.trace("theorem_key", mask, speed);
        let t = walker.trace("dist_enter", mask, speed);
        assert_eq!(t.action, 0x6A, "{name}: the reader's status");
        put(name, t);
        walker.list.run.release(F2);
        walker.list.run.run(3_000_000);
    }
    for (name, stub, call) in [
        ("draw refused at the record", "far_lib_record", 1),
        ("draw refused at the label", "far_lib_label", 1),
        ("draw refused at a read", "far_lib_read", 1),
        ("draw refused at a glyph", "far_lib_glyph", 3),
    ] {
        let mut walker = on_theorem(label);
        walker.list.run.press(F2);
        walker.trace("theorem_key", mask, speed);
        walker.trace("dist_enter", mask, speed);
        walker.list.fail_at(0, stub, call, 0x6A);
        put(name, walker.trace("dist_draw", mask, speed));
        walker.list.run.release(F2);
        walker.list.run.run(3_000_000);
        assert!(walker.list.fail_calls(0) >= u16::from(call), "{name}");
    }
    let mut walker = on_theorem(EMPTY);
    walker.list.run.press(F2);
    walker.trace("theorem_key", mask, speed);
    put(
        "enter with no pair",
        walker.trace("dist_enter", mask, speed),
    );
    put("draw with no pair", walker.trace("dist_draw", mask, speed));
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(Key::F2);
    walker.list.log.push(Key::F2);
    put(
        "key down, fewer rows than the window, 0 rows",
        traced(&mut walker, "dist_key", DOWN, Key::Down, (speed, mask)),
    );
    for (name, open, label) in [
        ("5 rows", on_five, crate::dist_more::FIVE),
        ("6 rows", on_theorem, crate::dist_lib::SIX),
    ] {
        let mut walker = open(label);
        walker.list.run.press(F2);
        walker.trace("theorem_key", mask, speed);
        walker.trace("dist_enter", mask, speed);
        walker.trace("dist_draw", mask, speed);
        walker.list.run.release(F2);
        walker.list.run.run(3_000_000);
        walker.list.ui.press(Key::F2);
        walker.list.log.push(Key::F2);
        put(
            &format!("key down, fewer rows than the window, {name}"),
            traced(&mut walker, "dist_key", DOWN, Key::Down, (speed, mask)),
        );
    }
    let cold = |run: &mut crate::checkrig::Run| {
        let at = run.shell.app.label("lr_dn");
        run.m().load_ram(at, &[0xFF, 0xFF]);
    };
    let mut walker = on_theorem(label);
    walker.list.run.press(F2);
    walker.trace("theorem_key", mask, speed);
    put(
        "enter with a cold descriptor",
        walker.trace_after("dist_enter", mask, speed, cold),
    );
    put(
        "draw with a cold descriptor",
        walker.trace_after("dist_draw", mask, speed, cold),
    );
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    let mut walker = on_theorem(label);
    walker.list.run.press(F2);
    walker.trace("theorem_key", mask, speed);
    let past = lib_of(walker.built).len() as u16;
    let t = walker.trace_after("dist_enter", mask, speed, |run| {
        let hl = run.m().regs().hl;
        run.m().load_ram(hl + 2, &past.to_le_bytes());
    });
    assert_ne!(
        t.action, 0,
        "the reader refuses an assertion past the count"
    );
    put("enter refused at a record the reader refuses", t);
    walker.list.run.release(F2);
    walker.list.run.run(3_000_000);
    let (library, n) = {
        let built = on_theorem(label).built;
        let library = built.library.clone().expect("a library");
        (library, index_of(&lib_of(built), label))
    };
    let symbols = symbols(&library);
    let id = |lib: &[u8], n: usize| pair_id(lib, n, 3, false, symbols);
    let count = |lib: &[u8], n: usize| pair_count(lib, n, count_limit(lib, n) + 1);
    let patches: [(&str, MakePatch, u8); 2] = [
        ("a pair id the reader refuses", &id, INDEX),
        ("a pair count the reader refuses", &count, BAD),
    ];
    for (what, patch, status) in patches {
        let mut walker = on_theorem(label);
        walker.list.run.press(F2);
        walker.trace("theorem_key", mask, speed);
        let patch = patch(&library, n);
        let t = walker.trace_after("dist_enter", mask, speed, |run| patch.apply(run, &library));
        assert_eq!(
            t.action, status,
            "enter refused at {what}: the reader's status"
        );
        put(&format!("enter refused at {what}"), t);
        walker.list.run.release(F2);
        walker.list.run.run(3_000_000);
        let mut walker = on_theorem(label);
        walker.list.run.press(F2);
        walker.trace("theorem_key", mask, speed);
        walker.trace("dist_enter", mask, speed);
        put(
            &format!("draw refused at {what}"),
            walker.trace_after("dist_draw", mask, speed, |run| patch.apply(run, &library)),
        );
        walker.list.run.release(F2);
        walker.list.run.run(3_000_000);
    }
    found
}

/// The figures the header gives, each as its stack depth and its answer, with interrupts masked for the call.
pub fn expected() -> BTreeMap<String, (u16, u8)> {
    [
        ("key f2 on the theorem screen", (8, SCR_PUSH)),
        ("key f2 on the too large screen", (8, SCR_PUSH)),
        ("enter", (22, 0)),
        ("draw", (26, 0)),
        ("enter with a cold descriptor", (22, 0)),
        ("draw with a cold descriptor", (26, 0)),
        ("draw, a partial scroll down", (22, 0)),
        ("draw, a partial scroll up", (22, 0)),
        ("draw, a partial scroll refused at the record", (26, 0)),
        ("draw, a partial scroll refused at a read", (26, 0)),
        ("draw, a partial scroll refused at a glyph", (26, 0)),
        ("enter refused at a record the reader refuses", (12, 5)),
        ("enter refused at a pair id the reader refuses", (22, 5)),
        ("draw refused at a pair id the reader refuses", (26, 0)),
        ("enter refused at a pair count the reader refuses", (18, 3)),
        ("draw refused at a pair count the reader refuses", (26, 0)),
        ("key down, a move", (2, SCR_REDRAW)),
        ("key down, at the end", (2, SCR_STAY)),
        (
            "key down, fewer rows than the window, 0 rows",
            (2, SCR_STAY),
        ),
        (
            "key down, fewer rows than the window, 5 rows",
            (2, SCR_STAY),
        ),
        (
            "key down, fewer rows than the window, 6 rows",
            (2, SCR_STAY),
        ),
        ("key up, a move", (2, SCR_REDRAW)),
        ("key up, at the start", (2, SCR_STAY)),
        ("key f1", (2, SCR_STAY)),
        ("key letter", (2, SCR_STAY)),
        ("key clear", (2, SCR_POP)),
        ("enter refused at the record", (10, 0x6A)),
        ("enter refused at a read", (14, 0x6A)),
        ("enter refused at a glyph", (22, 0x6A)),
        ("draw refused at the record", (26, 0)),
        ("draw refused at the label", (24, 0)),
        ("draw refused at a read", (26, 0)),
        ("draw refused at a glyph", (26, 0)),
        ("enter with no pair", (12, 0)),
        ("draw with no pair", (26, 0)),
    ]
    .map(|(name, figure)| (name.to_string(), figure))
    .into()
}

/// The most bytes an interrupt handler adds to a call it lands in: 4 on the stub OS, 10 on the reference OS,
/// whose keypad scan (pc 047D) writes 10 counting the interrupt's own return address. dist_forced.rs takes
/// that interrupt after each deepest instruction of the enter and of the draw and measures the figure plus
/// exactly this.
pub const fn handler(real: bool) -> u16 {
    if real { 10 } else { 4 }
}

/// The most bytes an interrupt handler adds to a draw run with an arrow held: 4 on the stub OS, 16 on the
/// reference OS, where the first timer's handler goes on through the OS's page call at 2B62 when the second
/// timer is not served first (dist_forced_scroll.rs forces each figure for the partial and the full draw).
pub const fn handler_held(real: bool) -> u16 {
    if real { 16 } else { 4 }
}

/// `got` against the header's figures. Masked, every depth is exact. With interrupts on at the call the
/// keys and the F2 that pushes a screen are as short as masked, which is exact. Every other path lies from
/// its masked figure to it plus the handler's most: a handler that lands at a point shallower than the
/// deepest adds its bytes below that point, so the runs sampled here fall anywhere in the range. The upper
/// end is forced, in dist_forced.rs, for SEVEN's plain enter and draw, where an interrupt after each
/// deepest instruction makes the depth the masked figure plus the handler's bytes; for every other path,
/// the refusals, the empty assertion and the cold descriptors, it is a bound that no test reaches. The
/// answers and the interrupt state are exact either way.
pub fn same_figures(got: &BTreeMap<String, (u16, u8)>, mask: bool, real: bool, what: &str) {
    let want = expected();
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>(),
        "{what}: the paths"
    );
    for (name, &(depth, answer)) in got {
        let (masked, status) = want[name];
        assert_eq!(answer, status, "{what}: {name}: the answer");
        if mask || name.starts_with("key") {
            assert_eq!(depth, masked, "{what}: {name}");
        } else {
            assert!(
                (masked..=masked + handler(real)).contains(&depth),
                "{what}: {name}: {depth} is not {masked} to {masked} and a handler"
            );
        }
    }
}

fn on_five_stub(label: &str) -> Walker {
    let built = crate::dist_more::built();
    let n = index_of(&lib_of(built), label);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker
}

fn on_large_stub() -> Walker {
    let built = crate::dist_large::built();
    let n = index_of(&lib_of(built), crate::dist_large::LARGE_SEVEN);
    let mut walker = Walker::at(built, None, 0, n);
    walker.mirrored = false;
    walker
}

/// The frames the rig checks while one walker is opened by `open`: the theorem screen's.
fn opening_frames(open: &dyn Fn() -> Walker) -> usize {
    crate::frame_rig::reset_mask_counts();
    let _walker = open();
    crate::frame_rig::thread_counts().frames
}

/// The walkers a call of `figures_on` opens on the theorem screen of SEVEN: the F2 and the keys, the three
/// refused enters, the four refused draws, the cold descriptor, the record past the count, the library's and
/// the four patched ones. It opens one more of each of EMPTY, SIX, FIVE and the too large screen.
const SEVEN_OPENINGS: usize = 1 + 3 + 4 + 1 + 1 + 1 + 4;
/// The calls of `figures_on` in the test below: masked and not, at both speeds.
const CALLS: usize = 4;

#[test]
fn the_routines_return_with_interrupts_and_speed_as_they_were_and_the_stack_balanced() {
    let seven = opening_frames(&|| on_theorem_stub(SEVEN));
    let others: usize = [crate::dist_lib::EMPTY, crate::dist_lib::SIX]
        .iter()
        .map(|label| opening_frames(&|| on_theorem_stub(label)))
        .sum::<usize>()
        + opening_frames(&|| on_five_stub(crate::dist_more::FIVE))
        + opening_frames(&on_large_stub);
    let derived = CALLS * (SEVEN_OPENINGS * seven + others);
    println!("an opening of SEVEN: {seven} frames, the other four: {others}, so {derived}");
    crate::frame_rig::reset_mask_counts();
    for mask in [true, false] {
        let mut seen = BTreeMap::new();
        for speed in [0, 1] {
            let got = figures_on(
                (&on_theorem_stub, &on_five_stub),
                &on_large_stub,
                SEVEN,
                speed,
                mask,
            );
            println!("stub, speed {speed}, masked {mask}: {got:?}");
            seen.insert(speed, got);
        }
        for speed in [0, 1] {
            same_figures(
                &seen[&speed],
                mask,
                false,
                &format!("stub, masked {mask}, speed {speed}"),
            );
        }
    }
    let all = crate::frame_rig::thread_counts();
    println!("the depth walks: {all:?}");
    assert_eq!(
        all.forced, all.frames,
        "every frame the walks checked had a forced draw"
    );
    assert_eq!(
        all.bounded, all.frames,
        "and a model pair: no refusal is armed at a frame that is checked"
    );
    assert_eq!(
        all.frames, derived,
        "the frames the walks check are the openings' and no more"
    );
    assert!(
        crate::frame_rig::mask_counts_of(KIND_DIST).is_empty(),
        "no frame of the Dist screen went through the rig: the keys are traced by hand"
    );
}
