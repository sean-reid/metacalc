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
    static MASKS: RefCell<BTreeMap<(u8, u8), usize>> = const { RefCell::new(BTreeMap::new()) };
}

/// What a shell remembers between the frames it is checked on.
#[derive(Default)]
pub struct Notes {
    /// The model's frame the last check passed, the one before the key that drew the next frame.
    before: Option<Vec<u8>>,
    /// How many times scr_idle had been called when the last key reached scr_key.
    keyed: Option<u16>,
    /// The mask the next frame's blit must have sent, when it is not the screen's usual.
    mask: Option<Mask>,
    /// The model's frame before the key and after it, when the walk has them.
    model: Option<(Vec<u8>, Vec<u8>)>,
    full_next: bool,
    /// The refusals `Lister::fail_at` armed, by slot: the call that is refused.
    refusals: BTreeMap<usize, u8>,
    /// Whether a refusal could still decide a read when the last frame was decided.
    armed_last: bool,
    /// The frame number the forced draw was decided for and whether it runs.
    decided: Option<(u16, bool)>,
    last_forced: Option<u16>,
    pub counts: Counts,
}

/// What the checks of one shell did, a frame counted once however many times it is checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Frames checked.
    pub frames: usize,
    /// Frames the forced full draw was compared on (check c).
    pub forced: usize,
    /// Frames whose rows were bounded by a model frame before the key and after it (check d).
    pub bounded: usize,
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

    /// The `call`th call of the hook in `slot` is refused: a frame drawn while it can still decide a
    /// read, and the frame it was decided in, is not a function of the screen's state, so no forced full
    /// draw is compared with it.
    pub fn refusal_armed(&mut self, slot: usize, call: u8) {
        self.notes.refusals.insert(slot, call);
        self.notes.armed_last = true;
    }

    /// No refusal is armed any more; the forced draw is compared again from the next frame.
    pub fn clear_refusals(&mut self) {
        self.notes.refusals.clear();
        self.notes.armed_last = false;
    }

    /// What the frame checks of this shell have done.
    pub fn counts(&self) -> Counts {
        self.notes.counts
    }

    /// Whether some armed refusal has calls left before the one it refuses.
    fn refusal_pending(&mut self) -> bool {
        let slots: Vec<(usize, u8)> = self.notes.refusals.iter().map(|(&s, &c)| (s, c)).collect();
        slots.into_iter().any(|(slot, call)| {
            let at = crate::list_rig::FAIL_COUNTERS + 2 * slot as u16;
            let b = self.peek(at, 2);
            u16::from_le_bytes([b[0], b[1]]) < u16::from(call)
        })
    }

    /// Whether the forced draw runs for frame number `frame`: not while a refusal can still decide a
    /// read, nor on the frame the last one was decided in.
    fn forced_runs(&mut self, frame: u16) -> bool {
        if let Some((_, runs)) = self.notes.decided.filter(|&(n, _)| n == frame) {
            return runs;
        }
        let pending = self.refusal_pending();
        let runs = !(pending || self.notes.armed_last);
        self.notes.armed_last = pending;
        self.notes.decided = Some((frame, runs));
        runs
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

    /// A key has just reached scr_key: the frame drawn before scr_idle runs again is the key's.
    pub fn note_key(&mut self) {
        let idles = self.app.peek(IDLES, 2);
        self.notes.keyed = Some(u16::from_le_bytes([idles[0], idles[1]]));
    }

    /// The mask a frame of the top screen sends unless told otherwise: every row, except a frame the
    /// checking screen's idle routine drew on its own, which sends the rows it wrote. A frame is the key's
    /// when no call of scr_idle has run since the last key reached scr_key.
    fn usual_mask(&mut self) -> Mask {
        let idles = self.idle_calls();
        let after_key = self.notes.keyed == Some(idles);
        if self.top_kind() == KIND_CHECKING && !after_key {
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
        let found = self.try_check_done(what, model, mask).and_then(|()| {
            let frame = self.blits();
            self.try_forced_draw(what, frame)
        });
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
        let frame = self.blits() + 1;
        let forced = self.try_forced_draw(what, frame);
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
        if let Some((old, new)) = &bound {
            let changed = rows_differing(old, new);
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
            MASKS.with(|c| *c.borrow_mut().entry((kind, sent)).or_default() += 1);
            self.notes.counts.frames += 1;
            self.notes.counts.bounded += usize::from(bound.is_some());
        }
        self.notes.before = after;
        Ok(())
    }

    /// Whether the frame a full draw of the top screen makes, with scr_patch 0, is the frame in the
    /// buffer; the machine is put back exactly as it was.
    pub fn try_forced_draw(&mut self, what: &str, frame: u16) -> Result<(), Found> {
        if !FORCED.with(|f| f.get()) {
            return Ok(());
        }
        self.at_rest();
        if !self.forced_runs(frame) {
            return Ok(());
        }
        if self.notes.last_forced != Some(frame) {
            self.notes.last_forced = Some(frame);
            self.notes.counts.forced += 1;
        }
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
