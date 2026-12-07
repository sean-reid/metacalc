//! The Tree view over a theorem's own proof as a user replays it (try_proofs_run.rs): at each goal the proof lands on, F5 opens
//! the view and every frame to the settled one is the model's; at the steps the walk rule names the cursor goes by the arrows to
//! open goals in turn, Go lands on each (the landing's frame, the engine's session and the saved proof's bytes compared with the
//! model's), the view is opened on it again, and the last Go brings the proof back to the goal the step is taken on.

use crate::shellrig::CLEAR;
use crate::sweep_rig::Sweep;
use crate::theorem_rig::*;
use crate::tree_arrows::{Kind, arrow, scan_of};
use crate::tree_rig::*;
use crate::try_proofs::*;
use crate::try_proofs_run::{Rules, run};
use crate::try_tree_go::go;
use mcui::{Key, Standing};
use std::cell::RefCell;

/// What a sweep did. Every figure counts a thing a compared frame or a compared byte covered.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Seen {
    pub theorems: usize,
    /// The goals the proofs landed on, and the views opened on them (a Go's landing is opened on again).
    pub steps: usize,
    pub views: usize,
    /// The rows in the windows of the settled frames compared (each view's and each arrow's), by what they show.
    pub rows: usize,
    pub open: usize,
    pub done: usize,
    pub partial: usize,
    /// Rows deeper than the eighth level, rows drawn as the ellipsis alone, rows whose term holds an unknown.
    pub deep: usize,
    pub ellipsis: usize,
    pub unknown_rows: usize,
    /// Arrows that moved the cursor, those that moved the first row shown, and those that moved it a page or more.
    pub arrows: usize,
    pub scrolls: usize,
    pub pages: usize,
    /// Gos taken, and landings on a goal with an unknown in its term.
    pub gos: usize,
    pub unknown_landings: usize,
    /// The rows of the biggest tree opened.
    pub biggest: usize,
    /// The rows of all the trees opened, those of them deeper than the eighth level, drawn as the ellipsis alone, and with an
    /// unknown, whether a window showed them or not.
    pub tree_rows: usize,
    pub tree_deep: usize,
    pub tree_ellipsis: usize,
    pub tree_unknown: usize,
}

/// Which landings get the walk to open goals and how many goals it visits.
pub struct Walk {
    /// The steps with `step % every == 0` and the last step of each proof are walked.
    pub every: usize,
    /// At most this many goals other than the one the step is taken on are visited: the first open row, the last, and rows
    /// between at equal spacing.
    pub goals: usize,
    /// At the walked steps with `step % tour == 0` and at the last step walked the cursor first goes by pages to the first row and then to the last, so
    /// every row of the tree is in a compared window.
    pub tour: usize,
}

/// The open rows to visit, other than `origin`: all of them when they are no more than `most`, else `most` of them at
/// equal spacing from the first to the last.
pub fn pick(open: &[usize], origin: usize, most: usize) -> Vec<usize> {
    assert!(most >= 2, "the first and the last open row");
    let others: Vec<usize> = open.iter().copied().filter(|&r| r != origin).collect();
    if others.len() <= most {
        return others;
    }
    (0..most)
        .map(|k| others[k * (others.len() - 1) / (most - 1)])
        .collect()
}

fn tally_window(w: &Walker, top: usize, seen: &mut Seen) {
    let outline = Outline::of(&w.list.ui, top);
    let shapes = w.list.ui.tree_shapes();
    assert_eq!(shapes.len(), outline.rows.len(), "a shape for each row");
    seen.biggest = seen.biggest.max(outline.rows.len());
    for at in top..top + outline.shown() {
        let (depth, standing) = outline.rows[at];
        seen.rows += 1;
        match standing {
            Standing::Open => seen.open += 1,
            Standing::Done => seen.done += 1,
            Standing::Partial => seen.partial += 1,
        }
        seen.deep += usize::from(depth > 8);
        seen.ellipsis += usize::from(shapes[at].0);
        seen.unknown_rows += usize::from(shapes[at].1);
    }
}

/// `key` taken by the app and the model, every frame compared; the cursor is on row `next` after it.
#[track_caller]
fn moved(w: &mut Walker, key: Key, next: usize, seen: &mut Seen, what: &str) {
    let moved = arrow(w, scan_of(key), key, what);
    assert_eq!(
        moved.to.0, next,
        "{what}: the arrow moved the cursor as the model's step does"
    );
    seen.arrows += 1;
    seen.scrolls += usize::from(moved.to.1 != moved.from.1);
    seen.pages += usize::from(matches!(moved.kind, Kind::Page));
    tally_window(w, moved.to.1, seen);
}

/// The cursor on `row` by the arrows, a page at a time while a page or more away, every frame compared.
#[track_caller]
pub fn walk_to(w: &mut Walker, from: usize, row: usize, seen: &mut Seen, what: &str) {
    let mut at = from;
    while at != row {
        let (key, next) = match (at < row, at.abs_diff(row) >= WINDOW) {
            (true, true) => (Key::Right, at + WINDOW),
            (true, false) => (Key::Down, at + 1),
            (false, true) => (Key::Left, at - WINDOW),
            (false, false) => (Key::Up, at - 1),
        };
        moved(w, key, next, seen, &format!("{what}: {key:?} to row {row}"));
        at = next;
    }
}

/// The view opened and counted; the settled frame is the model's.
#[track_caller]
fn view(w: &mut Walker, seen: &mut Seen, what: &str) -> Outline {
    let fill = open_tree(w, what);
    seen.views += 1;
    tally_window(w, fill.outline.top, seen);
    let shapes = w.list.ui.tree_shapes();
    seen.tree_rows += shapes.len();
    seen.tree_deep += fill.outline.rows.iter().filter(|r| r.0 > 8).count();
    let ellipsis = shapes.iter().filter(|s| s.0).count();
    if ellipsis > 0 {
        println!(
            "{what}: {ellipsis} of {} rows are the ellipsis alone",
            shapes.len()
        );
    }
    seen.tree_ellipsis += ellipsis;
    seen.tree_unknown += shapes.iter().filter(|s| s.1).count();
    fill.outline
}

/// The visit of one landing: the view opened, and when the rule says so, the walk to open goals.
pub fn visit(w: &mut Walker, plan: &Plan, step: usize, rule: &Walk, seen: &RefCell<Seen>) {
    let what = format!("{} step {step}", plan.label);
    let mut seen = seen.borrow_mut();
    seen.steps += 1;
    let outline = view(w, &mut seen, &what);
    let origin = outline.at;
    assert_eq!(
        outline.rows[origin].1,
        Standing::Open,
        "{what}: the view opens on the goal on screen"
    );
    let last = step + 1 == plan.moves.len();
    if !(step.is_multiple_of(rule.every) || last) {
        assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR draws Candidates");
        return;
    }
    let open: Vec<usize> = (0..outline.rows.len())
        .filter(|&r| outline.rows[r].1 == Standing::Open)
        .collect();
    let mut targets = pick(&open, origin, rule.goals);
    targets.push(origin);
    let mut at = origin;
    if step.is_multiple_of(rule.tour) || last {
        let end = outline.rows.len() - 1;
        for row in [0, end] {
            while at != row {
                let (key, next) = if row == 0 {
                    (Key::Left, at.saturating_sub(WINDOW))
                } else {
                    (Key::Right, (at + WINDOW).min(end))
                };
                let here = format!("{what}: {key:?} on the tour of {} rows", end + 1);
                moved(w, key, next, &mut seen, &here);
                at = next;
            }
        }
    }
    for (k, &row) in targets.iter().enumerate() {
        let here = format!("{what}: Go to row {row} of {}", outline.rows.len());
        walk_to(w, at, row, &mut seen, &here);
        go(w, plan.number, &here);
        seen.gos += 1;
        let unknown = w
            .list
            .ui
            .goal_tokens()
            .is_some_and(|t| t.iter().any(|t| t.len() > 1 && t.starts_with('?')));
        seen.unknown_landings += usize::from(unknown);
        at = row;
        if k + 1 < targets.len() {
            let again = view(w, &mut seen, &format!("{here}, the view again"));
            assert_eq!(again.at, row, "{here}: the view opens on the goal Go chose");
            assert_eq!(
                again.rows.len(),
                outline.rows.len(),
                "{here}: the same tree"
            );
        }
    }
}

/// The theorems a sweep replays: every `every`th plan of the library, the `longest` plans with the most steps, and each of `named`,
/// a named proof stopped after the step number it is given. A named theorem the library lacks is a failure.
pub struct Sample {
    pub every: usize,
    pub longest: usize,
    pub named: &'static [(&'static str, Option<usize>)],
}

pub fn sample(plans: Vec<Plan>, rule: &Sample) -> Vec<Plan> {
    for (name, _) in rule.named {
        assert!(
            plans.iter().any(|p| p.label == *name),
            "{name} is in the library"
        );
    }
    let mut by_steps: Vec<usize> = (0..plans.len()).collect();
    by_steps.sort_by_key(|&i| (std::cmp::Reverse(plans[i].moves.len()), i));
    let longest = &by_steps[..rule.longest.min(plans.len())];
    let mut out = Vec::new();
    for (i, mut plan) in plans.into_iter().enumerate() {
        let named = rule.named.iter().find(|n| n.0 == plan.label);
        if i % rule.every != 0 && named.is_none() && !longest.contains(&i) {
            continue;
        }
        if let Some((_, Some(cut))) = named {
            assert!(
                plan.moves.len() > *cut,
                "{}: the proof is past the cut",
                plan.label
            );
            plan.moves.truncate(cut + 1);
            plan.ending = Ending::Cut;
        }
        out.push(plan);
    }
    out
}

/// The sweep: the theorems of `plans` replayed with the view visited at each landing.
pub fn sweep(sweep: &Sweep, real: bool, plans: &[Plan], rule: &Walk) -> Seen {
    let seen = RefCell::new(Seen::default());
    let visit = |w: &mut Walker, plan: &Plan, step: usize| {
        crate::tree_sweep::visit(w, plan, step, rule, &seen)
    };
    let rules = Rules {
        keyed: &|t| real || t.is_multiple_of(5),
        soon: &|_| false,
        visit: Some(&visit),
        reboot_at: 40_000,
    };
    let played = run(sweep, real, plans, &rules);
    let mut seen = seen.into_inner();
    seen.theorems = played.theorems;
    seen
}
