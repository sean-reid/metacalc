//! The goal builder's room for a syntax axiom's shape: a library whose shape item is longer than the 15 bytes the builder
//! gives lib_shape is read as a refusal, so the goal is the ellipsis row and the bytes after R are not written. The
//! library's offset table is changed in the flash after it is open, and the section's length in the reader's state
//! block, so that the root's shape item is 200 bytes long. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_cands::{number, prepared};
use crate::try_pending::{PHASE, SETTLED, drain_scan, live_frame, next_try_blit};
use crate::try_screen::KIND_TRY;
use mcpack::library::{CHUNK, ENTRY_LEN, SHAPES, TRAILER_LEN, decode};
use mcui::Key;

/// The length the forged shape item has.
const FORGED: usize = 200;
/// What the bytes after R, which nothing writes, hold before the run.
const POISON: u8 = 0xA7;
/// The keys of the screen, with the notices dismissed and the Hyps view left again.
const KEYS: [u8; 12] = [F3, F1, F5, F1, F2, F2, DOWN, UP, RIGHT, LEFT, F4, CLEAR];

/// The offset of the shapes section, from the trailer's rows.
fn section_of(bytes: &[u8]) -> usize {
    let count = usize::from(bytes[bytes.len() - TRAILER_LEN]);
    let first = bytes.len() - TRAILER_LEN - count * ENTRY_LEN;
    (0..count)
        .map(|i| first + i * ENTRY_LEN)
        .find(|&at| bytes[at] == SHAPES)
        .map(|at| u32::from_le_bytes(bytes[at + 1..at + 5].try_into().unwrap()) as usize)
        .expect("the library has a shapes section")
}

/// The syntax index of the root of the goal `kl` is shown with, `( ch -> ch )`: the axiom named `wi`.
fn root_of(label: &str) -> usize {
    let lib = lib_of(crate::try_cands::built());
    let wanted = (0..lib.len())
        .find(|&i| lib.label(i) == label)
        .unwrap_or_else(|| panic!("no {label}"));
    let bytes = crate::try_cands::built().library.clone().unwrap();
    let trees = decode(&bytes).unwrap().sections.unwrap().trees.unwrap();
    trees
        .syntax
        .iter()
        .position(|s| s.assertion == wanted)
        .expect("a syntax axiom")
}

/// Makes the shape item of syntax axiom `index` `FORGED` bytes long, in the flash and in the state block: the offset that
/// ends it and the section's length.
fn forge(w: &mut Walker, index: usize) {
    let bytes = w.built.library.clone().unwrap();
    let section = section_of(&bytes);
    let at = section + 2 + 2 * index;
    let start = usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let end = usize::from(u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]));
    assert!(
        end - start < 15,
        "the shape is {} bytes before",
        end - start
    );
    let last = section + start + FORGED;
    assert!(last < bytes.len(), "the item lies inside the library");
    assert_eq!(
        (section + start) / CHUNK,
        (last - 1) / CHUNK,
        "the item stays in one chunk"
    );
    let (page, offset) = (LIBRARY_PAGE - (at >> 14) as u8, at & 0x3FFF);
    assert!(offset + 4 <= CHUNK, "the offsets are inside one page");
    let end = u16::try_from(start + FORGED).unwrap().to_le_bytes();
    let run = &mut w.list.run;
    run.m().load_flash(page, offset + 2, &end);
    let length = run.shell.app.label("ls_sh") + 3;
    let before = u16::from_le_bytes(run.peek(length, 2).try_into().unwrap());
    assert!(
        usize::from(before) < start + FORGED,
        "the section is shorter"
    );
    run.m().load_ram(length, &end);
}

/// What one run of the screen left: the goal's token length and rows, the three variables the builder's overflow reaches
/// first, the kind of every screen after each key, and the bytes after R.
struct Run {
    tlen: usize,
    rows: u8,
    vars: (usize, usize, u8),
    kinds: Vec<u8>,
    poison: Vec<u8>,
}

fn journey(real: bool, forged: bool) -> Run {
    let mut w = prepared(real, "kl", &[], (&[], &[]));
    if forged {
        forge(&mut w, root_of("wi"));
    }
    let (tail, vars) = {
        let app = &mut w.list.run.shell.app;
        (app.label("TY_R_END"), app.label("TRY_VARS"))
    };
    let (low, high) = (usize::from(tail), usize::from(vars));
    w.list.run.m().load_ram(tail, &vec![POISON; high - low]);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    w.tap(F4);
    for _ in 0..200 {
        next_try_blit(&mut w.list);
        if live_frame(&mut w)[PHASE] == SETTLED {
            break;
        }
    }
    assert_eq!(live_frame(&mut w)[PHASE], SETTLED, "the replay settles");
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    drain_scan(&mut w.list, "the open");
    let (tlen, rows) = (w.var16("TY_TLEN"), w.frame()[9]);
    let mut kinds = Vec::new();
    for key in KEYS {
        w.tap(key);
        kinds.push(w.list.run.top_kind());
    }
    let (base, num, goal) = (w.var16("TY_BASE"), w.var16("TY_NUM"), w.var("TY_GOAL"));
    let poison = w.list.run.peek(tail, high - low);
    Run {
        tlen,
        rows,
        vars: (base, num, goal),
        kinds,
        poison,
    }
}

fn the_goal_is_the_ellipsis_row_and_nothing_after_r_is_written(real: bool) {
    let control = journey(real, false);
    assert_ne!(
        control.tlen, 0,
        "the goal is drawn with the library as it is"
    );
    let forged = journey(real, true);
    assert_eq!((forged.tlen, forged.rows), (0, 1), "the ellipsis row");
    assert_eq!(forged.vars.1, number("kl"), "TY_NUM");
    assert_eq!(forged.vars.2, 0, "TY_GOAL");
    assert_eq!(forged.vars, control.vars, "TY_BASE, TY_NUM and TY_GOAL");
    assert_eq!(
        forged.poison,
        vec![POISON; forged.poison.len()],
        "the bytes after R"
    );
    assert_eq!(forged.kinds, control.kinds, "every key does what it does");
    assert_eq!(
        forged.kinds.iter().filter(|&&k| k == KIND_TRY).count(),
        control.kinds.iter().filter(|&&k| k == KIND_TRY).count()
    );
    assert!(forged.kinds.contains(&KIND_NOTICE), "{:?}", forged.kinds);
    assert!(forged.kinds.contains(&KIND_TRY), "{:?}", forged.kinds);
}

#[test]
fn try_shape_room_stub() {
    the_goal_is_the_ellipsis_row_and_nothing_after_r_is_written(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn try_shape_room_real() {
    the_goal_is_the_ellipsis_row_and_nothing_after_r_is_written(true);
}
