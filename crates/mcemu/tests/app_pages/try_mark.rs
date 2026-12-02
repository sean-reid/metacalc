//! The busy mark of a replay on the proving screen: the pending frame comes first with no mark, and the mark comes only
//! once the estimate of the replay, 46,900 T-states for the start, 790 for each syntax axiom of the library and 120,000
//! for each step, passes 200 ms, which is 1,200,000 T-states at 6 MHz. The routine that decides is called at both sides
//! of the line, and a replay a step under the line and one a step over it are watched through the shell. Each body runs
//! on the stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use crate::ui_support::same_frame;
use mcui::Key;

const LINE: u64 = 1_200_000;

/// The design's estimate of a replay in T-states.
fn estimate(syntax: u64, steps: u64) -> u64 {
    46_900 + 790 * syntax + 120_000 * steps
}

/// The routine ty_phase on a workspace that says `syntax` axioms, called with the log's `steps`.
fn phase(w: &mut Walker, steps: u8, syntax: u8) -> u8 {
    let (at, bytes) = appvar(w, "MCWORK").expect("the workspace");
    let slot = at + 2 + w.list.run.shell.app.label("V_NSYN");
    let kept = bytes[usize::from(w.list.run.shell.app.label("V_NSYN"))];
    w.list.run.shell.app.poke(slot, &[syntax]);
    let a = engine(w, "ty_phase", steps, 0x1234, 0x1234, at + 2);
    w.list.run.shell.app.poke(slot, &[kept]);
    a
}

fn the_estimate_is_compared_with_the_line_exactly(real: bool) {
    let mut w = opened(built(), real, number("one"));
    assert!(w.key(F4, Key::F4), "a fresh theorem opens");
    w.list.run.shell.at_rest();
    let unit = 256;
    let line = u64::from(w.list.run.shell.app.label("TY_BUSY_LINE"));
    assert!(
        (LINE..LINE + unit).contains(&(line * unit)),
        "{} T-states",
        line * unit
    );
    for (steps, syntax, marked) in [
        (0u8, 0u8, false),
        (8, 251, false),
        (8, 252, true),
        (9, 94, false),
        (9, 95, true),
        (255, 255, true),
    ] {
        let units = 183 + 3 * u64::from(syntax) + 469 * u64::from(steps);
        assert_eq!(
            units > line,
            marked,
            "{steps} steps, {syntax} axioms: {units} units"
        );
        let want = if marked { MARKED } else { REPLAYING };
        assert_eq!(
            phase(&mut w, steps, syntax),
            want,
            "{steps} steps, {syntax} axioms"
        );
    }
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
fn line_exact_stub() {
    the_estimate_is_compared_with_the_line_exactly(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn line_exact_real() {
    the_estimate_is_compared_with_the_line_exactly(true);
}

/// The syntax axioms the workspace of `nv` counts, which the library fixes.
fn syntax_axioms(real: bool) -> u64 {
    let mut w = opened(built(), real, number("nv"));
    assert!(w.key(F4, Key::F4));
    let (_, bytes) = appvar(&mut w, "MCWORK").expect("the workspace");
    let s = bytes[usize::from(w.list.run.shell.app.label("V_NSYN"))];
    assert!(w.key(CLEAR, Key::Clear));
    u64::from(s)
}

/// A replay of `steps` steps of the chain on `nv`: the phase of each frame it draws.
fn watched(real: bool, steps: usize) -> Vec<u8> {
    let (mut w, n, _) = kept(real, "nv", steps as u8, &chain(steps));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let (frames, phases) = settled_phases(&mut w, &want, &format!("{steps} steps"));
    assert_eq!(frames.len(), phases.len());
    if steps > 0 {
        let blank = pending_frame(n, false);
        assert_ne!(
            blank,
            pending_frame(n, true),
            "the mark changes the pending frame"
        );
        same_frame(
            "the pending frame comes first, with no mark",
            &frames[0],
            &blank,
        );
    }
    assert!(w.key(CLEAR, Key::Clear));
    phases
}

fn the_mark_comes_one_step_over_the_line_and_not_one_under(real: bool) {
    let s = syntax_axioms(real);
    let line = (1..=longest() as u64)
        .find(|&k| estimate(s, k) > LINE)
        .expect("a log long enough");
    println!(
        "{s} syntax axioms: {} T-states at {} steps, {} at {line}",
        estimate(s, line - 1),
        line - 1,
        estimate(s, line)
    );
    assert!(
        line > 2,
        "a step under the line is a replay of several steps"
    );
    assert!(estimate(s, line - 1) <= LINE && estimate(s, line) > LINE);
    assert_eq!(watched(real, 1), [REPLAYING, SETTLED], "one step");
    assert_eq!(
        watched(real, line as usize - 1),
        [REPLAYING, SETTLED],
        "one step under"
    );
    assert_eq!(
        watched(real, line as usize),
        [REPLAYING, MARKED, SETTLED],
        "one step over"
    );
    assert_eq!(
        watched(real, longest()),
        [REPLAYING, MARKED, SETTLED],
        "the longest"
    );
}

#[test]
fn mark_line_stub() {
    the_mark_comes_one_step_over_the_line_and_not_one_under(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn mark_line_real() {
    the_mark_comes_one_step_over_the_line_and_not_one_under(true);
}
