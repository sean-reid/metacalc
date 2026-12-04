//! The theorem screen on the stub OS, driven key by key against the host model: the list opens the
//! assertion with ENTER, every key goes to the app and the model, and each frame the app draws is
//! compared with the model's.

use crate::app::*;
use crate::frame_rig::Mask;
use crate::handled::{Handled, run_counting};
use crate::idlerig_watch::KBD_SCAN;
use crate::list_rig::*;
use crate::shellrig::*;
use crate::theorem_mirror::Mirror;
use crate::ui_support::same_frame;
use mcui::canvas::{CONTENT_ROWS, STATEMENT_WIDTH, text_width};
use mcui::data::Lib;
use mcui::fold::{Fit, fit, fit_one, layout};
use mcui::{Installed, Key, State, Status};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

pub const KIND_THEOREM: u8 = 7;
/// The frame's bytes the theorem screen uses: kind, stage, assertion, statement, node, scroll,
/// following and entered.
pub const FRAME: usize = 10;

/// Every key of the screen that moves the cursor or the fold, with the code the shell sees.
pub const MOVES: [(u8, Key); 6] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
    (ENTER, Key::Enter),
    (F1, Key::F1),
];

/// The model's library for `built`.
pub fn lib_of(built: &Built) -> Lib {
    let bytes = built.library.clone().expect("a library");
    let n = usize::from(crate::table::header_of(&bytes).1);
    Lib::new(
        Installed {
            name: "library".into(),
            bytes,
        },
        vec![Status::Unchecked; n],
    )
    .expect("the model loads the library")
}

/// What the model says of the first frame of one assertion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub hyps: usize,
    pub rows: usize,
    pub folded: bool,
    pub large: bool,
}

/// The model's fit of assertion `i`: the theorem screen's `fitted`, from the model's own folds.
pub fn facts(lib: &Lib, i: usize) -> Facts {
    let statement = lib.statement(i);
    let exprs = statement.all();
    let hyps = statement.hyps.len();
    if !mcui::caps::within(&exprs) {
        return Facts {
            hyps,
            rows: 0,
            folded: false,
            large: true,
        };
    }
    let indent = if hyps == 0 {
        0
    } else {
        text_width(&format!("{hyps}.")) + 2
    };
    let items: Vec<Fit> = exprs
        .iter()
        .enumerate()
        .map(|(s, &expr)| Fit {
            expr,
            width: STATEMENT_WIDTH - if s == hyps { 0 } else { indent },
        })
        .collect();
    let mut folds = fit(&items, CONTENT_ROWS);
    if items.len() > CONTENT_ROWS {
        let last = items.len() - 1;
        folds[last] = fit_one(items[last].expr, items[last].width, CONTENT_ROWS);
    }
    let rows = items
        .iter()
        .zip(&folds)
        .map(|(item, f)| layout(item.expr, f, item.width).rows())
        .sum();
    Facts {
        hyps,
        rows,
        folded: folds.iter().any(|f| f.count() > 0),
        large: false,
    }
}

/// The text rows of the window a cursor on (`s`, `node`) is drawn on with the view at `scroll`: the
/// pieces of the node, or the marker's row, which is the statement's first, for node 0.
pub fn cursor_rows(mirror: &Mirror, s: usize, node: usize, scroll: usize) -> u8 {
    let (top, bottom) = if node == 0 {
        let (starts, _) = mirror.starts();
        (starts[s], starts[s] + 1)
    } else {
        mirror.span(s, node)
    };
    (top..bottom)
        .filter(|r| (scroll..scroll + CONTENT_ROWS).contains(r))
        .fold(0, |mask, r| mask | 1 << (1 + r - scroll))
}

thread_local! {
    static KINDS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static QUIET: Cell<(usize, u32, u32)> = const { Cell::new((0, 0, 0)) };
}

/// T-states a key that draws nothing may take from scr_key's entry to its return.
const KEY_CAP: u32 = 1_000_000;

/// How many keys `Walker::press` ran to scr_key's return since the thread began, the dearest one's
/// T-states and the last one's.
pub fn quiet_keys() -> (usize, u32, u32) {
    QUIET.get()
}

/// Asserts the walk since `reset_kinds` drew exactly `(cursor, body, full)` theorem frames by the model's
/// rule, that `frames` frames were checked in all, `held_full` of them held to a mask of FFh, and that
/// each had its forced full draw and its model pair.
#[track_caller]
pub fn assert_theorem_walk(
    what: &str,
    want: (usize, usize, usize),
    frames: usize,
    held_full: usize,
) {
    assert_walk_checks(what, want, (frames, frames, frames), held_full);
}

/// `assert_theorem_walk` for a walk where the checks cannot be equal: `checks` is (frames, forced,
/// bounded) exactly. A forced draw is not compared on a frame a refusal can still decide, and a frame
/// the walk does not pair with a model's (the checking screen's, a screen another test's rig drew) is
/// not bounded.
#[track_caller]
pub fn assert_walk_checks(
    what: &str,
    want: (usize, usize, usize),
    checks: (usize, usize, usize),
    held_full: usize,
) {
    let (cursor, body, full, counts) = walk_frames();
    println!("{what}: {counts:?}, {} keys drew nothing", quiet_keys().0);
    assert_eq!((cursor, body, full), want, "{what}: theorem frames by kind");
    assert_eq!(
        (counts.frames, counts.forced, counts.bounded),
        checks,
        "{what}: frames checked, with a forced full draw, with a model pair"
    );
    assert_eq!(counts.full, held_full, "{what}: frames held to FFh");
}

/// Starts the counts of a walk: the frame checks' and the kinds'.
pub fn reset_kinds() {
    KINDS.set((0, 0));
    QUIET.set((0, 0, 0));
    crate::frame_rig::reset_mask_counts();
}

/// What the walk since `reset_kinds` drew of the theorem screen: the frames after a key that moved the
/// cursor only, those after a key that drew rows 1 to 6 only, every other theorem frame (the first, and
/// those after an enter, a notice popped or a refresh), and what the checks counted over all screens.
pub fn walk_frames() -> (usize, usize, usize, crate::frame_rig::Counts) {
    let (cursor, body) = KINDS.get();
    let theorem: usize = crate::frame_rig::mask_counts_of(KIND_THEOREM)
        .values()
        .sum();
    (
        cursor,
        body,
        theorem - cursor - body,
        crate::frame_rig::thread_counts(),
    )
}

/// The rows a theorem key that drew a frame sends, from the model's states before and after: a move
/// that keeps the scroll and the folds sends the rows of the old cursor and the new one, which may
/// include a row where both flip and the frames do not differ; any other frame that follows a key
/// on this screen redraws rows 1 to 6 only, and the title and keys rows are then the same.
/// None when either state is not a theorem.
pub fn theorem_mask(
    before: &State,
    after: &State,
    mirror: &Mirror,
    frames: (&[u8], &[u8]),
) -> Option<Mask> {
    let (
        State::Theorem {
            statement: s0,
            node: n0,
            scroll: c0,
            folded: f0,
            ..
        },
        State::Theorem {
            statement: s1,
            node: n1,
            scroll: c1,
            folded: f1,
            ..
        },
    ) = (before, after)
    else {
        return None;
    };
    if f0 == f1 && c0 == c1 {
        assert_eq!(mirror.folded(), *f1, "the mirror's folds are the model's");
        let old = cursor_rows(mirror, *s0, *n0, *c0);
        let new = cursor_rows(mirror, *s1, *n1, *c1);
        KINDS.set((KINDS.get().0 + 1, KINDS.get().1));
        return Some(Mask::Exact(old | new));
    }
    for row in [0, 7] {
        let at = row * 96..(row + 1) * 96;
        assert_eq!(
            frames.0[at.clone()],
            frames.1[at],
            "row {row} of a frame that draws rows 1 to 6 only"
        );
    }
    KINDS.set((KINDS.get().0, KINDS.get().1 + 1));
    Some(Mask::Exact(0x7E))
}

/// The app and the model together, on a theorem screen or the list above it.
pub struct Walker {
    pub list: Lister,
    pub stage: usize,
    pub built: &'static Built,
    /// The model's folds, rebuilt from the fit after the screen has been covered, and whether
    /// byte 8 of the frame is compared with the model's following.
    pub mirror: Option<Mirror>,
    pub mirrored: bool,
    /// T-states to run before each key, which the reference OS needs between two keys to see both.
    pub gap: u32,
}

/// Runs until the blit that is under way has been counted, which an interrupt taken in the 2,000
/// T-states after it can delay.
fn wait_for_blits(list: &mut Lister, want: u16) {
    for _ in 0..200 {
        if list.run.blits() >= want {
            return;
        }
        list.run.run(2_000);
    }
    panic!("the blit was never counted");
}

/// Where scr_key was entered: the clock, and the address it returns to, and the interrupts the tap's own
/// running on took after the entry.
#[derive(Clone, Copy)]
pub struct Entered {
    pub clock: u32,
    pub ret: u16,
    pub handled: Handled,
}

/// `Lister::tap` that waits for scr_key's counter, which an interrupt taken in the 100 T-states after
/// the key is let go can delay. Returns where scr_key was entered.
pub fn tap(list: &mut Lister, scan: u8) -> Entered {
    tap_with(list, scan, false)
}

/// `tap` that counts the interrupts taken after the entry, in `Entered::handled`.
pub fn tap_counting(list: &mut Lister, scan: u8) -> Entered {
    tap_with(list, scan, true)
}

fn tap_with(list: &mut Lister, scan: u8, counting: bool) -> Entered {
    let code = u16::from(code_of(scan));
    let before = list.run.scr_keys();
    let scans = list.run.scans_since_release();
    let since = list.run.m().clock().wrapping_sub(list.run.released_at);
    list.run.press(scan);
    loop {
        let run = &mut list.run;
        let reached = catch_unwind(AssertUnwindSafe(|| run.run_to("scr_key", LIMIT)));
        if let Err(lost) = reached {
            let m = run.m();
            let (iff1, pc, page, clock) = (m.regs().iff1, m.pc(), m.in_port(6), m.clock());
            let speed = m.in_port(0x20) & 1;
            let (code, depth) = (run.peek(KBD_SCAN, 1)[0], run.depth());
            eprintln!(
                "key {scan:02X} lost: {scans} scans and {since} T-states since the last release, \
                 interrupts on {iff1}, speed {speed}, pc {pc:04X} on page {page:02X}, scan code \
                 {code:02X}, {depth} screens, clock {clock}"
            );
            resume_unwind(lost);
        }
        if list.run.m().regs().af >> 8 == code {
            break;
        }
        list.run.m().resume(1);
    }
    let entered = {
        let m = list.run.m();
        let sp = m.regs().sp;
        let at = m.read_ram(sp, 2);
        Entered {
            clock: m.clock(),
            ret: u16::from_le_bytes([at[0], at[1]]),
            handled: Handled::default(),
        }
    };
    let mut handled = Handled::default();
    list.run.release(scan);
    for _ in 0..200 {
        if list.run.scr_keys() > before {
            break;
        }
        if counting {
            run_counting(list.run.m(), 0x4000, 100, &mut handled);
        } else {
            list.run.m().resume(100);
        }
    }
    assert_eq!(
        list.run.scr_keys(),
        before + 1,
        "{scan:02X} reached scr_key"
    );
    Entered { handled, ..entered }
}

impl Walker {
    /// Taps `scan` as `tap` does.
    pub fn tap(&mut self, scan: u8) {
        let _ = tap(&mut self.list, scan);
    }

    /// Taps `scan` and does the model's `key`, as `Lister::key` does, and compares the frame the key
    /// redraws, or the absence of one, and the depth. Returns whether a frame was drawn.
    pub fn key(&mut self, scan: u8, key: Key) -> bool {
        if self.gap > 0 {
            self.list.run.run(self.gap);
        }
        let list = &mut self.list;
        crate::try_pending::follow_scan(list, "before a key");
        let blits = list.run.blits();
        let (before, depth) = (list.shown(), list.ui.depth());
        let was = crate::dist_rig::top_of(&list.ui.state());
        let state = list.ui.state();
        let place = crate::try_part::place(list);
        tap(list, scan);
        list.ui.press(key);
        if let Some(mask) = crate::try_part::mask(place, scan, &list.ui.state()) {
            list.run.shell.expect_mask(mask);
        }
        if let (Some(was), Some(now)) = (was, crate::dist_rig::top_of(&list.ui.state())) {
            list.run
                .shell
                .expect_mask(crate::dist_rig::mask_of(scan, was, now));
        }
        list.log.push(key);
        let want = list.shown();
        let drew = want != before || list.ui.depth() != depth;
        if let (true, Some(mirror)) = (drew, self.mirror.as_ref())
            && let Some(mask) = theorem_mask(&state, &list.ui.state(), mirror, (&before, &want))
        {
            list.run.shell.expect_mask(mask);
        }
        if drew {
            list.run.shell.expect_model(before.clone(), want.clone());
            let frame = list.run.next_blit();
            list.seen = (list.var("LV_PREVIEW"), list.var("LV_COUNT"));
            same_frame(&format!("after {scan:02X}"), &frame, &want);
            wait_for_blits(list, blits + 1);
            list.run.run(2_000);
        } else {
            list.run.run(300_000);
        }
        assert_eq!(
            list.run.blits(),
            blits + u16::from(drew),
            "after {scan:02X}: the blits"
        );
        assert_eq!(list.run.depth(), list.ui.depth(), "after {scan:02X}: depth");
        drew
    }

    /// Both on the list of `stage`, settled.
    pub fn on_list(
        built: &'static Built,
        table: Option<(&[u8], &[Status])>,
        stage: usize,
    ) -> Walker {
        let mut list = Lister::open(built, table, stage);
        list.settle();
        Walker::new(list, stage, built)
    }

    pub fn new(list: Lister, stage: usize, built: &'static Built) -> Walker {
        Walker {
            list,
            stage,
            built,
            mirror: None,
            mirrored: true,
            gap: 0,
        }
    }

    /// The mirror of the screen that is open, from the model's fit.
    pub fn mirror(&mut self) -> &mut Mirror {
        if self.mirror.is_none() {
            let frame = self.frame();
            let n = usize::from(u16::from_le_bytes([frame[2], frame[3]]));
            self.mirror = Some(Mirror::new(&lib_of(self.built), n));
        }
        self.mirror.as_mut().unwrap()
    }

    /// The list's cursor taken to assertion `n` by arrow keys, every frame compared.
    pub fn goto(&mut self, n: usize) {
        loop {
            let at = self.list.pos().cursor;
            if at == n {
                break;
            }
            let (scan, key) = match () {
                () if n >= at + 5 => (RIGHT, Key::Right),
                () if n > at => (DOWN, Key::Down),
                () if at >= n + 5 => (LEFT, Key::Left),
                () => (UP, Key::Up),
            };
            assert!(
                self.key(scan, key),
                "the list moves: cursor {at}, asked for {n}, key {scan:02X}, at {:?}",
                self.list.pos()
            );
            self.hold_preview();
        }
    }

    /// Keeps the list's preview from settling before the next key, which a long library's slow keys
    /// would let it do: the wait is set to its largest.
    pub fn hold_preview(&mut self) {
        let at = self.list.run.shell.app.label("LV_COUNT");
        self.list.run.m().load_ram(at, &[255]);
    }

    /// ENTER on the list: the theorem screen of the cursor's assertion.
    pub fn open(&mut self) {
        self.mirror = None;
        assert_eq!(self.list.run.top_kind(), KIND_LIST);
        assert!(self.key(ENTER, Key::Enter), "the screen is drawn");
        assert_eq!(self.list.run.top_kind(), KIND_THEOREM);
        self.same_position("opened");
    }

    /// `on_list`, the cursor taken to `n` and the assertion opened.
    pub fn at(
        built: &'static Built,
        table: Option<(&[u8], &[Status])>,
        stage: usize,
        n: usize,
    ) -> Walker {
        let mut walker = Walker::on_list(built, table, stage);
        walker.goto(n);
        walker.open();
        walker
    }

    /// The frame of the open screen.
    pub fn frame(&mut self) -> [u8; FRAME] {
        let frames = self.list.run.frames();
        frames.last().unwrap()[..FRAME].try_into().unwrap()
    }

    /// The app's variable of two bytes.
    pub fn var16(&mut self, name: &str) -> usize {
        let at = self.list.run.shell.app.label(name);
        let b = self.list.run.peek(at, 2);
        usize::from(u16::from_le_bytes([b[0], b[1]]))
    }

    /// Taps `scan` and does the model's `key`: the app draws a frame exactly when the model's frame or
    /// depth changed, and the screen it leaves is the model's frame. Returns whether a frame was drawn.
    pub fn press(&mut self, scan: u8, key: Key) -> bool {
        if self.gap > 0 {
            self.list.run.run(self.gap);
        }
        let mirrored = self.mirrored && self.var("TV_LARGE") == 0;
        if mirrored {
            self.mirror();
        }
        let list = &mut self.list;
        let State::Theorem {
            statement: s0,
            node: n0,
            ..
        } = list.ui.state()
        else {
            panic!("the model is not on a theorem");
        };
        let blits = list.run.blits();
        let (before, depth) = (list.shown(), list.ui.depth());
        let was = crate::dist_rig::top_of(&list.ui.state());
        let state = list.ui.state();
        let entered = tap(list, scan);
        list.ui.press(key);
        if let (Some(was), Some(now)) = (was, crate::dist_rig::top_of(&list.ui.state())) {
            list.run
                .shell
                .expect_mask(crate::dist_rig::mask_of(scan, was, now));
        }
        list.log.push(key);
        let want = list.shown();
        let drew = want != before || list.ui.depth() != depth;
        if let (true, Some(mirror)) = (drew, self.mirror.as_ref())
            && let Some(mask) = theorem_mask(&state, &list.ui.state(), mirror, (&before, &want))
        {
            list.run.shell.expect_mask(mask);
        }
        if drew {
            list.run.shell.expect_model(before.clone(), want.clone());
            let frame = list.run.next_blit();
            same_frame(&format!("after {scan:02X}"), &frame, &want);
            wait_for_blits(list, blits + 1);
            list.run.run(2_000);
        } else {
            let what = format!("the return of scr_key after {scan:02X}");
            list.run.run_to_addr(&what, entered.ret, KEY_CAP);
            let spent = list.run.m().clock().wrapping_sub(entered.clock);
            let (count, most, _) = QUIET.get();
            QUIET.set((count + 1, most.max(spent), spent));
            list.run.run(2_000);
            same_frame(
                &format!("after {scan:02X}, none drawn"),
                &list.run.frame(),
                &want,
            );
        }
        assert_eq!(
            list.run.blits(),
            blits + u16::from(drew),
            "after {scan:02X}: the blits"
        );
        assert_eq!(list.run.depth(), list.ui.depth(), "after {scan:02X}: depth");
        if mirrored && matches!(key, Key::Enter | Key::F1) {
            let State::Theorem { folded, .. } = self.list.ui.state() else {
                panic!("the model is not on a theorem");
            };
            let mirror = self.mirror();
            if folded != mirror.folded() {
                assert!(mirror.toggle(s0, n0), "the mirror folds what the model did");
            }
            assert_eq!(
                folded,
                mirror.folded(),
                "the mirror's folds are the model's"
            );
        }
        self.same_position(&format!("after {scan:02X}"));
        drew
    }

    /// The app's frame holds the position the model's screen is at.
    pub fn same_position(&mut self, at: &str) {
        let State::Theorem {
            statement,
            node,
            scroll,
            ..
        } = self.list.ui.state()
        else {
            panic!("{at}: the model is on {:?}", self.list.ui.state());
        };
        let frame = self.frame();
        assert_eq!(frame[0], KIND_THEOREM, "{at}: the kind");
        assert_eq!(frame[1], self.stage as u8, "{at}: the stage");
        assert_eq!(frame[9], 1, "{at}: entered");
        let want = self.model_title();
        let got = self
            .list
            .run
            .peek(self.list.run.shell.app.label("TV_RIGHT"), want.len());
        assert_eq!(got, want, "{at}: the title's mark and kind");
        let large = self.var("TV_LARGE") == 1;
        if large {
            assert_eq!(frame[4..8], [0; 4], "{at}: too large, no position");
            return;
        }
        assert_eq!(usize::from(frame[4]), statement, "{at}: statement");
        assert_eq!(usize::from(frame[5]), node, "{at}: node");
        assert_eq!(
            usize::from(u16::from_le_bytes([frame[6], frame[7]])),
            scroll,
            "{at}: scroll"
        );
        assert!(frame[8] <= 1, "{at}: following is a flag");
        if self.mirrored {
            let want = self.mirror().following(statement, node, scroll);
            assert_eq!(frame[8] == 1, want, "{at}: following");
        }
    }

    /// The glyph codes of the model's title text on the right, mark and kind, ended by 0.
    pub fn model_title(&mut self) -> Vec<u8> {
        let right = self
            .list
            .ui
            .frame_calls()
            .1
            .into_iter()
            .find_map(|call| match call {
                mcui::canvas::Call::Title { right, .. } => Some(right),
                _ => None,
            })
            .expect("the model draws a title");
        let app = &self.list.run.shell.app;
        let mut codes: Vec<u8> = right
            .chars()
            .map(|c| app.label(&format!("UI_FONT_CH_{:X}", c as u32)) as u8)
            .collect();
        codes.push(0);
        codes
    }

    /// CLEAR on the screen: the list comes back with its cursor and top and a blank preview, which
    /// is what the model has when its keys are replayed with no idle work in between.
    pub fn back(&mut self) {
        self.mirror = None;
        let list = &mut self.list;
        let depth = list.run.depth();
        let before = list.shown();
        list.log.push(Key::Clear);
        let pending = list.replayed();
        let want = model::frame(&pending);
        list.run.shell.expect_model(before, want.clone());
        tap(list, CLEAR);
        let blits = list.run.blits();
        let frame = list.run.next_blit();
        list.seen = (list.var("LV_PREVIEW"), list.var("LV_COUNT"));
        wait_for_blits(list, blits + 1);
        list.run.run(2_000);
        same_frame("back to the list", &frame, &want);
        list.ui = pending;
        assert_eq!(list.run.depth(), depth - 1);
        assert_eq!(list.run.top_kind(), KIND_LIST);
    }

    pub fn var(&mut self, name: &str) -> u8 {
        self.list.var(name)
    }

    /// F4: the app pushes the Try screen, or its notice when the theorem cannot be proved there, and the model its
    /// own with no candidates list, which the app does not have yet, every frame compared; then CLEAR pops both and
    /// the frames after are compared, the app's after its enter and the model's after its refit.
    pub fn excursion(&mut self) {
        let depth = self.list.run.depth();
        let blits = self.list.run.blits();
        crate::theorem_rig::calculator_model(&mut self.list.ui);
        assert!(self.key(F4, Key::F4), "the Try key draws a screen");
        let want = match self.list.ui.state() {
            State::Proving { .. } => crate::try_screen::KIND_TRY,
            State::Notice { .. } => KIND_NOTICE,
            other => panic!("the model's Try is on {other:?}"),
        };
        assert_eq!(
            self.list.run.top_kind(),
            want,
            "the app is on the screen the model's Try opened"
        );
        assert_eq!(self.list.run.depth(), depth + 1);
        assert_eq!(self.list.ui.depth(), depth + 1, "the model pushed a screen");
        assert_eq!(self.list.run.blits(), blits + 1);
        assert!(self.key(CLEAR, Key::Clear), "the screen comes back");
        crate::theorem_rig::own_model(&mut self.list.ui);
        assert_eq!(self.list.run.top_kind(), KIND_THEOREM);
        assert_eq!(self.list.run.depth(), depth);
        self.mirror = None;
        self.same_position("after the Try screen");
    }
}

/// The proving screen as the calculator draws it: the candidate list drawn in database order, no finish and no Auto
/// or Tree, the cursor and Apply not acting in the Candidates view, and no marks on the rows (the rigs hold no status
/// table unless they plant one).
pub fn calculator_model(ui: &mut mcui::Ui) {
    ui.set_search(true);
    ui.set_finish(false);
    ui.set_keys(false);
    ui.set_database_order(true);
    ui.set_passive(true);
    ui.set_lagging(true);
    ui.set_marks(false);
}

/// The model's own proving screen again.
pub fn own_model(ui: &mut mcui::Ui) {
    ui.set_search(true);
    ui.set_finish(true);
    ui.set_keys(true);
    ui.set_database_order(false);
    ui.set_passive(false);
    ui.set_lagging(false);
}
