//! The busy mark of a replay on the proving screen: the pending frame comes first with no mark, and the mark comes once
//! the estimate of the replay, 46,900 T-states for the start, 108,800 for the draw of the goal it lands on, 790 for each
//! syntax axiom of the library and 160,000 for each step, passes 200 ms, which is 1,200,000 T-states at 6 MHz. The replay's
//! last slice adds 20,992 T-states for each byte of the goal it lands on and raises the mark the same way. The routines that
//! decide are called at both sides of the line, and replays of the chain are watched through the shell. Each body runs on
//! the stub OS and, ignored, on the reference OS.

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

/// The constants of the estimate as the build has them, in units of 256 T-states: the start, the landing's draw, a syntax
/// axiom, a step and the line.
struct Constants {
    start: u64,
    landing: u64,
    byte: u64,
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
            landing: get("TY_LANDING"),
            byte: get("TY_PER_BYTE"),
            syntax: get("TY_PER_SYNTAX"),
            step: get("TY_PER_STEP"),
            line: get("TY_BUSY_LINE"),
        }
    }

    /// The estimate of a replay in units.
    fn units(&self, syntax: u64, steps: u64) -> u64 {
        self.start + self.landing + self.syntax * syntax + self.step * steps
    }

    /// The estimate of a replay whose landing goal has `bytes` bytes, in units.
    fn late(&self, syntax: u64, steps: u64, bytes: u64) -> u64 {
        self.units(syntax, steps) + self.byte * bytes
    }

    /// The estimate in T-states.
    fn estimate(&self, syntax: u64, steps: u64) -> u64 {
        256 * self.units(syntax, steps)
    }
}

/// The routine ty_late on a workspace that says `syntax` axioms, called with the log's `steps` and the goal's `bytes`.
fn late(w: &mut Walker, steps: u8, syntax: u8, bytes: u8) -> u8 {
    let (at, bytes_of) = appvar(w, "MCWORK").expect("the workspace");
    let slot = at + 2 + w.list.run.shell.app.label("V_NSYN");
    let kept = bytes_of[usize::from(w.list.run.shell.app.label("V_NSYN"))];
    w.list.run.shell.app.poke(slot, &[syntax]);
    let a = engine(
        w,
        TRY_PAGE,
        "ty_late",
        steps,
        0x1234,
        u16::from(bytes),
        at + 2,
    );
    w.list.run.shell.app.poke(slot, &[kept]);
    a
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
    assert_eq!(
        (c.start, c.landing, c.byte, c.syntax, c.step, c.line),
        (183, 425, 82, 3, 625, 4688),
        "the constants of the estimate"
    );
    let unit = 256;
    assert!(
        (LINE..LINE + unit).contains(&(c.line * unit)),
        "{} T-states",
        c.line * unit
    );
    let mut cases = vec![(0u8, 0u8), (255, 255)];
    let mut boundaries = Vec::new();
    for steps in [0u8, 6, 7, 8, 9, 255] {
        let first = (0..=255u64).find(|&s| c.units(s, u64::from(steps)) > c.line);
        if let Some(over) = first.filter(|&over| over > 0) {
            boundaries.push((steps, over));
            cases.extend([(steps, over as u8 - 1), (steps, over as u8)]);
        }
    }
    assert_eq!(
        boundaries,
        [(6, 111)],
        "the step counts whose estimate crosses the line within 255 axioms: 0 steps stay under it, 7 or more are over it at 0 axioms"
    );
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
    let mut edges = [0, 0];
    for (steps, syntax) in [(0u8, 0u8), (3, 0), (5, 0), (5, 255), (6, 0), (7, 0), (9, 0)] {
        let under = c.units(u64::from(syntax), u64::from(steps)) <= c.line;
        let first = (0..=192u64).find(|&b| c.late(u64::from(syntax), u64::from(steps), b) > c.line);
        assert_eq!(
            first == Some(0),
            !under,
            "{steps} steps, {syntax} axioms: over the line with no goal at all"
        );
        assert!(
            first.is_some(),
            "{steps} steps, {syntax} axioms: a goal of 192 bytes decides"
        );
        let Some(over) = first.filter(|&b| b > 0) else {
            continue;
        };
        for (bytes, want) in [(over - 1, REPLAYING), (over, MARKED)] {
            assert_eq!(
                late(&mut w, steps, syntax, bytes as u8),
                want,
                "{steps} steps, {syntax} axioms, {bytes} bytes: {} units against {}",
                c.late(u64::from(syntax), u64::from(steps), bytes),
                c.line
            );
            edges[usize::from(want == MARKED)] += 1;
        }
    }
    assert!(
        edges[0] >= 4 && edges[1] >= 4,
        "both sides of the line: {edges:?}"
    );
    for (steps, syntax, bytes, want) in [
        (1, 0, 0, REPLAYING),
        (255, 255, 0, MARKED),
        (255, 255, 192, MARKED),
    ] {
        assert_eq!(
            late(&mut w, steps, syntax, bytes),
            want,
            "{steps} steps, {syntax} axioms, {bytes} bytes"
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
fn syntax_axioms(real: bool) -> (u64, Constants) {
    let mut w = opened(built(), real, number("nv"));
    assert!(w.key(F4, Key::F4));
    let (_, bytes) = appvar(&mut w, "MCWORK").expect("the workspace");
    let s = bytes[usize::from(w.list.run.shell.app.label("V_NSYN"))];
    let c = Constants::of(&mut w);
    assert!(w.key(CLEAR, Key::Clear));
    (u64::from(s), c)
}

/// A replay of `steps` steps of the chain on `nv`: the phase of each frame it draws, and the bytes of the term of the goal
/// it lands on in the model, 0 for none or one past the engine's room.
fn watched(real: bool, steps: usize) -> (Vec<u8>, u64) {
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
    let bytes = w
        .list
        .ui
        .goal_term_bytes()
        .filter(|&b| b <= 192)
        .unwrap_or(0);
    assert!(w.key(CLEAR, Key::Clear));
    (phases, bytes as u64)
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
    let mut kinds = [0; 3];
    for k in 1..=line {
        let (phases, bytes) = watched(real, k as usize);
        let first = c.units(s, k) > c.line;
        let landing = !first && c.late(s, k, bytes) > c.line;
        kinds[if first { 2 } else { usize::from(landing) }] += 1;
        let want: &[u8] = if first || landing {
            &[REPLAYING, MARKED, SETTLED]
        } else {
            &[REPLAYING, SETTLED]
        };
        assert_eq!(phases, want, "{k} steps landing on {bytes} bytes");
    }
    assert!(
        kinds.iter().all(|&n| n > 0),
        "each way of the mark: {kinds:?}"
    );
    assert_eq!(
        watched(real, longest()).0,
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
