//! Try over every assertion of a library, and the steps of every theorem's own proof that close a goal by a hypothesis,
//! on the stub OS and, ignored, on the reference OS with the shipped libraries of `MC_LIBRARIES`. The first sweep opens
//! each assertion the way a user does and compares every frame with the model's; the second writes the model's saved
//! form of a proof up to such a step into the AppVar, opens it, takes the step by keys in the Hyps view and compares the
//! frames and the log's bytes with the model's. The default suite runs both on the proofs fixture.

use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use mcui::data::Lib;
use mcui::{Key, SavedProof};
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::time::Instant;

fn name_of(real: bool) -> &'static str {
    if real { "reference OS" } else { "stub OS" }
}

/// `every` over the assertions `ns` with the model's own count of each kind of assertion: the screens opened, the notices
/// given and the rows of the goals are the model's, and the kinds of `ns` are `want`.
pub fn roots(sweep: &Sweep, real: bool, ns: &[usize], want: &Kinds) {
    let start = Instant::now();
    let got = kinds(sweep, ns.iter().copied());
    assert_eq!(&got, want, "{}: the kinds of assertion", sweep.name);
    let counts = every(sweep.built, real, sweep.stage(), ns);
    println!(
        "{} roots of {} assertions from {} ({}): {counts:?}, {:?}",
        sweep.name,
        ns.len(),
        ns[0],
        name_of(real),
        start.elapsed()
    );
    let notices = want.axioms + want.large + want.syntax;
    assert_eq!(
        counts,
        Counts {
            screens: want.screens,
            notices,
            one_row: want.one_row,
            two_rows: want.two_rows,
            folded: want.folded,
        },
        "{}: from {}",
        sweep.name,
        ns[0]
    );
    assert_eq!(ns.len(), notices + want.screens);
}

/// The AppVar `name` deleted from wherever the shell waits.
pub fn delete(w: &mut Walker, name: &str) {
    let f = os_run(w, &["ts_os_find"], name, [0x1234, 0x1234, 0]);
    os_run(w, &["ts_os_delete"], name, [f.bc, f.de, f.hl]);
    assert!(appvar(w, name).is_none(), "{name} is deleted");
}

/// The saved proof up to the step in the AppVar and in the model, when the step is not the first.
pub fn plant_prefix(w: &mut Walker, c: &Close) {
    if c.step == 0 {
        return;
    }
    plant(w, &log_name(c.theorem), &c.prefix);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: c.prefix.clone(),
        })
        .unwrap_or_else(|e| {
            panic!(
                "step {} of {}: the model takes the prefix: {e:?}",
                c.step, c.theorem
            )
        });
}

/// The AppVar `name` deleted from wherever the shell waits.
pub fn delete_log(w: &mut Walker, n: usize) {
    delete(w, &log_name(n));
}

/// One step of a theorem's proof taken by Use on the proving screen of the saved proof up to it, for the app and the
/// model: the replay, the goal on screen, the Hyps view's frames, the log's bytes, and what leaving keeps.
fn take(w: &mut Walker, lib: &Lib, c: &Close) {
    let (n, name) = (c.theorem, log_name(c.theorem));
    let what = format!("{} step {} (hypothesis {})", lib.label(n), c.step, c.hyp);
    w.list.run.shell.at_rest();
    let before = variables(w);
    plant_prefix(w, c);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let label = |k: usize| lib.label(k).to_string();
    let (frames, _) = settled_phases_of(w, &want, &format!("{what}: Try"), &label);
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}");
    assert_eq!(
        frames.len() > 1,
        c.step > 0,
        "{what}: only a saved proof is replayed"
    );
    let goal = if c.step > 0 { c.prefix[11] } else { 0 };
    assert_eq!(
        w.frame()[FRAME_GOAL],
        goal,
        "{what}: the goal the step closes is on screen"
    );
    crate::try_finish::use_hyp_to_end(w, c.hyp, lib.label(n), &what);
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}");
    let (_, log) = appvar(w, &name).expect("the log");
    let steps = usize::from(u16::from_le_bytes([log[12], log[13]]));
    assert_eq!(steps, c.step + 1, "{what}: the log has the step");
    assert_eq!(
        log[16..16 + c.after.len()],
        c.after[..],
        "{what}: the log's steps are the proof's own"
    );
    same_log(w, n, &what);
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR leaves");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}");
    assert!(
        appvar(w, "MCWORK").is_none(),
        "{what}: the workspace is gone"
    );
    let (_, kept) = appvar(w, &name).expect("the log stays");
    assert_eq!(
        kept.len(),
        16 + c.after.len(),
        "{what}: the log is cut to its steps"
    );
    assert_eq!(
        Some(kept),
        model_bytes(w),
        "{what}: the kept log is the model's"
    );
    assert_eq!(variables(w).0.len(), before.0.len() + 1, "{what}");
    delete(w, &name);
    same_vars(&what, &variables(w), &before);
}

/// What taking the closes did: the steps taken, the theorems they belong to, and the steps with only closes before them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    pub steps: usize,
    pub theorems: usize,
    pub leading: usize,
}

/// Every close of a theorem numbered in `range` that `pick` takes (it is given the close's place among all), taken on
/// the app. The theorems are visited in order on one list, and the model is rebuilt from the list's keys after each, so
/// it keeps no proof but the ones the theorem's own cases restore.
pub fn closes_of(
    sweep: &Sweep,
    real: bool,
    range: Range<usize>,
    pick: &dyn Fn(usize) -> bool,
) -> Taken {
    visit(sweep, real, range, pick, &mut take)
}

/// `closes_of` with `body` run on each close from the theorem's screen, which it leaves as it found it.
pub fn visit(
    sweep: &Sweep,
    real: bool,
    range: Range<usize>,
    pick: &dyn Fn(usize) -> bool,
    body: &mut dyn FnMut(&mut Walker, &Lib, &Close),
) -> Taken {
    let start = Instant::now();
    let (all, _) = closes(sweep);
    let lib = lib_of(sweep.built);
    let mut taken = Taken {
        steps: 0,
        theorems: 0,
        leading: 0,
    };
    let mut walker: Option<Walker> = None;
    let mut index = 0;
    while index < all.len() {
        let n = all[index].theorem;
        let mut group = Vec::new();
        while index < all.len() && all[index].theorem == n {
            if range.contains(&n) && pick(index) {
                group.push(index);
            }
            index += 1;
        }
        if group.is_empty() {
            continue;
        }
        let w = match walker.as_mut() {
            None => walker.insert(opened_on(sweep.built, real, sweep.stage(), n)),
            Some(w) => {
                w.back();
                crate::theorem_rig::calculator_model(&mut w.list.ui);
                w.hold_preview();
                w.goto(n);
                w.hold_preview();
                w.open();
                w
            }
        };
        let mark = w.list.log.len();
        for &i in &group {
            let c = &all[i];
            let run = catch_unwind(AssertUnwindSafe(|| body(w, &lib, c)));
            if let Err(fault) = run {
                eprintln!(
                    "while taking step {} (hypothesis {}) of {}, theorem {n}",
                    c.step,
                    c.hyp,
                    lib.label(n)
                );
                resume_unwind(fault);
            }
            taken.steps += 1;
            taken.leading += usize::from(all[i].leading);
        }
        w.list.log.truncate(mark);
        taken.theorems += 1;
    }
    println!(
        "{} {range:?} closes ({}): {taken:?}, {:?}",
        sweep.name,
        name_of(real),
        start.elapsed()
    );
    assert!(taken.steps > 0, "steps were taken");
    taken
}

pub const fn kind(axioms: usize, large: usize, syntax: usize, rows: [usize; 4]) -> Kinds {
    Kinds {
        axioms,
        large,
        syntax,
        screens: rows[0],
        one_row: rows[1],
        two_rows: rows[2],
        folded: rows[3],
    }
}

pub const fn taken(steps: usize, theorems: usize, leading: usize) -> Taken {
    Taken {
        steps,
        theorems,
        leading,
    }
}

/// The closes of the whole library, counted by the model alone.
pub fn tally(sweep: &Sweep, want: &Tally) {
    let (all, got) = closes(sweep);
    println!("{}: {} closes, {got:?}", sweep.name, all.len());
    assert_eq!(&got, want, "{}", sweep.name);
    assert_eq!(all.len(), got.closes - got.past_log - got.in_group);
}

pub fn numbers(sweep: &Sweep, every: usize) -> Vec<usize> {
    (0..sweep.len()).step_by(every).collect()
}

#[test]
fn proofs_roots_stub() {
    let sweep = Sweep::fixture();
    roots(&sweep, false, &numbers(&sweep, 1), &PROOFS_KINDS);
}

#[test]
fn proofs_closes_stub() {
    let sweep = Sweep::fixture();
    tally(&sweep, &PROOFS_TALLY);
    assert_eq!(
        closes_of(&sweep, false, 0..sweep.len(), &|_| true),
        PROOFS_TAKEN
    );
}

#[test]
fn uses_roots_stub() {
    let sweep = Sweep::uses();
    roots(&sweep, false, &numbers(&sweep, 1), &USES_KINDS);
}

#[test]
fn uses_closes_stub() {
    let sweep = Sweep::uses();
    tally(&sweep, &USES_TALLY);
    assert_eq!(
        closes_of(&sweep, false, 0..sweep.len(), &|_| true),
        USES_TAKEN
    );
}

const PROOFS_KINDS: Kinds = kind(12, 0, 0, [62, 56, 6, 0]);
const PROOFS_TALLY: Tally = Tally {
    syntax: 0,
    driven: 61,
    undriven: 1,
    with_closes: 40,
    closes: 50,
    past_log: 0,
    in_group: 0,
    leading: 0,
    with_leading: 0,
    longest_run: 0,
    longest_run_theorem: 0,
    steps: 183,
};
const PROOFS_TAKEN: Taken = taken(50, 40, 0);
const USES_KINDS: Kinds = kind(14, 0, 0, [22, 22, 0, 0]);
const USES_TALLY: Tally = Tally {
    syntax: 0,
    driven: 20,
    undriven: 2,
    with_closes: 20,
    closes: 21,
    past_log: 0,
    in_group: 0,
    leading: 19,
    with_leading: 19,
    longest_run: 1,
    longest_run_theorem: 12,
    steps: 22,
};
const USES_TAKEN: Taken = taken(21, 20, 19);
