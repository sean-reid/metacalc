//! The proof screen on the stub OS next to the host model: a theorem's screen is opened, Why pushes the proof
//! screen, and every key goes to the app and the model. The pending frame is compared at the key and the settled
//! frame after the idle calls, through the frame rig, so checks a to e run at every frame.

use crate::app::*;
use crate::frame_rig::Mask;
use crate::list_rig::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::theorem_rig::{KIND_THEOREM, *};
use crate::ui_support::same_frame;
use mcui::{Key, State};
use std::collections::BTreeMap;

pub const KIND_PROOF: u8 = 10;
pub const GATE: u16 = 0xBE00;
pub const GATE_COUNT: u16 = 0xBE80;

/// The app and the model together on a proof screen.
pub struct Prover {
    pub w: Walker,
    pub frames: usize,
    /// The partial frames the keys drew, by case, and by the mask each sent.
    pub cases: BTreeMap<String, usize>,
    pub masks: BTreeMap<u8, usize>,
    /// The keys that started an open and left the old picture up.
    pub quiet_starts: usize,
    /// The opens that ran past the slow line and drew the pending frame before the settled one.
    pub slow_frames: usize,
    /// The opens that showed the mark.
    pub busy_frames: usize,
    /// The title row of the busy frame of the proof screen opened last: the mark F1's refit draws over the old rows.
    pub mark_title: Vec<u8>,
    /// The idle calls run the account (gate_loud); the quiet gate shows no mark.
    pub loud: bool,
}

/// The title row of the model's busy frame of the proof screen that is pending: the mark F1's refit draws. The model
/// draws it only for a pending screen, so the rig takes it wherever a proof screen is opened.
fn busy_title(ui: &mut mcui::Ui) -> Vec<u8> {
    ui.set_slow(true);
    ui.set_busy(true);
    let title = crate::shellrig::model::frame(ui)[..96].to_vec();
    ui.set_busy(false);
    ui.set_slow(false);
    title
}

/// The frame an F1 refit shows when its mark comes up: the title row of the model's busy frame over the rows of the
/// model's frame before the key.
fn marked_frame(title: &[u8], before: &[u8]) -> Vec<u8> {
    assert_eq!(
        title.len(),
        96,
        "a proof screen was opened and its busy title taken"
    );
    [title, &before[96..]].concat()
}

/// What the model says about the proof screen that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Where {
    pub path: Vec<usize>,
    pub place: u64,
    pub selected: usize,
    pub on_goal: bool,
    pub scroll: usize,
    pub pending: bool,
}

/// The model's proof screen in `ui`, when it is the top one.
pub fn where_of(ui: &mcui::Ui) -> Option<Where> {
    match ui.state() {
        State::Proof {
            path,
            place,
            selected,
            on_goal,
            scroll,
            pending,
            ..
        } => Some(Where {
            path,
            place,
            selected,
            on_goal,
            scroll,
            pending,
        }),
        _ => None,
    }
}

/// The rows a settled proof screen's frame changes by when UP or DOWN moves the position from `was` to `now`,
/// and the case it is, from the model's rule: a scroll of one row moves the six rows of the body (rows 1 to 6),
/// and any other move changes the old highlight's row, the new one's, and row 1 when the marker appears or goes
/// (the cursor on the goal with the goal's first row in view). The rows themselves are the model's frames'.
pub fn proof_mask(was: &Where, now: &Where, before: &[u8], after: &[u8]) -> (Mask, String) {
    use crate::frame_counts::rows_differing;
    let delta = now.scroll as isize - was.scroll as isize;
    if delta != 0 {
        assert_eq!(delta.abs(), 1, "a key scrolls by one row at most");
        let who = |on: bool| if on { "goal" } else { "sub" };
        let name = format!("{}>{} scroll {delta:+}", who(was.on_goal), who(now.on_goal));
        return (Mask::Exact(0x7E), name);
    }
    let rows = rows_differing(before, after);
    let marker = was.on_goal != now.on_goal && now.scroll == 0;
    let want = usize::from(!was.on_goal) + usize::from(!now.on_goal) + usize::from(marker);
    assert_eq!(
        rows.count_ones() as usize,
        want,
        "the model changes the highlights and the marker"
    );
    let name = match (was.on_goal, now.on_goal, now.scroll == 0) {
        (false, false, _) => "sub>sub",
        (false, true, true) => "sub>goal, marker set",
        (false, true, false) => "sub>goal, no marker",
        (true, false, true) => "goal>sub, marker cleared",
        (true, false, false) => "goal>sub, no marker",
        (true, true, _) => panic!("a move that changes nothing draws nothing"),
    };
    (Mask::Exact(rows), name.to_string())
}

impl Prover {
    /// The theorem screen of assertion `n` on the last stage of `built`, opened by the list.
    pub fn theorem(built: &'static Built, n: usize) -> Prover {
        Prover::theorem_with(built, None, n)
    }

    /// `theorem` over a status table and the marks the model is given.
    pub fn theorem_with(
        built: &'static Built,
        table: Option<(&[u8], &[mcui::Status])>,
        n: usize,
    ) -> Prover {
        let stage = built.stages.len() - 1;
        let mut w = Walker::at(built, table, stage, n);
        w.mirrored = false;
        let mut p = Prover {
            w,
            frames: 0,
            cases: BTreeMap::new(),
            masks: BTreeMap::new(),
            quiet_starts: 0,
            slow_frames: 0,
            busy_frames: 0,
            mark_title: Vec::new(),
            loud: false,
        };
        p.gate();
        p
    }

    /// `theorem`, then Why and the idle calls: the proof screen of `n`, settled.
    pub fn at(built: &'static Built, n: usize) -> Prover {
        let mut p = Prover::theorem(built, n);
        p.why();
        p.settle();
        p
    }

    /// `at` over the gate that keeps every open from showing a frame of its own, however large its views.
    pub fn at_quiet(built: &'static Built, n: usize) -> Prover {
        let mut p = Prover::theorem(built, n);
        p.gate();
        p.why();
        p.settle();
        p
    }

    /// The model's proof screen, when it is the open one.
    pub fn at_model(&self) -> Option<Where> {
        where_of(&self.w.list.ui)
    }

    /// F3 on the theorem screen: the app pushes the pending proof frame and the model's is compared.
    pub fn why(&mut self) {
        let list = &mut self.w.list;
        let depth = list.run.depth();
        assert_eq!(list.run.top_kind(), KIND_THEOREM);
        let before = list.shown();
        tap(list, F3);
        list.ui.press(Key::F3);
        list.log.push(Key::F3);
        let want = list.shown();
        self.mark_title = busy_title(&mut list.ui);
        assert_eq!(
            list.ui.depth(),
            (depth + 1).min(mcui::MAX_DEPTH),
            "the model pushed a screen"
        );
        list.run.shell.expect_model(before.clone(), want.clone());
        list.run.shell.expect_mask(Mask::Exact(0));
        let frame = list.run.next_blit();
        assert_eq!(want, before, "the model leaves the theorem screen up");
        same_frame("Why, quiet", &frame, &want);
        assert_eq!(list.run.top_kind(), KIND_PROOF, "the proof screen is open");
        assert_eq!(list.run.depth(), (depth + 1).min(mcui::MAX_DEPTH));
        self.frames += 1;
    }

    /// The idle calls: the model builds its view or is replaced by a notice, and the app's settled frame, the
    /// frame an idle call drew on its own, is the model's. Returns whether a frame was drawn.
    pub fn settle(&mut self) -> bool {
        self.w.list.run.shell.at_rest();
        self.w.list.run.shell.app.poke(GATE_COUNT, &[0]);
        self.w.list.run.run(20_000);
        let start = self.w.list.run.blits();
        self.w.list.run.shell.app.poke(GATE_COUNT, &[255]);
        let list = &mut self.w.list;
        let mut consumed = 0;
        let depth = list.ui.depth();
        let slow = list.run.byte("PVW_FLAGS") & 4 != 0;
        list.ui.set_slow(slow);
        let before = list.shown();
        list.ui.set_slow(true);
        let pending = list.shown();
        list.ui.set_busy(true);
        let busy = list.shown();
        list.ui.set_busy(false);
        list.ui.set_slow(slow);
        let drew = list.ui.idle();
        list.ui.set_slow(false);
        let want = list.shown();
        assert_eq!(
            list.ui.depth(),
            depth,
            "an idle call keeps the stack's depth"
        );
        if drew {
            let mut previous = before.clone();
            loop {
                list.run.reach_blit();
                let unsettled =
                    list.run.top_kind() == KIND_PROOF && list.run.byte("PVW_PHASE") != 0;
                let flags = list.run.byte("PVW_FLAGS");
                let (name, expected, mask) = if !unsettled {
                    ("settled", &want, Mask::Idle)
                } else {
                    assert_eq!(
                        flags & 4,
                        4,
                        "a frame before the view settled shows the pending frame"
                    );
                    if flags & 2 != 0 {
                        self.busy_frames += 1;
                        ("busy", &busy, Mask::Exact(0x01))
                    } else {
                        self.slow_frames += 1;
                        ("slow, pending", &pending, Mask::Idle)
                    }
                };
                list.run
                    .shell
                    .expect_model(previous.clone(), expected.clone());
                list.run.shell.expect_mask(mask);
                let frame = list.run.pass_blit();
                same_frame(name, &frame, expected);
                consumed += 1;
                self.frames += 1;
                if !unsettled {
                    break;
                }
                previous = expected.clone();
            }
        }
        list.run.run(20_000);
        list.run.run(300_000);
        assert_eq!(
            list.run.blits(),
            start + consumed,
            "no frame is drawn but the ones the model drew"
        );
        assert_eq!(list.run.depth(), list.ui.depth());
        drew
    }

    /// Taps `scan` and does the model's `key`; the frame the key draws, or none, is compared, then the idle calls
    /// settle a pending view. F1 draws nothing at the key and its settled frame is the idle call's.
    pub fn press(&mut self, scan: u8, key: Key) {
        self.press_with(scan, key, true);
    }

    /// `press` that leaves a pending view pending, in the app and the model, for a key to interrupt.
    pub fn press_pending(&mut self, scan: u8, key: Key) {
        self.press_with(scan, key, false);
    }

    /// Points the proof screen's idle slot at a gate in RAM that runs the real routine as many times as
    /// `allow` says and then answers SCR_STAY with carry set, so a key can be tapped between two idle calls. The
    /// gate sets the flag that says the mark is shown before each call, which makes the idle routine skip its
    /// account, so no view shows the pending frame or the mark unless a test calls `gate_loud`.
    pub fn gate(&mut self) {
        self.gate_with(true);
        self.w.list.run.shell.app.poke(GATE_COUNT, &[255]);
    }

    /// `gate` that leaves the account to the idle routine.
    pub fn gate_loud(&mut self) {
        self.gate_with(false);
    }

    fn gate_with(&mut self, quiet: bool) {
        self.loud = !quiet;
        let list = &mut self.w.list;
        let idle = list.run.shell.app.label("proof_idle");
        let [lo, hi] = idle.to_le_bytes();
        let [cl, ch] = GATE_COUNT.to_le_bytes();
        let [fl, fh] = list.run.shell.app.label("PVW_FLAGS").to_le_bytes();
        let [pl, ph] = list.run.shell.app.label("PVW_PHASE").to_le_bytes();
        let mut code = vec![0x3A, cl, ch, 0xB7, 0x28, 0x07, 0x3D, 0x32, cl, ch];
        if quiet {
            let zero = [
                0xE5, 0x3A, pl, ph, 0xB7, 0x28, 0x05, 0x21, fl, fh, 0xCB, 0xCE, 0xE1,
            ];
            code[5] = 7 + zero.len() as u8;
            code.extend(zero);
        }
        code.extend([0xC3, lo, hi, 0xAF, 0x37, 0xC9]);
        let app = &mut list.run.shell.app;
        app.poke(GATE, &code);
        let built = app.built;
        crate::shellrig::patch_idle(&mut app.m, built, KIND_PROOF, GATE);
    }

    /// Lets `calls` more idle calls run and waits until they have, the last one included.
    pub fn allow(&mut self, calls: u8) {
        let list = &mut self.w.list;
        list.run.shell.at_rest();
        list.run.shell.app.poke(GATE_COUNT, &[calls]);
        let mut spent = 0;
        while calls > 0 && list.run.shell.peek(GATE_COUNT, 1)[0] != 0 {
            list.run.run(1_000);
            spent += 1_000;
            assert!(spent < 100_000_000, "the idle calls never ran");
        }
        list.run.run(3_000_000);
    }

    /// The idle phase the app is in after each idle call: the phase before the first, then one for each call
    /// until the view is settled.
    pub fn phases(&mut self) -> Vec<u8> {
        let mut seen = vec![self.w.list.run.byte("PVW_PHASE")];
        for _ in 0..200 {
            self.allow(1);
            seen.push(self.w.list.run.byte("PVW_PHASE"));
            if *seen.last().unwrap() == 0 {
                return seen;
            }
        }
        panic!("the open never settled");
    }

    /// Taps `scan` and returns the phase the app was in when the shell handed the key to scr_key. The model does
    /// not see the key.
    pub fn tap_key(&mut self, scan: u8) -> u8 {
        let list = &mut self.w.list;
        let code = u16::from(code_of(scan));
        let before = list.run.scr_keys();
        list.run.press(scan);
        loop {
            list.run.run_to("scr_key", LIMIT);
            if list.run.m().regs().af >> 8 == code {
                break;
            }
            list.run.m().resume(1);
        }
        let seen = list.run.byte("PVW_PHASE");
        list.run.release(scan);
        let mut waited = 0;
        while list.run.scr_keys() == before && waited < 20_000 {
            list.run.m().resume(100);
            waited += 100;
        }
        assert_eq!(
            list.run.scr_keys(),
            before + 1,
            "{scan:02X} reached scr_key"
        );
        seen
    }

    fn press_with(&mut self, scan: u8, key: Key, settle: bool) {
        let was = self.at_model().filter(|w| !w.pending);
        let list = &mut self.w.list;
        list.run.run(20_000);
        let mut blits = list.run.blits();
        let (before, depth) = (list.shown(), list.ui.depth());
        let on_proof = list.run.top_kind() == KIND_PROOF;
        list.ui.press(key);
        list.log.push(key);
        let want = list.shown();
        if matches!(list.ui.state(), State::Proof { pending: true, .. }) {
            self.mark_title = busy_title(&mut list.ui);
        }
        let quiet = on_proof
            && want == before
            && matches!(list.ui.state(), State::Proof { pending: true, .. });
        let refit = on_proof && key == Key::F1;
        if quiet || refit {
            list.run.run(200_000);
            list.run.shell.at_rest();
            list.run.shell.app.poke(GATE_COUNT, &[0]);
            blits = list.run.blits();
        }
        tap(list, scan);
        let moved = matches!(key, Key::Up | Key::Down)
            .then(|| (was, where_of(&list.ui).filter(|w| !w.pending)))
            .and_then(|(was, now)| Some((was?, now?)))
            .filter(|(was, now)| was != now);
        let now_pending = matches!(list.ui.state(), State::Proof { pending: true, .. });
        if quiet {
            list.run.run(300_000);
            assert_eq!(
                list.run.blits(),
                blits,
                "{scan:02X}: a quiet start draws no frame"
            );
            same_frame(
                &format!("after {scan:02X}, the old picture"),
                &list.run.frame(),
                &want,
            );
            self.quiet_starts += 1;
        } else if refit {
            list.run.run(300_000);
            assert_eq!(list.run.blits(), blits, "F1 draws nothing at the key");
            let word = |list: &mut Lister, name: &str| {
                let at = list.run.shell.app.label(name);
                let b = list.run.peek(at, 2);
                usize::from(b[0]) | usize::from(b[1]) << 8
            };
            let line = list.run.shell.app.label("PVW_BUSY_LINE") as usize;
            assert_eq!(word(list, "PVW_COST"), 0, "F1 starts the account over");
            assert_eq!(list.run.byte("PVW_FLAGS") & 2, 0, "the mark is not up yet");
            let predicted = (24 * word(list, "PVW_TOK")) & 0xFFFF > line;
            list.run.shell.app.poke(GATE_COUNT, &[255]);
            list.run.reach_blit();
            let marked = list.run.byte("PVW_FLAGS") & 2 != 0;
            assert_eq!(
                marked,
                predicted && self.loud,
                "the mark comes when the refit's estimate passes the line"
            );
            let mut shown = before.clone();
            if marked {
                shown = marked_frame(&self.mark_title, &before);
                list.run.shell.expect_model(before.clone(), shown.clone());
                list.run.shell.expect_mask(Mask::Exact(0x01));
                let frame = list.run.pass_blit();
                same_frame("F1, the mark over the old picture", &frame, &shown);
                self.busy_frames += 1;
                self.frames += 1;
                list.run.reach_blit();
            }
            list.run.shell.expect_model(shown, want.clone());
            list.run.shell.expect_idle_frame();
            let frame = list.run.pass_blit();
            same_frame("F1, refit", &frame, &want);
            self.frames += 1;
        } else if want != before || list.ui.depth() != depth {
            list.run.shell.expect_model(before.clone(), want.clone());
            if let Some((was, now)) = &moved {
                let (mask, case) = proof_mask(was, now, &before, &want);
                if let Mask::Exact(rows) = mask {
                    *self.masks.entry(rows).or_default() += 1;
                }
                *self.cases.entry(case).or_default() += 1;
                list.run.shell.expect_mask(mask);
            }
            let frame = list.run.next_blit();
            same_frame(&format!("after {scan:02X}"), &frame, &want);
            self.frames += 1;
        } else {
            list.run.run(300_000);
            same_frame(
                &format!("after {scan:02X}, none drawn"),
                &list.run.frame(),
                &want,
            );
            assert_eq!(
                list.run.blits(),
                blits,
                "{scan:02X}: a key that changes nothing blits nothing"
            );
        }
        assert_eq!(list.run.depth(), list.ui.depth(), "after {scan:02X}: depth");
        let _ = now_pending;
        if settle && matches!(list.ui.state(), State::Proof { pending: true, .. }) {
            self.settle();
        }
    }

    /// The T-states the key `scan` and the draw and blit it asks for cost from the settled view, called directly on a
    /// snapshot that is put back, so the view and the model stay as they were; None when the key draws nothing.
    pub fn move_cost(&mut self, scan: u8) -> Option<u32> {
        let list = &mut self.w.list;
        list.run.shell.at_rest();
        let depth = list.run.depth() as u16;
        let app = &mut list.run.shell.app;
        let frame = app.label("SCR_STACK") + 16 * (depth - 1);
        let snapshot = app.m.snapshot();
        let patch = app.label("scr_patch");
        app.poke(patch, &[0]);
        let key = app.label("proof_key");
        let input = In {
            a: code_of(scan),
            hl: frame,
            ..In::default()
        };
        let done = app.timed(BASE, key, input);
        if done.status() != 1 {
            app.m.restore(&snapshot);
            return None;
        }
        let mut total = done.tstates;
        for routine in ["scr_draw", "far_ui_blit"] {
            let at = app.label(routine);
            total += app.timed(BASE, at, In::default()).tstates;
        }
        app.m.restore(&snapshot);
        Some(total)
    }

    /// The model's pending frame of the proof screen that is open, the one a slow open shows: a refresh or a pop to
    /// a proof screen draws it at once, the title alone, whatever the settled view was.
    pub fn pending_frame(&mut self) -> Vec<u8> {
        let list = &mut self.w.list;
        list.ui.set_slow(true);
        let frame = list.shown();
        list.ui.set_slow(false);
        frame
    }

    /// CLEAR from the screen above a settled proof screen: the app enters it again, so the frame at the key is
    /// the pending one (`pending`, taken when the screen was opened) and the idle calls then draw the model's
    /// settled frame, whole.
    pub fn pop_to_proof(&mut self, pending: &[u8]) {
        let list = &mut self.w.list;
        let (before, depth) = (list.shown(), list.ui.depth());
        list.run.shell.at_rest();
        list.run.shell.app.poke(GATE_COUNT, &[0]);
        tap(list, CLEAR);
        list.ui.press(Key::Clear);
        list.log.push(Key::Clear);
        assert_eq!(list.ui.depth(), depth - 1, "CLEAR pops");
        list.run.shell.expect_model(before, pending.to_vec());
        let frame = list.run.next_blit();
        self.pending_at_once("pop");
        let list = &mut self.w.list;
        same_frame("pop, pending", &frame, pending);
        assert_eq!(list.run.top_kind(), KIND_PROOF, "the proof screen is back");
        self.frames += 1;
        self.settle_again(pending);
    }

    /// After an enter that cannot trust the old picture the account is 0 and the frame is shown.
    fn pending_at_once(&mut self, at: &str) {
        let run = &mut self.w.list.run;
        let b = run.peek(run.shell.app.label("PVW_COST"), 2);
        assert_eq!(
            (run.byte("PVW_FLAGS") & 4, u16::from_le_bytes([b[0], b[1]])),
            (4, 0),
            "{at}: the pending frame is drawn at once"
        );
    }

    /// The idle calls of a proof screen the app entered again while the model's stayed settled: the frame the
    /// first one draws is the model's, every row sent, and nothing is drawn after it.
    pub fn settle_again(&mut self, pending: &[u8]) {
        let list = &mut self.w.list;
        list.run.shell.at_rest();
        list.run.shell.app.poke(GATE_COUNT, &[255]);
        let want = list.shown();
        list.run.shell.expect_model(pending.to_vec(), want.clone());
        list.run.shell.expect_idle_frame();
        let frame = list.run.next_blit();
        same_frame("settled again", &frame, &want);
        self.frames += 1;
        let list = &mut self.w.list;
        list.run.shell.finish_frame();
        let at = list.run.shell.app.label("ui_sent");
        assert_eq!(list.run.peek(at, 1)[0], 0xFF, "the settled frame is whole");
        list.run.run(20_000);
        let blits = list.run.blits();
        list.run.run(300_000);
        assert_eq!(list.run.blits(), blits, "nothing is drawn after it");
        assert_eq!(list.run.depth(), list.ui.depth());
        self.same_position("settled again");
    }

    /// An auto power down at the screen and the next key, a letter the screen ignores: the app enters again, draws
    /// the pending frame (`pending`, the model's), and the idle calls bring back the model's view when it has
    /// settled. `settled` says whether the model's screen is settled; when it is not, the model builds its view.
    pub fn power_down_and_wake(&mut self, pending: &[u8], settled: bool) {
        let list = &mut self.w.list;
        list.run.run(600_000);
        let before = list.shown();
        list.run.shell.power_down();
        list.run.shell.app.poke(GATE_COUNT, &[0]);
        list.run.shell.at_rest();
        list.run.shell.expect_model(before, pending.to_vec());
        tap(list, LETTER);
        let frame = list.run.next_blit();
        self.pending_at_once("wake");
        same_frame("wake, pending", &frame, pending);
        self.frames += 1;
        if settled {
            self.settle_again(pending);
        } else {
            self.settle();
        }
    }

    /// The app's frame holds the place, the selection, the highlight and the scroll the model's settled screen
    /// has.
    pub fn same_position(&mut self, at: &str) {
        let Some(now) = self.at_model() else {
            return;
        };
        assert!(!now.pending, "{at}: the model has settled");
        let frame = self.w.list.run.frames().last().unwrap().clone();
        assert_eq!(frame[0], KIND_PROOF, "{at}: the kind");
        let place = u64::from(frame[4]) | u64::from(frame[5]) << 8 | u64::from(frame[6]) << 16;
        assert_eq!(place + 1, now.place, "{at}: the place");
        assert_eq!(
            usize::from(frame[7]),
            now.selected,
            "{at}: the selected subgoal"
        );
        assert_eq!(frame[8] & 1 == 1, now.on_goal, "{at}: on the goal");
        let scroll = usize::from(u16::from_le_bytes([frame[9], frame[10]]));
        assert_eq!(scroll, now.scroll, "{at}: the scroll");
        assert_eq!(
            self.w.list.run.byte("PVW_PHASE"),
            0,
            "{at}: the screen has no phase left"
        );
    }
}
