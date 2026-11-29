//! What every walk checks after a frame the app drew, in one place: the frame is the model's, the LCD's
//! memory is the frame, the mask the blit sent covers every row the model changed and is the mask the
//! screen's rule gives, and a forced full draw makes the frame the app has.

use crate::app::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::ui_support::same_frame;
use mcemu::Reached;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The most T-states the rig lets the machine run to finish a frame.
const FINISH: u32 = 60_000_000;
/// The frame is 8 text rows of 96 bytes.
const ROW_BYTES: usize = 96;

/// The mask the blit that sent a frame must have sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mask {
    /// Every row: FFh, which every screen's draw but a partial one sends.
    Full,
    /// A frame the app drew on its own, which may send only the rows it wrote: not 0.
    Idle,
    /// Exactly these rows, bit r for text row r.
    Exact(u8),
}

thread_local! {
    static MASKS: RefCell<BTreeMap<u8, usize>> = const { RefCell::new(BTreeMap::new()) };
    static BEFORE: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// Frames checked on this thread since the last `reset_mask_counts`, by the mask the blit sent.
pub fn mask_counts() -> BTreeMap<u8, usize> {
    MASKS.with(|c| c.borrow().clone())
}

pub fn reset_mask_counts() {
    MASKS.with(|c| c.borrow_mut().clear());
}

/// The rows of the 8 text rows where two frames differ, as a mask.
pub fn rows_differing(a: &[u8], b: &[u8]) -> u8 {
    (0..8).fold(0, |m, r| {
        let row = r * ROW_BYTES..(r + 1) * ROW_BYTES;
        m | u8::from(a[row.clone()] != b[row]) << r
    })
}

/// What `check_frame` found wrong, so a test can look for it.
#[derive(Debug)]
pub struct Found(pub String);

impl Shell {
    /// Whether this shell runs on the reference OS.
    fn on_real_os(&self) -> bool {
        self.app.driver != DRIVER
    }

    /// Runs on until the frame the app has begun is done: the blit has returned and the shell has reached
    /// app_arm. Nothing runs when the machine already stands there or no frame is under way. A host
    /// call must not be made before this, since a partial blit points SP into the canvas's variables.
    pub fn finish_frame(&mut self) {
        let (blits, arms) = (self.blits(), self.arms());
        let arm = self.app.label("app_arm");
        if blits == arms || self.app.m.pc() == arm {
            return;
        }
        assert_eq!(blits, arms + 1, "at most one frame is under way");
        let m = &mut self.app.m;
        let start = m.clock();
        loop {
            match m.run_to(BASE, arm, FINISH) {
                Reached::Target => break,
                Reached::Vector38 => {}
                Reached::Limit => panic!("the frame under way never ended"),
            }
            assert!(
                m.clock().wrapping_sub(start) < FINISH,
                "the frame under way never ended"
            );
        }
    }

    /// The checks after a frame: the machine runs out of the blit; the frame is `model` when given; the
    /// controller's memory is the frame; ui_dirty is 0; the mask sent is `mask`; every row where the
    /// last frame this thread checked and this one differ is in the mask; and a forced full draw leaves
    /// the frame as it is. The machine is where the checks found it, but at the end of the frame.
    #[track_caller]
    pub fn check_frame(&mut self, what: &str, model: Option<&[u8]>, mask: Mask) {
        if let Err(Found(why)) = self.try_check_frame(what, model, mask) {
            panic!("{why}");
        }
    }

    /// `check_frame` that returns what it found instead of panicking, for a test that makes a check fail.
    pub fn try_check_frame(
        &mut self,
        what: &str,
        model: Option<&[u8]>,
        mask: Mask,
    ) -> Result<(), Found> {
        self.finish_frame();
        let frame = self.frame();
        if let Some(model) = model {
            same_frame(what, &frame, model);
        }
        let (sent, dirty) = (self.app.label("ui_sent"), self.app.label("ui_dirty"));
        let (sent, dirty) = (self.peek(sent, 1)[0], self.peek(dirty, 1)[0]);
        let fail = |why: String| Err(Found(format!("{what}: {why}")));
        if dirty != 0 {
            return fail(format!("ui_dirty is {dirty:02X}"));
        }
        match mask {
            Mask::Full if sent != 0xFF => return fail(format!("ui_sent is {sent:02X}, not FF")),
            Mask::Idle if sent == 0 => return fail("the blit sent no row".into()),
            Mask::Exact(want) if sent != want => {
                return fail(format!("ui_sent is {sent:02X}, the rule gives {want:02X}"));
            }
            _ => {}
        }
        if let Some(before) = BEFORE.with(|b| b.borrow().clone()) {
            let changed = rows_differing(&before, &frame);
            if changed & !sent != 0 {
                return fail(format!(
                    "rows {changed:02X} changed and the blit sent {sent:02X}"
                ));
            }
        }
        let lcd = self.app.m.lcd_ram();
        let row = (0..64).find(|&y| {
            (0..96).any(|x| lcd.pixel(x, y) != (frame[y * 12 + x / 8] & (0x80 >> (x % 8)) != 0))
        });
        if let Some(y) = row {
            return fail(format!(
                "the LCD's memory differs from the frame in text row {}, pixel row {y}",
                y / 8
            ));
        }
        let drawn = self.blits();
        if self.checked != Some(drawn) {
            self.checked = Some(drawn);
            let kind = self.top_kind();
            crate::shellrig::count_lcd_check(kind);
            MASKS.with(|c| *c.borrow_mut().entry(sent).or_default() += 1);
        }
        if let Some(y) = self.forced_draw_differs(&frame) {
            return fail(format!(
                "a forced full draw makes another frame: they differ in text row {}, pixel row {y}",
                y / 8
            ));
        }
        BEFORE.with(|b| *b.borrow_mut() = Some(frame));
        Ok(())
    }

    /// The first pixel row where the frame a full draw of the top screen makes, with scr_patch 0, is not
    /// `frame`; the machine is put back exactly as it was.
    fn forced_draw_differs(&mut self, frame: &[u8]) -> Option<usize> {
        self.at_rest();
        let snapshot = self.app.m.snapshot();
        let patch = self.app.label("scr_patch");
        self.app.poke(patch, &[0]);
        let draw = self.app.label("scr_draw");
        let input = In::default();
        if self.on_real_os() {
            self.app.timed(BASE, draw, input);
        } else {
            self.app.call(BASE, draw, input);
        }
        let forced = self.app.m.read_ram(UI_FRAME, FRAME_LEN);
        self.app.m.restore(&snapshot);
        (0..64).find(|&y| forced[y * 12..(y + 1) * 12] != frame[y * 12..(y + 1) * 12])
    }
}
