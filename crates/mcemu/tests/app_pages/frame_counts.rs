//! What the frame checks counted: frames by the mask their blit sent and the kind of screen, and how many
//! of them had a forced full draw and a model pair, for one shell and for the thread.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

/// The frame is 8 text rows of 96 bytes.
pub const ROW_BYTES: usize = 96;

thread_local! {
    static TOTALS: Cell<Counts> = const { Cell::new(Counts { frames: 0, forced: 0, bounded: 0, full: 0, idle: 0 }) };
    static LCD_CHECKS: RefCell<BTreeMap<u8, usize>> = const { RefCell::new(BTreeMap::new()) };
    static MASKS: RefCell<BTreeMap<(u8, u8), usize>> = const { RefCell::new(BTreeMap::new()) };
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
    /// Frames held to a mask of FFh.
    pub full: usize,
    /// Frames the test declared idle, held only to a mask that is not 0.
    pub idle: usize,
}

impl Counts {
    /// What was counted after `before`, which an earlier read of the same shell gave.
    pub fn since(self, before: Counts) -> Counts {
        Counts {
            frames: self.frames - before.frames,
            forced: self.forced - before.forced,
            bounded: self.bounded - before.bounded,
            full: self.full - before.full,
            idle: self.idle - before.idle,
        }
    }

    /// The counts of two shells together.
    pub fn plus(self, other: Counts) -> Counts {
        Counts {
            frames: self.frames + other.frames,
            forced: self.forced + other.forced,
            bounded: self.bounded + other.bounded,
            full: self.full + other.full,
            idle: self.idle + other.idle,
        }
    }

    /// Some frames had a forced draw and no more than were checked: at least `floor`, which is a little
    /// under what the walk measures.
    #[track_caller]
    pub fn assert_forced_at_least(self, what: &str, floor: usize) {
        println!("{what}: {self:?}");
        assert!(floor > 0, "{what}: the floor is not 0");
        assert!(
            self.forced >= floor && self.forced <= self.frames,
            "{what}: {} forced draws of {} frames, floor {floor}",
            self.forced,
            self.frames
        );
    }

    /// Every frame was bounded by a model pair and had a forced draw, and there were `frames` of them.
    #[track_caller]
    pub fn assert_every_frame_checked_both_ways(self, what: &str, frames: usize) {
        println!("{what}: {self:?}");
        assert_eq!(self.frames, frames, "{what}: frames checked");
        assert_eq!(
            self.bounded, frames,
            "{what}: frames bounded by a model pair"
        );
        assert_eq!(
            self.forced, frames,
            "{what}: frames with a forced full draw"
        );
    }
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

/// What every shell of this thread counted since the last `reset_mask_counts`.
pub fn thread_counts() -> Counts {
    TOTALS.with(Cell::get)
}

fn total(change: impl FnOnce(&mut Counts)) {
    TOTALS.with(|t| {
        let mut counts = t.get();
        change(&mut counts);
        t.set(counts);
    });
}

pub fn reset_mask_counts() {
    TOTALS.with(|t| t.set(Counts::default()));
    MASKS.with(|c| c.borrow_mut().clear());
}

/// The rows of the 8 text rows where two frames differ, as a mask.
pub fn rows_differing(a: &[u8], b: &[u8]) -> u8 {
    (0..8).fold(0, |m, r| {
        let row = r * ROW_BYTES..(r + 1) * ROW_BYTES;
        m | u8::from(a[row.clone()] != b[row]) << r
    })
}

/// Counts a frame of a screen of `kind` whose blit sent `sent`.
pub(crate) fn count_frame(kind: u8, sent: u8, bounded: bool, held: Held) {
    MASKS.with(|c| *c.borrow_mut().entry((kind, sent)).or_default() += 1);
    total(|c| {
        c.frames += 1;
        c.bounded += usize::from(bounded);
        c.full += usize::from(held == Held::Full);
        c.idle += usize::from(held == Held::Idle);
    });
}

/// How a counted frame's mask was held.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    Full,
    Idle,
    Other,
}

/// Counts a frame a forced full draw was compared on.
pub(crate) fn count_forced() {
    total(|c| c.forced += 1);
}

/// Frames this thread has checked against the LCD since the last `reset_lcd_checks`, by the kind of
/// the screen on top. A frame counts once, however many times it is checked.
pub fn lcd_checks() -> BTreeMap<u8, usize> {
    LCD_CHECKS.with(|c| c.borrow().clone())
}

/// Counts a frame checked against the LCD, by the kind of the screen on top.
pub fn count_lcd_check(kind: u8) {
    LCD_CHECKS.with(|c| *c.borrow_mut().entry(kind).or_default() += 1);
}

/// Starts counting the frames checked against the LCD again.
pub fn reset_lcd_checks() {
    LCD_CHECKS.with(|c| c.borrow_mut().clear());
}

/// Asserts that every kind in `kinds` had at least `floor(kind)` frames checked since the last reset, and
/// prints the counts.
pub fn assert_lcd_checks(
    what: &str,
    kinds: impl IntoIterator<Item = u8>,
    floor: impl Fn(u8) -> usize,
) {
    let got = lcd_checks();
    println!("{what}: frames checked against the LCD by kind {got:?}");
    for kind in kinds {
        let (n, want) = (got.get(&kind).copied().unwrap_or(0), floor(kind));
        assert!(want > 0, "{what}: kind {kind} has a floor");
        assert!(
            n >= want,
            "{what}: {n} frames of kind {kind} checked, floor {want}"
        );
    }
}

/// Asserts at the end of the test that at least `floor` frames of the thread had a forced full draw,
/// counted from now.
#[must_use]
pub struct ForcedFloor(usize);

pub fn expect_forced_at_least(floor: usize) -> ForcedFloor {
    reset_mask_counts();
    ForcedFloor(floor)
}

impl Drop for ForcedFloor {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            thread_counts().assert_forced_at_least("the test's frames", self.0);
        }
    }
}
