//! The proving screen's Hyps view and the keys that push a notice, through the shell: every frame against
//! the host model with its candidate search off. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::app::*;
use crate::handled::{ACCEPTANCE, Handled, run_counting};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::*;
use crate::ui_support::same_frame;
use mcui::Key;
use mcui::canvas::{TEXT_WIDTH, text_width};
use mcui::fold::fit_one;

/// What one far call to the engine adds to a window: the crossing, measured with the site's load of IX gone.
pub const CROSSING: u32 = 248;

/// What lib_shape's room check adds to a draw for each syntax node of a goal it builds.
pub const SHAPE_NODE: i32 = 109;

/// What the view check of the shared arrow routines adds to a move of the Hyps cursor inside the page.
pub const VIEW_CHECK: i32 = 146;

/// What the full draw of the Candidates and Hyps views spends less than main's: the draw copies 5 fewer bytes of constant strings
/// at 24 T-states a byte, and the third key has no label to draw.
pub const SHORTER_COPY: i32 = -120;
pub const BLANK_THIRD_KEY: i32 = -4_746;

/// What the Tree view's changes to the Try screen's key dispatch (screen_try_key.inc), the draw and try_part change in a window of
/// the Candidates and Hyps views against the figure main (28721098) measured, in T-states. They are counted from the listing with
/// the emulator's one more for every opcode byte fetched from flash and for every byte written (try_key_cost.rs measures the
/// dispatch alone):
/// an arrow meets `cp KEY_ENTER` and `jr c` and no longer main's thirteen instructions before them, 12 of 8 and one `jp` of 11;
/// in the Hyps view `dec a` and `jp nz` are 16 more; a move that scrolls passes try_part's `cp TYP_SCROLL` and `jp c` untaken, 19
/// more; Enter skips 91 and F1 43 of the chain, CLEAR meets 24 more and in the Hyps view stores byte 10, 22, Undo 24 more,
/// F2 26 more (`bit 1, b` 10 and `jr nz` 8 after the chain's 8); a full draw tests the view with `bit 1, (ix + 6)` 22 and
/// `jp nz` 11, 33 more; Undo's landing tests the view first, `ld ix, (TY_FRAME)` 22, `ld a, (ix + 6)` 21, `cp n` 8 and `jr nz` taken
/// 13, 64 more, and Use's and Aply's landing is main's; Undo by replay is 3 more on top of that, `jp nz` for the `jr nz` that
/// tests eg_restore's EG_NO_SNAP answer, 10 untaken against 7.
pub mod order {
    pub const ARROW: i32 = -107;
    pub const HYPS_ARROW: i32 = 16;
    pub const SCROLL_FORM: i32 = 19;
    pub const ENTER: i32 = -91;
    pub const CLEAR: i32 = 24;
    pub const UNDO: i32 = 24;
    pub const VIEW: i32 = 26;
    pub const DRAW: i32 = 33;
    pub const LAND_VIEW: i32 = 64;
    pub const UNDO_REPLAY: i32 = 3;

    /// An arrow of the Hyps view that moves inside the page or by a page, and one that scrolls.
    pub const HYPS_MOVE: i32 = ARROW + HYPS_ARROW;
    pub const HYPS_SCROLL: i32 = HYPS_MOVE + SCROLL_FORM;
}

/// What eg_start spends on the try flag, and what a step of eg_apply does.
pub const TRY_FLAG_START: i32 = 22;
pub const TRY_FLAG_STEP: i32 = 37;

/// What the landing's copy of the engine's 128 arities to APP_BUF + 72 adds to a window with one landing in it.
pub const ARITY_COPY: i32 = 3_204;

/// One window the move of the screen to its own page changed: what main (0c2aa26f) measured in it, what the branch
/// measures, the engine calls it holds and the interrupts taken in it on the branch, all less the interrupt handlers
/// and their acceptance. Main's count may differ: each run's own handlers are taken out of its figure. The head less
/// main is the calls times the crossing, the terms `moved` adds up and `left`: the part of the difference nothing here
/// accounts for. The terms are SHAPE_NODE for each syntax node of a goal drawn and ARITY_COPY for each landing; the
/// builder's far calls into the reader that the head no longer makes, a goal drawn where main drew the ellipsis row, the
/// landing's resolve of the goal's key and lib_pack, the try flag of eg_start (22) and of a step of eg_apply (37), the
/// candidate block's reset and the title patch are in `left` where they are in the window, none measured apart.
#[derive(Clone, Copy)]
pub struct Account {
    pub main: u32,
    pub head: u32,
    pub calls: u32,
    pub interrupts: u32,
    pub moved: i32,
    pub table: i32,
    pub z80: i32,
    pub left: i32,
}

impl Account {
    pub const fn new(main: u32, head: u32, calls: u32, interrupts: u32) -> Self {
        Account {
            main,
            head,
            calls,
            interrupts,
            moved: 0,
            table: 0,
            z80: 0,
            left: 0,
        }
    }

    /// A window main has no figure for: the head's alone, with no terms.
    pub const fn pinned(head: u32, calls: u32, interrupts: u32) -> Self {
        Account::new(head, head, calls, interrupts)
    }

    /// What the rig's status table adds to the window: one more entry in the OS's symbol table for each lookup, create and
    /// delete the window makes.
    pub const fn table(self, by: i32) -> Self {
        Account { table: by, ..self }
    }

    /// What the Z80's status lookup adds to the window: ty_library at the enter, store_get_own and ty_status at each row,
    /// step and Aply.
    pub const fn z80(self, by: i32) -> Self {
        Account { z80: by, ..self }
    }

    /// Adds a term the head spends beyond main's figure and the crossings that is accounted for.
    pub const fn moved(self, by: i32) -> Self {
        Account {
            moved: self.moved + by,
            ..self
        }
    }

    /// States the part of the difference that is not accounted for.
    pub const fn left(self, by: i32) -> Self {
        Account { left: by, ..self }
    }

    /// The head less main is the calls times the crossing, the terms and what is left, the window made the calls and took
    /// the interrupts the account states, and it cost the head's figure.
    #[track_caller]
    pub fn holds(&self, what: &str, window: &Window) {
        self.holds_figures(what, window.exact(), window.calls, window.handled.taken);
    }

    #[track_caller]
    pub fn holds_figures(&self, what: &str, cost: u32, calls: u32, interrupts: u32) {
        println!(
            "{what}: {cost} T-states exact, main {}, {calls} calls, {interrupts} interrupts, left {}",
            self.main, self.left
        );
        assert_eq!(calls, self.calls, "{what}: the engine calls");
        assert_eq!(interrupts, self.interrupts, "{what}: the interrupts taken");
        assert_eq!(
            i64::from(self.head) - i64::from(self.main),
            i64::from(self.calls * CROSSING)
                + i64::from(self.moved)
                + i64::from(self.table)
                + i64::from(self.z80)
                + i64::from(self.left),
            "{what}: the head less main is the calls times {CROSSING}, the terms and what is left"
        );
        assert_eq!(cost, self.head, "{what}: T-states");
    }
}

const FRAME_VIEW: usize = 6;
const FRAME_AT: usize = 7;
const FRAME_TOP: usize = 8;
const FRAME_ROWS: usize = 9;

/// The fixture's syntax with theorems of no hypothesis, one, six, five whose statements need two rows for the
/// goal and more than one for each hypothesis, then ten with a one row goal and nine with a two row goal.
fn views_library() -> Vec<u8> {
    let wide = "WIDEA ph WIDEB ps WIDEC ch WIDED";
    let mut src = format!("$c WIDEA WIDEB WIDEC WIDED $.\nwq $a wff {wide} $.\n");
    src += "ax-1 $a |- ( ph -> ( ps -> ph ) ) $.\nnone $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.\n";
    src += "${ one.1 $e |- ph $. one $p |- ph $= one.1 $. $}\n";
    let six = ["ph", "ps", "ch", "th", "ta", "( ph -> ps )"];
    src += "${\n";
    for (i, h) in six.iter().enumerate() {
        src += &format!("six.{i} $e |- {h} $.\n");
    }
    src += "six $p |- ph $= six.0 $. $}\n${\n";
    for i in 0..5 {
        src += &format!("lng.{i} $e |- {wide} $.\n");
    }
    src += &format!("lng $p |- {wide} $= lng.0 $. $}}\n");
    let more = [
        "ph",
        "ps",
        "ch",
        "th",
        "ta",
        "( ph -> ps )",
        "( ps -> ch )",
        "( ch -> th )",
        "( th -> ta )",
        "( ph -> ta )",
    ];
    src += "${\n";
    for (i, h) in more.iter().enumerate() {
        src += &format!("ten.{i} $e |- {h} $.\n");
    }
    src += "ten $p |- ph $= ten.0 $. $}\n${\n";
    src += &format!("nine.0 $e |- {wide} $.\n");
    for (i, h) in more[1..9].iter().enumerate() {
        src += &format!("nine.{} $e |- {h} $.\n", i + 1);
    }
    src += &format!("nine $p |- {wide} $= nine.0 $. $}}\n");
    crate::fixture::custom(&src)
}

pub fn views_built() -> &'static Built {
    static BUILT: std::sync::OnceLock<&'static Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| around("try-views", &views_library()))
}

/// What the model says of the proving screen of one theorem: the hypotheses it has and the rows its goal takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Case {
    pub n: usize,
    pub hyps: usize,
    pub rows: usize,
}

impl Case {
    /// Hypotheses the Hyps view shows at once.
    pub fn page(&self) -> usize {
        5 - self.rows
    }
}

/// Every theorem of `built` whose Try opens the screen, in order.
pub fn screens(built: &'static Built) -> Vec<Case> {
    let lib = lib_of(built);
    (0..lib.len())
        .filter(|&n| {
            let statement = lib.statement(n);
            lib.is_theorem(n) && !facts(&lib, n).large && statement.conclusion.tokens()[0] == "|-"
        })
        .map(|n| Case {
            n,
            hyps: lib.statement(n).hyps.len(),
            rows: shape(&lib, n).0,
        })
        .collect()
}

/// The first of `cases` that `want` accepts, which the test asserts there is.
pub fn pick(cases: &[Case], what: &str, want: impl Fn(&Case) -> bool) -> Case {
    *cases
        .iter()
        .find(|c| want(c))
        .unwrap_or_else(|| panic!("the library has no theorem with {what}"))
}

/// The theorems the views are walked on: none, one, more hypotheses than a page for a one row goal, and for a
/// two row goal, which the counts here make sure exist.
pub fn walked(built: &'static Built) -> [Case; 4] {
    let cases = screens(built);
    let [none, one, many, two] = [
        pick(&cases, "no hypothesis", |c| c.hyps == 0 && c.rows == 1),
        pick(&cases, "one hypothesis", |c| c.hyps == 1 && c.rows == 1),
        pick(&cases, "more than a page of hypotheses", |c| {
            c.rows == 1 && c.hyps > c.page()
        }),
        pick(&cases, "a two row goal and more than a page", |c| {
            c.rows == 2 && c.hyps > c.page()
        }),
    ];
    assert_eq!((none.hyps, one.hyps), (0, 1));
    assert!(many.hyps > 4 && two.hyps > 3);
    [none, one, many, two]
}

/// The app's frame holds the view, cursor and top the model's screen is at.
#[track_caller]
pub fn same_cursor(w: &mut Walker, view: u8, at: usize, top: usize) {
    let frame = w.frame();
    assert_eq!(
        (frame[FRAME_VIEW], usize::from(frame[FRAME_AT])),
        (view, at),
        "the view and the cursor"
    );
    assert_eq!(usize::from(frame[FRAME_TOP]), top, "the first shown");
}

/// The Try screen of assertion `n` of the views library, in the Hyps view.
pub fn in_hyps(built: &'static Built, real: bool, n: usize) -> Walker {
    let mut w = opened(built, real, n);
    assert!(w.key(F4, Key::F4));
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    assert!(w.key(F2, Key::F2), "F2 draws the Hyps view");
    same_cursor(&mut w, 1, 0, 0);
    w
}

/// `scan` pressed on the app alone, which the model is not told of: nothing is drawn and the frame, the
/// variables and the regions are as they were.
#[track_caller]
pub fn nothing_changes(w: &mut Walker, scan: u8, what: &str) {
    let blits = w.list.run.blits();
    let (vars, frame) = (variables(w), w.list.run.frame());
    let regs = regions(w);
    w.tap(scan);
    w.list.run.run(300_000);
    assert_eq!(w.list.run.blits(), blits, "{what}: nothing is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: the screen stays");
    same_vars(what, &variables(w), &vars);
    assert_eq!(w.list.run.frame(), frame, "{what}: the frame");
    assert_eq!(regions(w), regs, "{what}: the regions");
}

/// A key with a notice: the app and the model push one, the frames are compared, and CLEAR brings the
/// proving screen back with its session, view and cursor as they were.
#[track_caller]
pub fn notice_and_back(w: &mut Walker, scan: u8, key: Key, what: &str) {
    let (vars, frame) = (variables(w), w.frame());
    let depth = w.list.run.depth();
    assert!(w.key(scan, key), "{what}: the notice is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE, "{what}");
    assert_eq!(w.list.run.depth(), depth + 1, "{what}");
    assert!(w.key(CLEAR, Key::Clear), "{what}: CLEAR draws the screen");
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: back");
    assert_eq!(w.frame(), frame, "{what}: the frame is as it was");
    same_vars(what, &variables(w), &vars);
}

fn every_key_of_the_hyps_view(real: bool) {
    let built = views_built();
    for case in walked(built) {
        let mut w = in_hyps(built, real, case.n);
        let last = case.hyps.saturating_sub(1);
        let page = case.page();
        println!("hyps view of {case:?}, real OS {real}");
        assert_eq!(w.frame()[FRAME_ROWS], case.rows as u8, "the goal's rows");
        // The cursor: down to the end, a page each way, the ends again.
        for (scan, key, at) in [
            (RIGHT, Key::Right, page.min(last)),
            (RIGHT, Key::Right, (2 * page).min(last)),
            (LEFT, Key::Left, page.min(last).saturating_sub(page)),
        ] {
            let was = usize::from(w.frame()[FRAME_AT]);
            let moves = at != was;
            assert_eq!(w.key(scan, key), moves, "{case:?} {key:?} from {was}");
        }
        for _ in 0..=last + 1 {
            w.key(DOWN, Key::Down);
        }
        let top = usize::from(w.frame()[FRAME_TOP]);
        same_cursor(&mut w, 1, last, top);
        assert!(last < top + page, "the last hypothesis is shown");
        assert!(!w.key(DOWN, Key::Down), "Down at the last stays");
        assert!(!w.key(RIGHT, Key::Right), "Right at the last stays");
        if last > 0 {
            assert!(w.key(UP, Key::Up), "Up from the last moves");
        }
        for _ in 0..=last + 1 {
            w.key(LEFT, Key::Left);
        }
        same_cursor(&mut w, 1, 0, 0);
        assert!(!w.key(UP, Key::Up), "Up at the first stays");
        assert!(!w.key(LEFT, Key::Left), "Left at the first stays");
        // Notices from the Hyps view come back to the Hyps view.
        if case.hyps > 0 {
            w.key(DOWN, Key::Down);
        }
        let at = usize::from(w.frame()[FRAME_AT]);
        let top = usize::from(w.frame()[FRAME_TOP]);
        notice_and_back(&mut w, F4, Key::F4, "Undo");
        nothing_changes(&mut w, F3, "F3 in the Hyps view");
        crate::tree_rig::open_tree(&mut w, "Tree from the Hyps view");
        assert!(w.key(F5, Key::F5), "F5 back to Candidates");
        same_cursor(&mut w, 0, at, top);
        assert!(w.key(F2, Key::F2), "the Hyps view again");
        same_cursor(&mut w, 1, at, top);
        nothing_changes(&mut w, LETTER, "a letter in the Hyps view");
        // F2 and CLEAR go back to Candidates, which draws no hypothesis.
        assert!(w.key(F2, Key::F2), "F2 back");
        same_cursor(&mut w, 0, at, top);
        assert!(w.key(F2, Key::F2), "F2 to Hyps again");
        assert!(w.key(CLEAR, Key::Clear), "CLEAR in Hyps");
        same_cursor(&mut w, 0, at, top);
        assert_eq!(
            w.list.run.top_kind(),
            KIND_TRY,
            "CLEAR in Hyps does not pop"
        );
        assert!(w.key(CLEAR, Key::Clear), "CLEAR pops");
        assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
    }
}

#[test]
fn hyps_view_stub() {
    every_key_of_the_hyps_view(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn hyps_view_real() {
    every_key_of_the_hyps_view(true);
}

fn the_candidates_view_pushes_a_notice_for_enter_f1_f4(real: bool) {
    let built = views_built();
    let n = walked(built)[1].n;
    let mut w = opened(built, real, n);
    assert!(w.key(F4, Key::F4));
    for (scan, key, what) in [
        (ENTER, Key::Enter, "Apply by Enter"),
        (F1, Key::F1, "Apply by F1"),
        (F4, Key::F4, "Undo"),
    ] {
        notice_and_back(&mut w, scan, key, what);
        same_cursor(&mut w, 0, 0, 0);
    }
    for scan in [F3, UP, DOWN, LEFT, RIGHT, LETTER] {
        nothing_changes(&mut w, scan, &format!("{scan:02X} in Candidates"));
    }
}

#[test]
fn notices_stub() {
    the_candidates_view_pushes_a_notice_for_enter_f1_f4(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn notices_real() {
    the_candidates_view_pushes_a_notice_for_enter_f1_f4(true);
}

/// A theorem of `built` whose hypothesis the model cannot fit on one row.
pub fn one_too_long(built: &'static Built) -> Option<Case> {
    let lib = lib_of(built);
    screens(built).into_iter().find(|c| {
        let st = lib.statement(c.n);
        let width = TEXT_WIDTH - (text_width(&format!("{}.", c.hyps)) + 2);
        st.hyps.iter().any(|h| fit_one(h, width, 1).count() > 0)
    })
}

fn a_hypothesis_too_long_for_its_row_is_fitted_as_the_model_fits_it(real: bool) {
    let built = views_built();
    let case = one_too_long(built).expect("the library has a hypothesis too long for one row");
    let mut w = in_hyps(built, real, case.n);
    let last = case.hyps - 1;
    for at in 0..=last {
        assert_eq!(w.key(DOWN, Key::Down), at < last, "{case:?} down to {at}");
    }
}

#[test]
fn long_hypothesis_stub() {
    a_hypothesis_too_long_for_its_row_is_fitted_as_the_model_fits_it(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn long_hypothesis_real() {
    a_hypothesis_too_long_for_its_row_is_fitted_as_the_model_fits_it(true);
}

fn a_power_down_with_the_proving_screen_up_redraws_it_as_it_was(real: bool) {
    let built = views_built();
    let case = walked(built)[2];
    for in_hyps in [false, true] {
        let mut w = opened(built, real, case.n);
        assert!(w.key(F4, Key::F4));
        if in_hyps {
            assert!(w.key(F2, Key::F2));
            assert!(w.key(DOWN, Key::Down));
            assert!(w.key(DOWN, Key::Down));
            same_cursor(&mut w, 1, 2, 0);
        }
        crate::try_pending::follow_scan(&mut w.list, "before the power down");
        let (vars, frame) = (variables(&mut w), w.frame());
        w.list.run.run(600_000);
        w.list.run.shell.power_down();
        let blits = w.list.run.blits();
        let shown = w.list.shown();
        w.list.ui.press(Key::Letter('A'));
        w.list.log.push(Key::Letter('A'));
        let after = w.list.shown();
        assert_eq!(after, shown, "a letter changes nothing on the model");
        w.list.run.shell.expect_model(shown, after.clone());
        w.tap(LETTER);
        let drawn = crate::try_pending::next_try_blit(&mut w.list);
        w.list.run.run(2_000);
        assert_eq!(w.list.run.blits(), blits + 1, "one frame for the refresh");
        same_frame("after an auto power down", &drawn, &after);
        assert_eq!(w.frame(), frame, "the frame, hyps view {in_hyps}");
        same_vars("after an auto power down", &variables(&mut w), &vars);
    }
}

#[test]
fn power_down_stub() {
    a_power_down_with_the_proving_screen_up_redraws_it_as_it_was(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn power_down_real() {
    a_power_down_with_the_proving_screen_up_redraws_it_as_it_was(true);
}

/// T-states from `scan`'s entry to scr_key to the end of the blit of the frame the key draws, on the reference OS.
pub fn timed_key(w: &mut Walker, scan: u8, key: Key, what: &str) -> u32 {
    crate::try_pending::follow_scan(&mut w.list, "before the key");
    let (before, blits) = (w.list.shown(), w.list.run.blits());
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap(&mut w.list, scan);
    for _ in 0..2_000 {
        if w.list.run.blits() > blits {
            break;
        }
        w.list.run.run(2_000);
    }
    assert!(w.list.run.blits() > blits, "{what}: the frame was drawn");
    let end = w.list.run.m().clock();
    crate::try_pending::note_window_calls(&mut w.list);
    w.list.run.run(300_000);
    end.wrapping_sub(entered.clock)
}

/// A key's window on the reference OS: the T-states from the entry of scr_key to the end of the blit, the
/// interrupts that were handled inside it and the far calls from page 4 to the engine's page it made.
#[derive(Clone, Copy)]
pub struct Window {
    pub whole: u32,
    pub handled: Handled,
    pub calls: u32,
    /// The value the key stored in scr_patch, which stays until the next key or idle call.
    pub patch: u8,
}

impl Window {
    /// The window less the handlers' time, which does not depend on where the interrupt clock stood.
    pub fn bare(&self) -> u32 {
        self.whole - self.handled.tstates
    }

    /// The window less the handlers and the acceptance of each interrupt: what its instructions cost.
    pub fn exact(&self) -> u32 {
        self.bare() - ACCEPTANCE * self.handled.taken
    }
}

/// The window of `key`, tapped as `scan`, to the shell's arming of the sentinel that follows the blit's return,
/// of the one frame it draws.
pub fn timed_to_the_end_of_the_blit(w: &mut Walker, scan: u8, key: Key) -> Window {
    crate::try_pending::follow_scan(&mut w.list, "before the key");
    let (before, blits) = (w.list.shown(), w.list.run.blits());
    w.list.ui.press(key);
    w.list.log.push(key);
    let want = w.list.shown();
    w.list.run.shell.expect_model(before, want);
    let entered = tap_counting(&mut w.list, scan);
    w.list.run.count_far_calls(TRY_PAGE, "far_page3");
    let first = w.list.run.far_calls();
    let arm = w.list.run.shell.app.label("app_arm");
    let mut handled = entered.handled;
    assert!(
        run_counting(w.list.run.m(), arm, 20_000_000, &mut handled),
        "the blit's end was not reached"
    );
    let end = w.list.run.m().clock();
    assert_eq!(w.list.run.blits(), blits + 1, "one frame was drawn");
    let calls = w.list.run.far_calls() - first;
    let patch = {
        let at = w.list.run.shell.app.label("scr_patch");
        w.list.run.peek(at, 1)[0]
    };
    w.list.run.run(300_000);
    Window {
        whole: end.wrapping_sub(entered.clock),
        handled,
        calls,
        patch,
    }
}

/// What the Hyps view's keys cost on the reference OS at 6 MHz, for the six hypotheses of a one row goal, each
/// accounted without the time its interrupt handlers took inside the window and the acceptance of each. A window runs from scr_key's entry to
/// app_arm, the first instruction after the blit returns, so the blit is in it; timed_key stops at the first
/// 2,000 T-state step after the blit starts.
#[test]
#[ignore = "needs the reference ROM image"]
fn the_view_switch_the_cursor_and_the_notice_cost_what_they_print() {
    let built = views_built();
    let case = walked(built)[2];
    let mut w = opened(built, true, case.n);
    assert!(w.key(F4, Key::F4));
    let switch = timed_to_the_end_of_the_blit(&mut w, F2, Key::F2);
    same_cursor(&mut w, 1, 0, 0);
    let step = timed_to_the_end_of_the_blit(&mut w, DOWN, Key::Down);
    let page = timed_to_the_end_of_the_blit(&mut w, RIGHT, Key::Right);
    same_cursor(&mut w, 1, 5, 2);
    let notice = timed_to_the_end_of_the_blit(&mut w, F4, Key::F4);
    let back = timed_to_the_end_of_the_blit(&mut w, CLEAR, Key::Clear);
    let keys = [
        (
            "the view switch",
            switch,
            Account::new(361_119, 376_895, 12, 7)
                .table(5_330)
                .moved(order::VIEW + order::DRAW)
                .moved(SHORTER_COPY + BLANK_THIRD_KEY)
                .left(12_277),
        ),
        (
            "a cursor move",
            step,
            Account::new(44_531, 45_921, 1, 1)
                .table(1_066)
                .moved(VIEW_CHECK)
                .moved(order::HYPS_MOVE)
                .left(21),
        ),
        (
            "a page move",
            page,
            Account::new(212_576, 216_264, 5, 6)
                .table(3_198)
                .moved(SHAPE_NODE)
                .moved(order::HYPS_SCROLL)
                .left(-787),
        ),
        ("a notice", notice, Account::new(131_777, 131_777, 0, 4)),
        (
            "CLEAR on the notice",
            back,
            Account::new(417_393, 418_576, 12, 8)
                .moved(SHORTER_COPY + BLANK_THIRD_KEY)
                .table(5_330)
                .moved(SHAPE_NODE)
                .moved(order::DRAW)
                .left(-2_399),
        ),
    ];
    for (what, got, account) in keys {
        println!(
            "{case:?}: {what} {} T-states, {} interrupts took {}, {} without their acceptance",
            got.whole,
            got.handled.taken,
            got.handled.tstates,
            got.exact(),
        );
        account.holds(what, &got);
    }
}
