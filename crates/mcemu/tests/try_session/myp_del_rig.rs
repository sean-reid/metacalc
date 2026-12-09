//! What the Del tests share: a My proofs screen over a population of variables on either OS, the snapshot of delete_rig with
//! the screen's own scratch left out, and the keys of the question for the app and the model together.

use crate::delete_rig::{self as dr, Item, State as Snap};
use crate::list_rig::Plant;
use crate::myp_rig::*;
use crate::rig::{Caller, k};
use crate::screen::{KEY_CLEAR, KEY_DOWN, KEY_ENTER, KEY_F1, KEY_F5, REDRAW, frame_at};
use mcui::Key;

/// The regions the screen on top draws and builds in, which the canvas and the strings change with every frame; EG_ITEM is an
/// overlay on FM_SCRATCH, which the list's label reads write.
pub const SCRATCH: [&str; 7] = [
    "APP_BUF",
    "APP_STAGE",
    "APP_STAGE_DATA",
    "FM_SCRATCH",
    "EG_ITEM",
    "UI_FRAME",
    "UI_VARS",
];

pub const ASKING: u8 = 0x81;
pub const LISTING: u8 = 0x80;
/// The notice frame Del and a refused Yes push: KIND_NOTICE, NOTICE_TRY and TYT_DEL_CHANGED.
pub fn changed_notice() -> [u8; 3] {
    [2, 9, k("TYT_DEL_CHANGED") as u8]
}

/// The app over `items`, made in this order, and the model holding `plants`; the frame is entered.
pub fn open_items(real: bool, items: &[Item], plants: &[Plant]) -> Screen {
    let mut c = if real {
        Caller::on_real_os(built())
    } else {
        Caller::boot(built())
    };
    dr::create_all(&mut c, real, items);
    let at = frame_at(&mut c);
    let mut frame = vec![KIND_MYPROOFS];
    frame.resize(16, 0);
    c.m().load_ram(at, &frame);
    let mut s = Screen {
        c,
        at,
        ui: model(plants),
    };
    s.enter();
    s
}

pub fn items_of(plants: &[Plant]) -> Vec<Item> {
    plants.iter().map(Item::proof).collect()
}

/// `dr::state` with the scratch regions and those of `also` zeroed.
pub fn snap(s: &mut Screen, also: &[&str]) -> Snap {
    let mut st = dr::state(&mut s.c);
    let starts: Vec<u16> = SCRATCH
        .iter()
        .chain(also)
        .map(|n| s.c.app.label(n))
        .collect();
    let mut hit = 0;
    for r in &mut st.regions {
        if starts.contains(&r.0) {
            r.1.fill(0);
            hit += 1;
        }
    }
    assert!(
        hit >= SCRATCH.len(),
        "the scratch regions are in the snapshot"
    );
    st
}

/// The key `scan` for the app and `key` for the model; the app's answer.
pub fn press(s: &mut Screen, scan: u8, key: Key) -> u8 {
    let (answer, _) = s.key(scan);
    s.ui.press(key);
    answer
}

pub fn down(s: &mut Screen, n: usize) {
    for _ in 0..n {
        assert_eq!(press(s, KEY_DOWN, Key::Down), REDRAW, "a move");
    }
}

/// The cursor's number from the frame.
pub fn number_at(s: &mut Screen) -> u16 {
    let b = s.bytes();
    u16::from_le_bytes([b[3], b[4]])
}

/// Moves down until the cursor is on `number`.
pub fn go_to(s: &mut Screen, number: u16) {
    for _ in 0..40 {
        if number_at(s) == number {
            return;
        }
        down(s, 1);
    }
    panic!("no row of number {number}");
}

/// The frame's mode and the question's words: byte 5, then bytes 6 to 9.
pub fn mode(s: &mut Screen) -> (u8, Vec<u8>) {
    let b = s.bytes();
    (b[5], b[6..10].to_vec())
}

pub fn pushed(s: &mut Screen) -> Vec<u8> {
    let at = s.c.app.label("scr_new");
    s.c.m().read_ram(at, 3)
}

/// F5 for both, the question drawn and compared with the model's, and the frame's words those of `plant`.
#[track_caller]
pub fn ask(s: &mut Screen, plant: &Plant, what: &str) {
    assert_eq!(press(s, KEY_F5, Key::F5), REDRAW, "{what}: Del asks");
    let want = [
        plant.bytes.len().to_le_bytes()[0],
        plant.bytes.len().to_le_bytes()[1],
        plant.bytes[14],
        plant.bytes[15],
    ];
    assert_eq!(
        mode(s),
        (ASKING, want.to_vec()),
        "{what}: the mode, the length and the sum word"
    );
    s.same_frame(&format!("{what}: the question"));
}

/// The three keys that answer No, with the model's.
pub const NO: [(u8, Key); 3] = [
    (KEY_F5, Key::F5),
    (KEY_ENTER, Key::Enter),
    (KEY_CLEAR, Key::Clear),
];

pub const YES: (u8, Key) = (KEY_F1, Key::F1);

/// `a` equals `b`, the first differing region named with its offsets, else the snapshots compared whole.
#[track_caller]
pub fn same_snap(a: &Snap, b: &Snap, what: &str) {
    assert_eq!(a.regions.len(), b.regions.len(), "{what}: the regions");
    for (x, y) in a.regions.iter().zip(&b.regions) {
        let diff: Vec<u16> = (0..x.1.len())
            .filter(|&i| x.1[i] != y.1[i])
            .map(|i| x.0 + i as u16)
            .collect();
        assert!(
            diff.is_empty(),
            "{what}: region {:04X}h changed at {diff:04X?}",
            x.0
        );
    }
    assert_eq!(a, b, "{what}: the snapshot");
}
