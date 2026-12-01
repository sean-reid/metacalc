//! A byte poked into the theorem screen's frame buffer or into the LCD's memory in a text row a partial
//! draw does not send fails the rig's checks and names the row: in a cursor-only move, and in a body-only
//! draw with the byte in row 0 or row 7. The same key with no byte passes.

use crate::app::UI_FRAME;
use crate::shellrig::*;
use crate::theorem_refuse::{cursor_mask, lefts_to_scroll, many, ready};
use crate::theorem_rig::*;
use mcui::Key;

const COLUMN: usize = 5;
const PIXEL: usize = 3;

/// A partial draw's key: the walker one key before it, the key, and the rows the blit sends.
struct Move {
    walker: Walker,
    scan: u8,
    key: Key,
    mask: u8,
}

fn cursor_only() -> Move {
    let (mut walker, scan, key, old, new) = ready();
    let crate::frame_rig::Mask::Exact(mask) = cursor_mask(&mut walker, old, new) else {
        unreachable!()
    };
    Move {
        walker,
        scan,
        key,
        mask,
    }
}

fn body_only() -> Move {
    let (built, n, _) = many();
    let lefts = lefts_to_scroll();
    let mut walker = Walker::at(built, None, 0, n);
    for _ in 1..lefts {
        assert!(walker.press(LEFT, Key::Left));
    }
    Move {
        walker,
        scan: LEFT,
        key: Key::Left,
        mask: 0x7E,
    }
}

/// The key after a byte in `frame_row` of the frame and one in `lcd_row` of the LCD's memory, and what
/// the checks said: None when it passed, else the failure's text.
fn key_after(mut mv: Move, frame_row: Option<usize>, lcd_row: Option<usize>) -> Option<String> {
    mv.walker.list.run.shell.finish_frame();
    for row in [frame_row, lcd_row].into_iter().flatten() {
        assert_eq!(mv.mask >> row & 1, 0, "row {row} is not in the move's mask");
    }
    if let Some(row) = frame_row {
        let at = UI_FRAME + ((8 * row + PIXEL) * 12 + COLUMN) as u16;
        let app = &mut mv.walker.list.run.shell.app;
        let was = app.peek(at, 1)[0];
        app.poke(at, &[!was]);
    }
    if let Some(row) = lcd_row {
        let m = &mut mv.walker.list.run.shell.app.m;
        let (y, x) = (8 * row + PIXEL, COLUMN);
        let lit = |m: &mut mcemu::Machine| {
            let lcd = m.lcd_ram();
            (0..8).fold(0u8, |b, i| (b << 1) | u8::from(lcd.pixel(x * 8 + i, y)))
        };
        let before = lit(m);
        for (port, value) in [
            (0x10, 0x20 | x as u8),
            (0x10, 0x80 | y as u8),
            (0x11, !before),
        ] {
            m.out_port(port, value);
            m.run_app(200);
        }
        assert_eq!(lit(m), !before, "the write reached the controller's memory");
    }
    let (scan, key) = (mv.scan, mv.key);
    let walker = &mut mv.walker;
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        walker.press(scan, key);
    }));
    caught
        .err()
        .map(|why| why.downcast_ref::<String>().cloned().unwrap_or_default())
}

fn rows_outside(mask: u8) -> Vec<usize> {
    let rows: Vec<usize> = (0..8).filter(|r| mask >> r & 1 == 0).collect();
    assert!(rows.contains(&0) && rows.contains(&7));
    rows
}

#[test]
fn the_same_keys_with_no_stray_byte_pass() {
    assert_eq!(key_after(cursor_only(), None, None), None);
    assert_eq!(key_after(body_only(), None, None), None);
}

#[test]
fn a_byte_in_the_frame_in_a_row_the_move_does_not_send_fails_the_forced_draw_check() {
    for (what, make) in [
        ("cursor only", cursor_only as fn() -> Move),
        ("body only", body_only),
    ] {
        let rows = rows_outside(make().mask);
        if what == "cursor only" {
            assert!(
                rows.iter().any(|r| (1..=6).contains(r)),
                "a body row the move leaves alone"
            );
        }
        for row in rows {
            let said = key_after(make(), Some(row), None)
                .unwrap_or_else(|| panic!("{what}: a stray byte in row {row} is found"));
            assert!(
                said.contains("a forced full draw makes another frame")
                    && said.contains(&format!("text row {row}")),
                "{what}, row {row}: {said}"
            );
        }
    }
}

#[test]
fn a_byte_in_the_lcd_in_a_row_the_move_does_not_send_fails_the_lcd_check() {
    for (what, make) in [
        ("cursor only", cursor_only as fn() -> Move),
        ("body only", body_only),
    ] {
        for row in rows_outside(make().mask) {
            let said = key_after(make(), None, Some(row))
                .unwrap_or_else(|| panic!("{what}: a stray byte in the LCD's row {row} is found"));
            assert!(
                said.contains("LCD's memory differs") && said.contains(&format!("text row {row}")),
                "{what}, row {row}: {said}"
            );
        }
    }
}
