//! The proof screen on the stub OS next to the host model: a theorem's screen is opened, Why pushes the proof
//! screen, and every key goes to the app and the model. The pending frame is compared at the key and the settled
//! frame after the idle calls, through the frame rig, so checks a to e run at every frame.

use crate::app::*;
use crate::list_rig::*;
use crate::pw_rom::Ring;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::{Key, State};

pub const KIND_PROOF: u8 = 10;

/// The keys of the screen: the arrows, ENTER, RIGHT, LEFT, F1, F2, F3 and CLEAR as the model's press takes them.
pub const KEYS: [(u8, Key); 9] = [
    (UP, Key::Up),
    (DOWN, Key::Down),
    (ENTER, Key::Enter),
    (RIGHT, Key::Right),
    (LEFT, Key::Left),
    (F1, Key::F1),
    (F2, Key::F2),
    (F3, Key::F3),
    (CLEAR, Key::Clear),
];

/// The app and the model together on a proof screen.
pub struct Prover {
    pub w: Walker,
    pub frames: usize,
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

impl Prover {
    /// The theorem screen of assertion `n` on the last stage of `built`, opened by the list.
    pub fn theorem(built: &'static Built, n: usize) -> Prover {
        let stage = built.stages.len() - 1;
        let mut w = Walker::at(built, None, stage, n);
        w.mirrored = false;
        Prover { w, frames: 0 }
    }

    /// `theorem`, then Why and the idle calls: the proof screen of `n`, settled.
    pub fn at(built: &'static Built, n: usize) -> Prover {
        let mut p = Prover::theorem(built, n);
        p.why();
        p.settle();
        p
    }

    pub fn list(&mut self) -> &mut Lister {
        &mut self.w.list
    }

    /// The model's proof screen, when it is the open one.
    pub fn at_model(&self) -> Option<Where> {
        match self.w.list.ui.state() {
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
        assert_eq!(list.ui.depth(), depth + 1, "the model pushed a screen");
        list.run.shell.expect_model(before, want.clone());
        let frame = list.run.next_blit();
        same_frame("Why, pending", &frame, &want);
        assert_eq!(list.run.top_kind(), KIND_PROOF, "the proof screen is open");
        assert_eq!(list.run.depth(), depth + 1);
        self.frames += 1;
    }

    /// The idle calls: the model builds its view or is replaced by a notice, and the app's settled frame, the
    /// frame an idle call drew on its own, is the model's. Returns whether a frame was drawn.
    pub fn settle(&mut self) -> bool {
        let list = &mut self.w.list;
        let depth = list.ui.depth();
        let before = list.shown();
        let drew = list.ui.idle();
        let want = list.shown();
        assert_eq!(list.ui.depth(), depth, "an idle call keeps the stack's depth");
        if drew {
            list.run.shell.expect_model(before, want.clone());
            list.run.shell.expect_idle_frame();
            let frame = list.run.next_blit();
            same_frame("settled", &frame, &want);
            self.frames += 1;
        }
        let blits = list.run.blits();
        list.run.run(300_000);
        assert_eq!(list.run.blits(), blits, "nothing is drawn after the view settled");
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

    /// Runs until the app's idle phase is `phase`, then taps `scan` and returns the phase the app was in when the
    /// shell handed the key to scr_key. The model does not see the key.
    pub fn tap_in_phase(&mut self, phase: u8, scan: u8) -> u8 {
        let list = &mut self.w.list;
        let mut spent = 0;
        while list.run.byte("PS_PHASE") != phase {
            list.run.run(100);
            spent += 100;
            assert!(spent < 200_000_000, "the idle phase {phase} was never reached");
        }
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
        let seen = list.run.byte("PS_PHASE");
        list.run.release(scan);
        let mut waited = 0;
        while list.run.scr_keys() == before && waited < 20_000 {
            list.run.m().resume(100);
            waited += 100;
        }
        assert_eq!(list.run.scr_keys(), before + 1, "{scan:02X} reached scr_key");
        seen
    }

    fn press_with(&mut self, scan: u8, key: Key, settle: bool) {
        let list = &mut self.w.list;
        let blits = list.run.blits();
        let (before, depth) = (list.shown(), list.ui.depth());
        let on_proof = list.run.top_kind() == KIND_PROOF;
        tap(list, scan);
        list.ui.press(key);
        list.log.push(key);
        let want = list.shown();
        let now_pending = matches!(list.ui.state(), State::Proof { pending: true, .. });
        let refit = on_proof && key == Key::F1;
        if refit {
            list.run.shell.expect_model(before.clone(), want.clone());
            list.run.shell.expect_idle_frame();
            let frame = list.run.next_blit();
            same_frame("F1, refit", &frame, &want);
            self.frames += 1;
        } else if want != before || list.ui.depth() != depth {
            list.run.shell.expect_model(before.clone(), want.clone());
            let frame = list.run.next_blit();
            same_frame(&format!("after {scan:02X}"), &frame, &want);
            self.frames += 1;
        } else {
            list.run.run(300_000);
            same_frame(&format!("after {scan:02X}, none drawn"), &list.run.frame(), &want);
        }
        assert_eq!(list.run.depth(), list.ui.depth(), "after {scan:02X}: depth");
        let _ = (blits, now_pending);
        if settle && matches!(list.ui.state(), State::Proof { pending: true, .. }) {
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
        assert_eq!(usize::from(frame[7]), now.selected, "{at}: the selected subgoal");
        assert_eq!(frame[8] & 1 == 1, now.on_goal, "{at}: on the goal");
        let scroll = usize::from(u16::from_le_bytes([frame[9], frame[10]]));
        assert_eq!(scroll, now.scroll, "{at}: the scroll");
        assert_eq!(
            self.w.list.run.byte("PS_PHASE"),
            0,
            "{at}: the screen has no phase left"
        );
    }
}

/// The theorems of `bytes` the proof screen opens, by assertion number, and the model's refusal for the others.
pub fn theorems(bytes: &[u8]) -> Ring {
    Ring::of(bytes)
}
