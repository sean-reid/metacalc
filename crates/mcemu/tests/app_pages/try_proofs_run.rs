//! A theorem's own proof taken on the calculator by the keys of a user: Try, then for each step the cursor to the row of the
//! assertion and Aply, or the Hyps view and Use. After every key the frame is the model's, after every step the log in the
//! AppVar is the model's saved form, and each goal's settled list is the model's candidates. A step whose assertion is not in
//! the list (past its 200 rows) cannot be made by keys: the proof goes on from the model's saved form with the step made,
//! restored as try_prefixes restores a prefix, and the step is counted.

use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_cursor::{key_while_filling, step_scan};
use crate::try_pending::*;
use crate::try_proofs::*;
use crate::try_screen::*;
use crate::try_sweeps::{delete_log, plant_prefix};
use crate::try_use::{FRAME_GOAL, FRAME_VIEW, appvar, log_name, same_log, use_hyp};
use crate::ui_support::same_frame;
use mcui::data::Lib;
use mcui::{Key, State};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

/// The rows under which the cursor is always moved by keys.
pub const KEYED_ROWS: usize = 12;
/// The rows a list must still have to find, beyond the keys an Aply on a found row takes, for the scan to be running at
/// the last of them.
const SPARE: usize = 3;
const CURSOR: usize = 12;

/// What a run does at each goal it lands on, given the walker, the plan and the step.
pub type Visit<'a> = dyn Fn(&mut Walker, &Plan, usize) + 'a;

/// How a run takes its steps.
pub struct Rules<'a> {
    /// Whether the cursor of the theorem at this place in the run is moved wholly by keys; elsewhere it is set through
    /// the frame's bytes for a row from `KEYED_ROWS` on.
    pub keyed: &'a dyn Fn(usize) -> bool,
    /// Whether the Aply at this place among the run's steps by Aply is taken on a row as soon as the scan has found it,
    /// the list not settled.
    pub soon: &'a dyn Fn(usize) -> bool,
    /// Run on each goal the proof lands on, once its facts are counted and before the list is settled or the step is taken; it
    /// leaves the screen on that goal's Candidates view.
    pub visit: Option<&'a Visit<'a>>,
    /// A fresh walker is made for the next theorem once the blit counter the rigs read, which is 16 bits, passes this; 0 never.
    pub reboot_at: u16,
}

/// What a run did, every figure asserted where a run is pinned.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Played {
    pub theorems: usize,
    pub by_aply: usize,
    pub by_use: usize,
    pub past_list: usize,
    /// Of the steps by Aply: those taken on a row as soon as it was found, and those whose cursor was set through the frame.
    pub soon: usize,
    /// Of the steps by Aply: those the rule asks to take mid-scan, those of them with rows enough left past the row to
    /// find, and those of them whose scan was no longer at its start at the landing or had ended before the row came.
    pub soon_asked: usize,
    pub soon_room: usize,
    pub soon_moved: usize,
    pub soon_ended: usize,
    pub set: usize,
    /// Goals the proofs land on, those whose settled list was compared with the model's, those with 200 rows, with none, and
    /// the bare unknowns and the goals drawn as the ellipsis row.
    pub goals: usize,
    pub compared: usize,
    pub capped: usize,
    pub empty: usize,
    pub unknown: usize,
    pub ellipsis: usize,
    pub finished: usize,
    pub not_valid: usize,
    /// Of the finishes: the last steps that ended in the key's own direct run, and those that went pending.
    pub direct: usize,
    pub pending: usize,
    /// The closed proofs reopened from the saved bytes of a step past the list, whose finish went pending.
    pub reopen_pending: usize,
    /// The steps the model refuses and the notice says so: the text, the theorem and the cause.
    pub refused: Vec<(String, String, String)>,
    /// A refused step whose assertion is not in the list, so no key takes it.
    pub refused_unlisted: Vec<(String, String)>,
    pub rows_over_32_hyps: usize,
    pub most_tokens: usize,
    /// The row of the list each Aply on a listed assertion took, in the order of the run. A run is pinned with these taken
    /// out.
    pub ranks: Vec<usize>,
}

struct Ctx<'a> {
    lib: &'a Lib,
    numbers: HashMap<String, usize>,
    rules: &'a Rules<'a>,
    played: Played,
    aplies: usize,
}

impl Played {
    /// The frames a last step drew: pending when the finish ran in idle slices.
    fn ended(&mut self, phases: &[u8]) {
        if phases.contains(&crate::try_finish::FINISHING) {
            self.pending += 1;
        } else {
            self.direct += 1;
        }
    }
}

type Rows = Vec<(String, usize, Option<char>)>;

/// The app's candidate list as label and goals left.
pub fn app_rows(w: &mut Walker, lib: &Lib) -> Vec<(String, usize)> {
    let (_, work) = appvar(w, "MCWORK").expect("the workspace");
    let b = w.list.run.shell.app.label("EG_SIZE") as usize;
    let list = b + w.list.run.shell.app.label("CB_LIST") as usize;
    (0..usize::from(work[b + 2]))
        .map(|i| {
            let at = list + 3 * i;
            let n = usize::from(work[at]) | usize::from(work[at + 1]) << 8;
            (lib.label(n).to_string(), usize::from(work[at + 2]))
        })
        .collect()
}

/// Opens each plan's theorem on one list and plays it, the model told every key.
pub fn run(sweep: &Sweep, real: bool, plans: &[Plan], rules: &Rules) -> Played {
    let lib = lib_of(sweep.built);
    let numbers = (0..lib.len())
        .map(|n| (lib.label(n).to_string(), n))
        .collect();
    let mut ctx = Ctx {
        lib: &lib,
        numbers,
        rules,
        played: Played::default(),
        aplies: 0,
    };
    let mut walker: Option<Walker> = None;
    for (t, plan) in plans.iter().enumerate() {
        if walker
            .as_mut()
            .is_some_and(|w| rules.reboot_at > 0 && w.list.run.blits() > rules.reboot_at)
        {
            walker = None;
        }
        let w = match walker.as_mut() {
            None => walker.insert(crate::try_marked::opened_checked(
                sweep.built,
                real,
                sweep.stage(),
                plan.number,
            )),
            Some(w) => {
                w.back();
                calculator_model(&mut w.list.ui);
                w.hold_preview();
                w.goto(plan.number);
                w.hold_preview();
                w.open();
                w
            }
        };
        let mark = w.list.log.len();
        let before = variables(w);
        let keyed = (rules.keyed)(t);
        let played = catch_unwind(AssertUnwindSafe(|| play(w, &mut ctx, plan, keyed)));
        if let Err(fault) = played {
            eprintln!("while playing {}, theorem {}", plan.label, plan.number);
            resume_unwind(fault);
        }
        w.list.log.truncate(mark);
        same_vars(&plan.label, &variables(w), &before);
        ctx.played.theorems += 1;
    }
    ctx.played
}

fn labels(lib: &Lib) -> impl Fn(usize) -> String + '_ {
    |n| lib.label(n).to_string()
}

/// The statistics of the goal the screen has landed on, and the model's rows for it.
fn landed(w: &mut Walker, ctx: &mut Ctx, here: &str, goal: u8) -> Rows {
    w.list.run.shell.at_rest();
    assert_eq!(
        live_frame(w)[FRAME_GOAL],
        goal,
        "{here}: the goal on screen"
    );
    let rows = w.list.ui.candidates();
    let tokens = w.list.ui.goal_tokens().expect("a goal");
    let bytes = w.list.ui.goal_term_bytes().expect("a goal");
    let tlen = w.var16("TY_TLEN");
    let t = &mut ctx.played;
    let bare = tokens.len() == 2 && tokens[1].len() > 1 && tokens[1].starts_with('?');
    t.goals += 1;
    t.ellipsis += usize::from(tlen == 0);
    if tlen != 0 {
        assert_eq!(tlen, bytes, "{here}: the engine's term and the model's");
    }
    t.unknown += usize::from(bare);
    t.empty += usize::from(rows.is_empty() && !bare);
    t.capped += usize::from(rows.len() == 200);
    t.most_tokens = t.most_tokens.max(tokens.len());
    t.rows_over_32_hyps += rows
        .iter()
        .filter(|r| ctx.lib.statement(ctx.numbers[&r.0]).hyps.len() > 32)
        .count();
    rows
}

/// The scan followed to its end and the list it holds compared with the model's rows.
fn settle_list(w: &mut Walker, ctx: &mut Ctx, here: &str, rows: &Rows) {
    follow_scan(&mut w.list, here);
    w.list.run.shell.at_rest();
    let want: Vec<(String, usize)> = rows.iter().map(|r| (r.0.clone(), r.1)).collect();
    assert_eq!(
        app_rows(w, ctx.lib),
        want,
        "{here}: the list is the model's"
    );
    assert!(rows.iter().all(|r| r.2.is_none()), "{here}: no mark");
    ctx.played.compared += 1;
}

/// The Candidates view's cursor and first shown in the live frame.
fn at_of(w: &mut Walker) -> (usize, usize) {
    let f = live_frame(w);
    (usize::from(f[CURSOR]), usize::from(5 - f[9]))
}

/// The row the model highlights, and its label.
fn model_row(w: &Walker) -> (usize, Option<String>) {
    match w.list.ui.state() {
        State::Proving {
            selected,
            candidate,
            ..
        } => (selected, candidate),
        other => panic!("the model is on {other:?}"),
    }
}

/// The key that takes the cursor from `at` toward `row`, a page when it is a page or more away.
fn toward(at: usize, page: usize, row: usize) -> (u8, Key) {
    assert!(at < row, "the cursor goes down");
    if row >= at + page {
        (RIGHT, Key::Right)
    } else {
        (DOWN, Key::Down)
    }
}

/// The keys that take the cursor from where it is to `row`.
fn keys_to(w: &mut Walker, row: usize) -> usize {
    let (mut at, page) = at_of(w);
    let mut keys = 1;
    while at < row {
        at = if row >= at + page { at + page } else { at + 1 };
        keys += 1;
    }
    keys
}

/// The cursor on `row` by keys, every frame the model's.
fn cursor_to(w: &mut Walker, row: usize, label: &str, here: &str) {
    for keys in 0.. {
        let (at, page) = at_of(w);
        if at == row {
            break;
        }
        assert!(keys <= 200, "{here}: the cursor does not reach row {row}");
        let (scan, key) = toward(at, page, row);
        assert!(w.key(scan, key), "{here}: the cursor moves");
    }
    assert_eq!(at_of(w).0, row, "{here}: the cursor");
    assert_eq!(
        model_row(w),
        (row, Some(label.to_string())),
        "{here}: the model's row"
    );
}

/// Aply with the cursor set through the frame's bytes to `row`: the screen still shows the cursor on the first row, so the
/// model takes its keys once the app has taken Aply and the frame it draws is compared with the model's after them.
fn aply_set(
    w: &mut Walker,
    row: usize,
    label: &str,
    here: &str,
    ends: Option<&str>,
) -> Option<Vec<u8>> {
    let (_, page) = at_of(w);
    let list = &mut w.list;
    let (before, depth, blits) = (list.shown(), list.ui.depth(), list.run.blits());
    let frame = list.run.shell.app.label("SCR_STACK") + 16 * (list.run.depth() as u16 - 1);
    list.run.shell.at_rest();
    let top = (row + 1).saturating_sub(page);
    list.run
        .shell
        .app
        .poke(frame + CURSOR as u16, &[row as u8, top as u8]);
    tap(list, ENTER);
    for _ in 0..row {
        list.ui.press(Key::Down);
        list.log.push(Key::Down);
    }
    let (at, shown) = match list.ui.state() {
        State::Proving {
            selected,
            candidate,
            ..
        } => (selected, candidate),
        other => panic!("the model is on {other:?}"),
    };
    assert_eq!(
        (at, shown),
        (row, Some(label.to_string())),
        "{here}: the model's row"
    );
    list.ui.press(Key::Enter);
    list.log.push(Key::Enter);
    let want = list.shown();
    assert_ne!(want, before, "{here}: Aply draws");
    if let Some(title) = ends {
        return Some(crate::try_finish::to_settled(list, &want, title, here));
    }
    list.run.shell.expect_model(before, want.clone());
    let drawn = list.run.next_blit();
    same_frame(&format!("{here}: after Aply"), &drawn, &want);
    for _ in 0..200 {
        if list.run.blits() > blits {
            break;
        }
        list.run.run(2_000);
    }
    list.run.run(2_000);
    assert_eq!(list.run.blits(), blits + 1, "{here}: the blits");
    assert_eq!(list.run.depth(), list.ui.depth(), "{here}: depth");
    assert_eq!(list.ui.depth(), depth, "{here}: the screen");
    None
}

/// The log in the AppVar is the model's saved form and the driver's, and the goal on screen is the next.
fn took(w: &mut Walker, plan: &Plan, mv: &Move, here: &str) {
    same_log(w, plan.number, here);
    let (_, log) = appvar(w, &log_name(plan.number)).expect("the log");
    assert_eq!(
        log[..mv.after.len()],
        mv.after[..],
        "{here}: the log is the driver's saved form"
    );
    let f = live_frame(w);
    let goal = if mv.after[11] == 0xFE {
        0xFF
    } else {
        mv.after[11]
    };
    assert_eq!(f[FRAME_GOAL], goal, "{here}: the next goal");
    assert_eq!(f[FRAME_VIEW], 0, "{here}: the Candidates view");
    assert_eq!(f[CURSOR..CURSOR + 2], [0, 0], "{here}: the cursor");
}

/// Aply on `row` as soon as the scan has found it: the model is told the rows found at each key. When the scan has ended
/// by then the keys are the settled ones. Returns whether the scan was still filling at the Aply.
fn aply_soon(w: &mut Walker, ctx: &mut Ctx, row: usize, here: &str, ends: Option<&str>) -> bool {
    if scan_state(&mut w.list) != Some((0, false, false)) {
        ctx.played.soon_moved += 1;
        return false;
    }
    let mut now = (0u8, false);
    let mut done = false;
    while !done && usize::from(now.0) <= row {
        let (found, ended, mark) = step_scan(w, now);
        (now, done) = ((found, mark), ended);
    }
    if done {
        ctx.played.soon_ended += 1;
        return false;
    }
    for keys in 0.. {
        let (at, page) = at_of(w);
        if at == row {
            break;
        }
        assert!(keys <= 200, "{here}: the cursor does not reach row {row}");
        let (scan, key) = toward(at, page, row);
        let (drew, _, _) = key_while_filling(w, &mut now, scan, key);
        assert!(drew, "{here}: the cursor moves");
    }
    if let Some(title) = ends {
        let list = &mut w.list;
        crate::theorem_rig::tap(list, ENTER);
        list.ui.set_filling(None);
        list.ui.press(Key::Enter);
        list.log.push(Key::Enter);
        let want = list.shown();
        let phases = crate::try_finish::to_settled(list, &want, title, here);
        ctx.played.ended(&phases);
        return true;
    }
    let (drew, _, _) = key_while_filling(w, &mut now, ENTER, Key::Enter);
    assert!(drew, "{here}: Aply draws");
    true
}

/// CLEAR, the saved proof planted as the driver has it after the step, and Try on it.
fn restore(w: &mut Walker, ctx: &mut Ctx, plan: &Plan, i: usize, here: &str) {
    let n = plan.number;
    assert!(w.key(CLEAR, Key::Clear), "{here}: CLEAR leaves");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{here}");
    if appvar(w, &log_name(n)).is_some() {
        delete_log(w, n);
    }
    let close = Close {
        theorem: n,
        step: i + 1,
        hyp: 0,
        prefix: plan.moves[i].after.clone(),
        after: Vec::new(),
        leading: false,
    };
    plant_prefix(w, &close);
    w.list.run.shell.at_rest();
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    let closed = plan.moves[i].after[11] == 0xFE;
    let phases = reopened(
        w,
        (&want, &plan.label, closed),
        ctx.lib,
        &format!("{here}: Try on the saved proof"),
    );
    ctx.played.reopen_pending += usize::from(phases.contains(&crate::try_finish::FINISHING));
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{here}");
    let goal = plan.moves[i].after[11];
    assert_eq!(
        live_frame(w)[FRAME_GOAL],
        if goal == 0xFE { 0xFF } else { goal },
        "{here}"
    );
}

/// The frames of a reopen to the settled one. A closed proof (header FEh) finishes after its replay, and a long finish goes
/// pending, which the scan of a goal's candidates does not follow.
pub fn reopened(
    w: &mut Walker,
    (want, label, closed): (&[u8], &str, bool),
    lib: &Lib,
    what: &str,
) -> Vec<u8> {
    if closed {
        return crate::try_finish::to_settled(&mut w.list, want, label, what);
    }
    settled_phases_of(w, want, what, &labels(lib)).1
}

fn play(w: &mut Walker, ctx: &mut Ctx, plan: &Plan, keyed: bool) {
    let what = plan.label.as_str();
    assert!(w.key(F4, Key::F4), "{what}: Try draws");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}");
    for (i, mv) in plan.moves.iter().enumerate() {
        let here = format!("{what} step {i}");
        let ends = (i + 1 == plan.moves.len()
            && matches!(plan.ending, Ending::Finished | Ending::NotValid))
        .then_some(plan.label.as_str());
        let rows = landed(w, ctx, &here, mv.goal);
        if let Some(visit) = ctx.rules.visit {
            visit(w, plan, i);
        }
        match &mv.what {
            Do::Use(hyp) => {
                settle_list(w, ctx, &here, &rows);
                match ends {
                    Some(title) => {
                        let phases = crate::try_finish::use_hyp_to_end(w, *hyp, title, &here);
                        ctx.played.ended(&phases);
                    }
                    None => use_hyp(w, *hyp, ENTER, Key::Enter),
                }
                ctx.played.by_use += 1;
                took(w, plan, mv, &here);
            }
            Do::Aply(label) => {
                let at = rows.iter().position(|r| &r.0 == label);
                let Some(row) = at else {
                    settle_list(w, ctx, &here, &rows);
                    restore(w, ctx, plan, i, &here);
                    ctx.played.past_list += 1;
                    continue;
                };
                ctx.played.ranks.push(row);
                let asked = (ctx.rules.soon)(ctx.aplies);
                let soon = asked && rows.len() > row + keys_to(w, row) + SPARE;
                ctx.aplies += 1;
                ctx.played.soon_asked += usize::from(asked);
                ctx.played.soon_room += usize::from(soon);
                let filling = soon && aply_soon(w, ctx, row, &here, ends);
                if !filling {
                    settle_list(w, ctx, &here, &rows);
                    let by_keys = keyed || row < KEYED_ROWS;
                    if by_keys {
                        cursor_to(w, row, label, &here);
                        match ends {
                            Some(title) => {
                                let phases = crate::try_finish::finish_key(
                                    w,
                                    ENTER,
                                    Key::Enter,
                                    title,
                                    &here,
                                );
                                ctx.played.ended(&phases);
                            }
                            None => assert!(w.key(ENTER, Key::Enter), "{here}: Aply draws"),
                        }
                    } else {
                        if let Some(phases) = aply_set(w, row, label, &here, ends) {
                            ctx.played.ended(&phases);
                        }
                    }
                    ctx.played.set += usize::from(!by_keys);
                }
                ctx.played.soon += usize::from(filling);
                ctx.played.by_aply += 1;
                took(w, plan, mv, &here);
            }
        }
    }
    let here = format!("{what}: the end");
    match &plan.ending {
        Ending::Cut => {}
        Ending::Finished | Ending::NotValid => {
            let f = live_frame(w);
            assert_eq!(f[FRAME_GOAL], 0xFF, "{here}: no goal is open");
            let finished = matches!(
                w.list.ui.state(),
                State::Proving {
                    finished: true,
                    goal: None,
                    ..
                }
            );
            assert!(finished, "{here}: the finish ends the proof");
            ctx.played.finished += 1;
        }
        Ending::Refused {
            text,
            why,
            tried,
            goal,
        } => refuse(w, ctx, plan, (text, why, tried, *goal), &here),
    }
    assert!(w.key(CLEAR, Key::Clear), "{here}: CLEAR leaves");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{here}");
    assert!(
        appvar(w, "MCWORK").is_none(),
        "{here}: the workspace is gone"
    );
    if appvar(w, &log_name(plan.number)).is_some() {
        delete_log(w, plan.number);
    }
}

/// The step the model refuses, taken: the notice is the model's with the text, and CLEAR brings the screen back.
fn refuse(
    w: &mut Walker,
    ctx: &mut Ctx,
    plan: &Plan,
    (text, why, tried, goal): (&str, &str, &Do, u8),
    here: &str,
) {
    let rows = landed(w, ctx, here, goal);
    settle_list(w, ctx, here, &rows);
    let title = match tried {
        Do::Aply(label) => {
            let at = if text == NOT_KNOWN {
                Some(0)
            } else {
                rows.iter().position(|r| &r.0 == label)
            };
            let Some(row) = at else {
                ctx.played
                    .refused_unlisted
                    .push((plan.label.clone(), why.to_string()));
                return;
            };
            if text != NOT_KNOWN {
                cursor_to(w, row, label, here);
            }
            assert!(w.key(ENTER, Key::Enter), "{here}: the notice is drawn");
            "Apply"
        }
        Do::Use(hyp) => {
            use_hyp(w, *hyp, ENTER, Key::Enter);
            "Use"
        }
    };
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE, "{here}");
    same_frame(here, &w.list.run.frame(), &model::notice(title, text));
    assert!(w.key(CLEAR, Key::Clear), "{here}: CLEAR draws the screen");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{here}");
    ctx.played
        .refused
        .push((text.to_string(), plan.label.clone(), why.to_string()));
}
