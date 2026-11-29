//! What every walk checks after a frame the app drew, in one place: the frame is the model's, the LCD's
//! memory is the frame, the mask the blit sent covers every row the model changed and is the mask the
//! screen's rule gives, and a forced full draw makes the frame the app has.

use crate::app::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::ui_support::same_frame;
use mcemu::Reached;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::thread::LocalKey;

/// The most T-states the rig lets the machine run to finish a frame.
const FINISH: u32 = 60_000_000;
/// The frame is 8 text rows of 96 bytes.
const ROW_BYTES: usize = 96;
/// The bytes of app_arm's four instructions, and of the hook that replaces its first.
const ARM_LEN: u16 = 8;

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
    static FORCED: Cell<bool> = const { Cell::new(true) };
    static FUNNEL: Cell<bool> = const { Cell::new(true) };
    static ENTERED: Cell<usize> = const { Cell::new(0) };
    static BOUNDS: RefCell<(usize, usize)> = const { RefCell::new((0, 0)) };
    static MASKS: RefCell<BTreeMap<(u8, u8), usize>> = const { RefCell::new(BTreeMap::new()) };
}

/// What a shell remembers between the frames it is checked on.
#[derive(Default)]
pub struct Notes {
    /// The model's frame the last check passed, the one before the key that drew the next frame.
    before: Option<Vec<u8>>,
    /// The mask the next frame's blit must have sent, when it is not the screen's usual.
    mask: Option<Mask>,
    /// The model's frame before the key and after it, when the walk has them.
    model: Option<(Vec<u8>, Vec<u8>)>,
    full_next: bool,
    injected: bool,
}

/// Frames checked on this thread since the last `reset_mask_counts`, by the mask the blit sent.
pub fn mask_counts() -> BTreeMap<u8, usize> {
    MASKS.with(|c| {
        c.borrow()
            .iter()
            .fold(BTreeMap::new(), |mut all, (&(_, mask), n)| {
                *all.entry(mask).or_default() += n;
                all
            })
    })
}

/// `mask_counts` for the frames of the screens of one kind.
pub fn mask_counts_of(kind: u8) -> BTreeMap<u8, usize> {
    MASKS.with(|c| {
        c.borrow()
            .iter()
            .filter(|((k, _), _)| *k == kind)
            .map(|((_, mask), n)| (*mask, *n))
            .collect()
    })
}

/// Puts a switch back as it was when it goes out of scope, a panic included.
pub struct Switch {
    cell: &'static LocalKey<Cell<bool>>,
    was: bool,
}

impl Drop for Switch {
    fn drop(&mut self) {
        self.cell.with(|c| c.set(self.was));
    }
}

fn switch(cell: &'static LocalKey<Cell<bool>>, on: bool) -> Switch {
    Switch {
        cell,
        was: cell.with(|c| c.replace(on)),
    }
}

/// Turns the forced full draw of the frame checks on or off on this thread until the guard drops; it
/// starts on.
#[must_use]
pub fn set_forced_draw(on: bool) -> Switch {
    switch(&FORCED, on)
}

/// Turns the frame checks on or off on this thread until the guard drops; off, no check runs, takes a
/// snapshot or moves the machine. It starts on.
#[must_use]
pub fn set_funnel(on: bool) -> Switch {
    switch(&FUNNEL, on)
}

/// How many frame checks have started on this thread, whichever way they ended.
pub fn funnel_entries() -> usize {
    ENTERED.with(Cell::get)
}

fn enter_funnel() -> bool {
    let on = FUNNEL.with(Cell::get);
    ENTERED.with(|n| n.set(n.get() + usize::from(on)));
    on
}

/// Frames checked on this thread whose rows the blit sent were compared with the rows the model's frames
/// before and after the key differ in, and frames that had no model frame to compare.
pub fn bound_counts() -> (usize, usize) {
    BOUNDS.with(|c| *c.borrow())
}

/// Frames of one kind of screen by how much they sent: a move in view (some rows), scrolled by one
/// (rows 0 to 6) and everything (FFh).
#[derive(Debug, PartialEq, Eq)]
pub struct Kinds {
    pub view: usize,
    pub scrolled: usize,
    pub full: usize,
}

pub fn kinds_of(kind: u8) -> Kinds {
    let counts = mask_counts_of(kind);
    let at = |mask: u8| counts.get(&mask).copied().unwrap_or(0);
    let (scrolled, full) = (at(0x7F), at(0xFF));
    Kinds {
        view: counts.values().sum::<usize>() - scrolled - full,
        scrolled,
        full,
    }
}

pub fn reset_mask_counts() {
    BOUNDS.with(|c| *c.borrow_mut() = (0, 0));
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
    /// The next frame is the one a refresh after an auto power down draws: every row is sent whatever
    /// the key was.
    pub fn expect_refresh(&mut self) {
        self.notes.full_next = true;
    }

    /// The LCD's pixels packed 8 to a byte, which is what the OS copies over saveSScreen at an
    /// auto power down.
    pub fn lcd_bytes(&mut self) -> Vec<u8> {
        let lcd = self.app.m.lcd();
        (0..64)
            .flat_map(|y| lcd.row(y).to_vec())
            .collect::<Vec<bool>>()
            .chunks(8)
            .map(|px| px.iter().fold(0u8, |b, &lit| (b << 1) | u8::from(lit)))
            .collect()
    }

    /// What an auto power down does to the app's RAM: the screen's pixels land over saveSScreen, after
    /// the frame under way is done and the sentinel armed.
    pub fn power_down(&mut self) {
        self.finish_frame();
        let pixels = self.lcd_bytes();
        self.expect_refresh();
        self.at_rest();
        self.app.poke(SAVE_SCREEN, &pixels);
    }

    /// Reads of the library are made to fail inside the draws from now on, so a frame is not a function
    /// of the screen's state and a forced full draw is not compared with it.
    pub fn refusals_injected(&mut self) {
        self.notes.injected = true;
    }

    /// Reads of the library no longer fail inside the draws.
    pub fn clear_refusals(&mut self) {
        self.notes.injected = false;
    }

    /// The model's frame before the key that draws the next frame checked and after it.
    pub fn expect_model(&mut self, before: Vec<u8>, after: Vec<u8>) {
        self.notes.model = Some((before, after));
    }

    /// The next frame checked must have sent exactly `mask`.
    pub fn expect_mask(&mut self, mask: Mask) {
        self.notes.mask = Some(mask);
    }

    /// Whether this shell runs on the reference OS.
    fn on_real_os(&self) -> bool {
        self.app.driver != DRIVER
    }

    /// The mask a frame of the top screen sends unless told otherwise: every row, except the checking
    /// screen's own frames, which send the rows they wrote.
    fn usual_mask(&mut self) -> Mask {
        if self.top_kind() == KIND_CHECKING {
            Mask::Idle
        } else {
            Mask::Full
        }
    }

    /// Runs on until the frame the app has begun is done: the blit has returned and the shell has reached
    /// app_idle, after the sentinel is armed. Nothing runs when no frame is under way. A host
    /// call must not be made before this, since a partial blit points SP into the canvas's variables.
    pub fn finish_frame(&mut self) {
        let (blits, arms) = (self.blits(), self.arms());
        let arm = self.app.label("app_arm");
        let pc = self.app.m.pc();
        let arming = (arm..arm + ARM_LEN).contains(&pc);
        if blits == arms && !arming {
            return;
        }
        assert!(
            blits == arms + 1 || arming,
            "at most one frame is under way"
        );
        let idle = self.app.label("app_idle");
        let m = &mut self.app.m;
        let start = m.clock();
        loop {
            match m.run_to(BASE, idle, FINISH) {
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

    /// The checks after a frame whose blit is done, at a point where the machine may be run: the frame is
    /// `model` when given, the controller's memory is the frame, the mask sent is `mask`, every row the
    /// model changed is in it, and a forced full draw leaves the frame as it is. The machine, its clock
    /// included, ends as it was, or at the end of the reader, fm or kernel call it was inside.
    #[track_caller]
    pub fn check_frame(&mut self, what: &str, model: Option<&[u8]>, mask: Mask) {
        if let Err(Found(why)) = self.try_check_frame(what, model, mask) {
            panic!("{why}");
        }
    }

    /// `check_frame` that returns what it found instead of panicking.
    pub fn try_check_frame(
        &mut self,
        what: &str,
        model: Option<&[u8]>,
        mask: Mask,
    ) -> Result<(), Found> {
        if !enter_funnel() {
            return Ok(());
        }
        self.notes.full_next = false;
        let as_it_was = self.app.m.snapshot();
        self.finish_frame();
        let found = self
            .try_check_done(what, model, mask)
            .and_then(|()| self.try_forced_draw(what));
        self.app.m.restore(&as_it_was);
        self.at_rest();
        found
    }

    /// `try_check_frame` for the frame a blit is about to send, with the machine at the blit stub's first
    /// instruction: the blit is run to its end and the machine put back at the stub.
    pub fn try_check_at_blit(&mut self, what: &str) -> Result<(), Found> {
        if !enter_funnel() {
            return Ok(());
        }
        let at_stub = self.app.m.snapshot();
        let forced = self.try_forced_draw(what);
        let mask = self.frame_mask();
        let done = forced.and_then(|()| {
            self.finish_blit_from_stub();
            let model = self.notes.model.take();
            self.try_check_done_with(what, None, mask, model)
        });
        self.app.m.restore(&at_stub);
        done
    }

    /// The mask the frame about to be checked must have sent.
    fn frame_mask(&mut self) -> Mask {
        let told = self.notes.mask.take();
        if std::mem::take(&mut self.notes.full_next) {
            return Mask::Full;
        }
        told.unwrap_or_else(|| self.usual_mask())
    }

    /// Runs the machine from the blit stub to app_idle.
    fn finish_blit_from_stub(&mut self) {
        self.at_rest();
        let idle = self.app.label("app_idle");
        let m = &mut self.app.m;
        let start = m.clock();
        loop {
            match m.run_to(BASE, idle, FINISH) {
                Reached::Target => break,
                Reached::Vector38 => {}
                Reached::Limit => panic!("the blit never ended"),
            }
            assert!(
                m.clock().wrapping_sub(start) < FINISH,
                "the blit never ended"
            );
        }
    }

    fn try_check_done(
        &mut self,
        what: &str,
        model: Option<&[u8]>,
        mask: Mask,
    ) -> Result<(), Found> {
        let notes = self.notes.model.take();
        self.try_check_done_with(what, model, mask, notes)
    }

    fn try_check_done_with(
        &mut self,
        what: &str,
        model: Option<&[u8]>,
        mask: Mask,
        pair: Option<(Vec<u8>, Vec<u8>)>,
    ) -> Result<(), Found> {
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
        let after = pair
            .as_ref()
            .map(|(_, new)| new.clone())
            .or_else(|| model.map(<[u8]>::to_vec));
        let bound = match (pair, &after) {
            (Some(pair), _) => Some(pair),
            (None, Some(new)) => self.notes.before.clone().map(|old| (old, new.clone())),
            (None, None) => None,
        };
        match &bound {
            Some((old, new)) => {
                let changed = rows_differing(old, new);
                if changed & !sent != 0 {
                    return fail(format!(
                        "rows {changed:02X} changed and the blit sent {sent:02X}"
                    ));
                }
                BOUNDS.with(|c| c.borrow_mut().0 += 1);
            }
            None => BOUNDS.with(|c| c.borrow_mut().1 += 1),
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
            MASKS.with(|c| *c.borrow_mut().entry((kind, sent)).or_default() += 1);
        }
        self.notes.before = after;
        Ok(())
    }

    /// Whether the frame a full draw of the top screen makes, with scr_patch 0, is the frame in the
    /// buffer; the machine is put back exactly as it was.
    pub fn try_forced_draw(&mut self, what: &str) -> Result<(), Found> {
        if self.notes.injected || !FORCED.with(|f| f.get()) {
            return Ok(());
        }
        self.at_rest();
        let frame = self.app.m.read_ram(UI_FRAME, FRAME_LEN);
        let snapshot = self.app.m.snapshot();
        let patch = self.app.label("scr_patch");
        self.app.poke(patch, &[0]);
        let draw = self.app.label("scr_draw");
        if self.on_real_os() {
            self.app.timed(BASE, draw, In::default());
        } else {
            self.app.call(BASE, draw, In::default());
        }
        let forced = self.app.m.read_ram(UI_FRAME, FRAME_LEN);
        self.app.m.restore(&snapshot);
        match (0..64).find(|&y| forced[y * 12..(y + 1) * 12] != frame[y * 12..(y + 1) * 12]) {
            None => Ok(()),
            Some(y) => Err(Found(format!(
                "{what}: a forced full draw makes another frame: they differ in text row {}, pixel row {y}",
                y / 8
            ))),
        }
    }
}
