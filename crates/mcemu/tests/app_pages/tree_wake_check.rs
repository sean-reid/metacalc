//! What a power down does to the blocks the app keeps in saveSScreen, and what the first key after it puts back. The addresses
//! and sizes come from the build's label file.

use crate::realos::BASE;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_rig::{AT, BITS, TOP};
use crate::try_pending::live_frame_of;

/// The blocks of saveSScreen, the region and the size equate of each.
const BLOCKS: [(&str, &str); 6] = [
    ("UI_VARS", "UI_VARS_SIZE"),
    ("FM_SCRATCH", "FM_SCRATCH_SIZE"),
    ("APP_BUF", "APP_BUF_SIZE"),
    ("APP_STAGE", "APP_STAGE_SIZE"),
    ("TRY_VARS", "TRY_VARS_SIZE"),
    ("APP_SENTINEL", "APP_SENTINEL_SIZE"),
];

/// A block's place in RAM and its bytes when the snapshot was taken.
pub struct Block {
    pub name: &'static str,
    pub at: u16,
    pub before: Vec<u8>,
}

/// Every block's bytes as they stand.
pub fn snapshot(w: &mut Walker) -> Vec<Block> {
    BLOCKS
        .iter()
        .map(|&(name, size)| {
            let app = &w.list.run.shell.app;
            let (at, len) = (app.label(name), usize::from(app.label(size)));
            Block {
                name,
                at,
                before: w.list.run.peek(at, len),
            }
        })
        .collect()
}

fn var(w: &mut Walker, name: &str) -> u16 {
    w.list.run.shell.app.label(name)
}

/// The sentinel is armed when APP_SENTINEL holds the complement of the frame's byte at the same offset, which is what app_arm
/// stores after every blit and what the shell's check in app_wait compares.
pub fn armed(w: &mut Walker) -> bool {
    let (sentinel, frame) = w.list.run.shell.sentinel();
    let (s, f) = (
        w.list.run.peek(sentinel, 1)[0],
        w.list.run.peek(frame, 1)[0],
    );
    s == !f
}

/// The LCD controller's memory packed 8 pixels to a byte, as the OS copies the screen.
pub fn lcd_packed(w: &mut Walker) -> Vec<u8> {
    let lcd = w.list.run.m().lcd_ram();
    (0..64)
        .flat_map(|y| lcd.row(y).to_vec())
        .collect::<Vec<bool>>()
        .chunks(8)
        .map(|px| px.iter().fold(0u8, |b, &lit| (b << 1) | u8::from(lit)))
        .collect()
}

/// Fills with a pattern the stretch of `pixels` under any block the screen leaves blank, so that a wipe by those pixels is a
/// change in every block, and returns the names of the blocks it filled.
pub fn light_blanks(blocks: &[Block], pixels: &mut [u8]) -> Vec<&'static str> {
    let mut filled = Vec::new();
    for b in blocks {
        if b.name == "APP_STAGE" {
            let from = usize::from(b.at - SAVE_SCREEN);
            if pixels[from] == 0 || pixels[from + 1] == 0 {
                pixels[from..from + 2].fill(0xA5);
                filled.push("the staging tag");
            }
        }
        let from = usize::from(b.at - SAVE_SCREEN);
        let stretch = &mut pixels[from..from + b.before.len()];
        if stretch.iter().all(|&p| p == 0) {
            stretch.fill(0xA5);
            filled.push(b.name);
        }
    }
    filled
}

/// After a power down: the sentinel is not armed, every block holds the screen's pixels at its offsets in saveSScreen and
/// differs from the snapshot, and when `lit` those pixels are not blank where a block lies.
#[track_caller]
pub fn assert_wiped(w: &mut Walker, what: &str, blocks: &[Block], pixels: &[u8], lit: bool) {
    assert!(
        !armed(w),
        "{what}: the sentinel is armed after the power down"
    );
    for b in blocks {
        let now = w.list.run.peek(b.at, b.before.len());
        let from = usize::from(b.at - SAVE_SCREEN);
        let shown = &pixels[from..from + b.before.len()];
        assert!(
            !lit || shown.iter().any(|&p| p != 0),
            "{what}: the screen's pixels at {} are blank",
            b.name
        );
        assert_eq!(now, shown, "{what}: {} holds the pixels", b.name);
        assert_ne!(
            now, b.before,
            "{what}: {} differs from the snapshot",
            b.name
        );
    }
}

/// Runs to `stop`, a label on the app's page, and returns how many times scr_refresh was entered on the way, within `limit`.
#[track_caller]
pub fn run_counting_refresh(w: &mut Walker, stop: &str, limit: u32) -> u32 {
    let (refresh, stop_at) = (var(w, "scr_refresh"), var(w, stop));
    let m = w.list.run.m();
    let start = m.clock();
    let mut hits = 0;
    loop {
        match m.run_to_either(BASE, refresh, stop_at, limit) {
            mcemu::ReachedEither::First => {
                hits += 1;
                m.resume(1);
            }
            mcemu::ReachedEither::Second => return hits,
            mcemu::ReachedEither::Vector38 => {}
            mcemu::ReachedEither::Limit => panic!("the app never reached {stop} in {limit} T"),
        }
        assert!(
            m.clock().wrapping_sub(start) < limit,
            "the app never reached {stop} in {limit} T"
        );
    }
}

/// The frame the app has in the UI_FRAME buffer equals the LCD controller's memory, pixel by pixel.
#[track_caller]
pub fn lcd_holds(w: &mut Walker, what: &str, frame: &[u8]) {
    let packed = lcd_packed(w);
    assert_eq!(packed, frame, "{what}: the LCD's memory is the frame");
}

/// What the first frame after the wake's key leaves in the blocks, read once the blit is done and the shell is back at its idle
/// point. UI_VARS: the font pointer is the snapshot's (app_key sets it after every _GetKey), ui_dirty is 0 and ui_sent FFh
/// (the blit); the rest of the block is the canvas's scratch, rebuilt by each call. FM_SCRATCH holds nothing across calls and is
/// rebuilt by the draws that need it. APP_BUF is rebuilt by the refresh, its two bytes of the shell's, APP_ON and APP_HELD, are
/// set by the shell after app_key to 0 and 2. APP_STAGE's tag is clear, which the shell leaves for the refresh and no draw of
/// the Tree view sets again; the snapshot's tag is the one an earlier draw of another screen left. TRY_VARS and the scan are
/// rebuilt by the refresh, which enters the screen again. The sentinel is armed.
#[track_caller]
pub fn assert_restored(w: &mut Walker, what: &str, blocks: &[Block]) {
    assert!(armed(w), "{what}: the sentinel is armed again");
    let by = |n: &str| blocks.iter().find(|b| b.name == n).expect("the block");
    let ui = by("UI_VARS");
    let (fontp, dirty, sent) = (var(w, "ui_fontp"), var(w, "ui_dirty"), var(w, "ui_sent"));
    let at = |a: u16| usize::from(a - ui.at);
    let now = w.list.run.peek(fontp, 2);
    assert_eq!(
        now,
        ui.before[at(fontp)..at(fontp) + 2],
        "{what}: the font pointer is the one the screen had"
    );
    assert_eq!(w.list.run.peek(dirty, 1)[0], 0, "{what}: ui_dirty");
    assert_eq!(w.list.run.peek(sent, 1)[0], 0xFF, "{what}: ui_sent");
    let (on, held) = (var(w, "APP_ON"), var(w, "APP_HELD"));
    assert_eq!(w.list.run.peek(on, 1)[0], 0, "{what}: APP_ON");
    assert_eq!(w.list.run.peek(held, 1)[0], 2, "{what}: APP_HELD");
    let stage = by("APP_STAGE");
    assert_eq!(
        w.list.run.peek(stage.at, 2),
        [0, 0],
        "{what}: the staging tag is clear, as the shell leaves it for the refresh"
    );
}

/// The frame's bits of rows waiting, the cursor and the first row shown.
pub fn place_of(w: &mut Walker) -> (u8, u8, u8) {
    let live = live_frame_of(&mut w.list);
    (live[BITS], live[AT], live[TOP])
}
