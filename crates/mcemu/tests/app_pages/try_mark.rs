//! The busy mark of a replay on the proving screen: the pending frame comes first with no mark, and the mark comes only
//! once the estimate of the replay, 46,900 T-states for the start, 790 for each syntax axiom of the library and 160,000
//! for each step, passes 200 ms, which is 1,200,000 T-states at 6 MHz. The routine that decides is called at both sides
//! of the line, and a replay a step under the line and one a step over it are watched through the shell. Each body runs
//! on the stub OS and, ignored, on the reference OS.

use crate::app::TRY_PAGE;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use crate::ui_support::same_frame;
use mcui::Key;

const LINE: u64 = 1_200_000;

/// The constants of the estimate as the build has them, in units of 256 T-states: the start, a syntax axiom, a step and
/// the line.
struct Constants {
    start: u64,
    syntax: u64,
    step: u64,
    line: u64,
}

impl Constants {
    fn of(w: &mut Walker) -> Constants {
        let app = &w.list.run.shell.app;
        let get = |name: &str| u64::from(app.label(name));
        Constants {
            start: get("TY_START"),
            syntax: get("TY_PER_SYNTAX"),
            step: get("TY_PER_STEP"),
            line: get("TY_BUSY_LINE"),
        }
    }

    /// The estimate of a replay in units.
    fn units(&self, syntax: u64, steps: u64) -> u64 {
        self.start + self.syntax * syntax + self.step * steps
    }

    /// The estimate in T-states.
    fn estimate(&self, syntax: u64, steps: u64) -> u64 {
        256 * self.units(syntax, steps)
    }
}

/// The routine ty_phase on a workspace that says `syntax` axioms, called with the log's `steps`.
fn phase(w: &mut Walker, steps: u8, syntax: u8) -> u8 {
    let (at, bytes) = appvar(w, "MCWORK").expect("the workspace");
    let slot = at + 2 + w.list.run.shell.app.label("V_NSYN");
    let kept = bytes[usize::from(w.list.run.shell.app.label("V_NSYN"))];
    w.list.run.shell.app.poke(slot, &[syntax]);
    let a = engine(w, TRY_PAGE, "ty_phase", steps, 0x1234, 0x1234, at + 2);
    w.list.run.shell.app.poke(slot, &[kept]);
    a
}

fn the_estimate_is_compared_with_the_line_exactly(real: bool) {
    let mut w = opened(built(), real, number("one"));
    assert!(w.key(F4, Key::F4), "a fresh theorem opens");
    w.list.run.shell.at_rest();
    let c = Constants::of(&mut w);
    let unit = 256;
    assert!(
        (LINE..LINE + unit).contains(&(c.line * unit)),
        "{} T-states",
        c.line * unit
    );
    let mut cases = vec![(0u8, 0u8), (255, 255)];
    let mut boundaries = 0;
    for steps in [0u8, 6, 7, 8, 9, 255] {
        let first = (0..=255u64).find(|&s| c.units(s, u64::from(steps)) > c.line);
        if let Some(over) = first.filter(|&over| over > 0) {
            boundaries += 1;
            cases.extend([(steps, over as u8 - 1), (steps, over as u8)]);
        }
    }
    assert!(boundaries >= 2, "{boundaries} step counts have a boundary");
    let mut marks = [0, 0];
    for (steps, syntax) in cases {
        let units = c.units(u64::from(syntax), u64::from(steps));
        let marked = units > c.line;
        marks[usize::from(marked)] += 1;
        let want = if marked { MARKED } else { REPLAYING };
        assert_eq!(
            phase(&mut w, steps, syntax),
            want,
            "{steps} steps, {syntax} axioms: {units} units against {}",
            c.line
        );
    }
    assert!(
        marks[0] >= 2 && marks[1] >= 2,
        "both sides of the line: {marks:?}"
    );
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
fn syntax_axioms(real: bool) -> (u64, Constants) {
    let mut w = opened(built(), real, number("nv"));
    assert!(w.key(F4, Key::F4));
    let (_, bytes) = appvar(&mut w, "MCWORK").expect("the workspace");
    let s = bytes[usize::from(w.list.run.shell.app.label("V_NSYN"))];
    let c = Constants::of(&mut w);
    assert!(w.key(CLEAR, Key::Clear));
    (u64::from(s), c)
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

/// The fewest steps of the chain whose replay passes the line, with the constants of the build.
pub fn line_steps(real: bool) -> usize {
    let (s, c) = syntax_axioms(real);
    (1..=longest() as u64)
        .find(|&k| c.units(s, k) > c.line)
        .expect("a log long enough") as usize
}

fn the_mark_comes_one_step_over_the_line_and_not_one_under(real: bool) {
    let (s, c) = syntax_axioms(real);
    let line = line_steps(real) as u64;
    println!(
        "{s} syntax axioms: {} T-states at {} steps, {} at {line}",
        c.estimate(s, line - 1),
        line - 1,
        c.estimate(s, line)
    );
    assert!(
        line > 2,
        "a step under the line is a replay of several steps"
    );
    assert!(c.units(s, line - 1) <= c.line && c.units(s, line) > c.line);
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
