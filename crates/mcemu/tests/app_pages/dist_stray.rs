//! A scroll of the Dist screen rewrites text rows 1 to 6 of the frame and sends them: a byte poked into the
//! leaving row of the frame, or into the LCD's memory of any row sent, is gone after the key, while a byte
//! in a row the scroll does not redraw fails the rig's checks, as sections_partial.rs shows for sections.

use crate::app::UI_FRAME;
use crate::dist_lib::{self, SCROLL};
use crate::dist_more::scrolled_to;
use crate::dist_rig::*;
use crate::shellrig::*;
use mcui::Key;

/// The byte column the stray write is aimed at, and the pixel row within a text row.
const COLUMN: usize = 5;
const PIXEL: usize = 3;

/// Where a stray write goes: a text row of the frame, of the LCD's memory, or both.
#[derive(Clone, Copy, Default)]
struct Stray {
    frame: Option<usize>,
    lcd: Option<usize>,
}

/// The first row before a DOWN and before an UP, in the middle of the 16 rows.
const FROM_DOWN: usize = 4;
const FROM_UP: usize = 5;

fn frame_at(row: usize) -> u16 {
    UI_FRAME + ((8 * row + PIXEL) * 12 + COLUMN) as u16
}

/// One key on the screen of SCROLL after the writes of `stray`, and what its checks said: None when it
/// passed, else the failure's text.
fn key_after(down: bool, stray: Stray) -> Option<String> {
    let built = dist_lib::built();
    let mut walker = scrolled_to(built, SCROLL, if down { FROM_DOWN } else { FROM_UP });
    walker.list.run.shell.finish_frame();
    if let Some(row) = stray.frame {
        let at = frame_at(row);
        let was = walker.list.run.shell.app.peek(at, 1)[0];
        walker.list.run.shell.app.poke(at, &[!was]);
    }
    if let Some(row) = stray.lcd {
        let m = &mut walker.list.run.shell.app.m;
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
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if down {
            press(&mut walker, DOWN, Key::Down);
        } else {
            press(&mut walker, UP, Key::Up);
        }
    }));
    caught
        .err()
        .map(|why| why.downcast_ref::<String>().cloned().unwrap_or_default())
}

/// The text rows the scroll leaves, enters and shifts: (leaving, entering) before the key.
fn rows(down: bool) -> (usize, usize) {
    if down { (1, 6) } else { (6, 1) }
}

#[test]
fn a_scroll_with_no_stray_write_passes_both_ways() {
    for down in [true, false] {
        assert_eq!(key_after(down, Stray::default()), None, "down {down}");
    }
}

#[test]
fn a_byte_in_the_leaving_row_of_the_frame_and_in_the_lcd_rows_the_blit_sends_is_gone_after_the_key()
{
    for down in [true, false] {
        let (leaving, entering) = rows(down);
        for (what, stray) in [
            (
                "the frame's leaving row",
                Stray {
                    frame: Some(leaving),
                    lcd: None,
                },
            ),
            (
                "the LCD's leaving row",
                Stray {
                    frame: None,
                    lcd: Some(leaving),
                },
            ),
            (
                "the LCD's entering row",
                Stray {
                    frame: None,
                    lcd: Some(entering),
                },
            ),
            (
                "both of the entering row's places in the LCD and the leaving row of the frame",
                Stray {
                    frame: Some(leaving),
                    lcd: Some(entering),
                },
            ),
        ] {
            assert_eq!(key_after(down, stray), None, "down {down}: {what}");
        }
    }
}

#[test]
fn a_byte_in_the_frame_the_scroll_does_not_redraw_fails_the_forced_draw_check_in_the_row_it_ends_in()
 {
    for down in [true, false] {
        let (_, entering) = rows(down);
        let moved = |row: usize| if down { row - 1 } else { row + 1 };
        let middle = 3;
        for (what, from, ends) in [
            ("the title row", 0, 0),
            ("the soft keys row", 7, 7),
            ("a row the scroll shifts", middle, moved(middle)),
            (
                "the entering row, whose old ink is shifted",
                entering,
                moved(entering),
            ),
        ] {
            let said = key_after(
                down,
                Stray {
                    frame: Some(from),
                    lcd: None,
                },
            )
            .unwrap_or_else(|| panic!("down {down}: a stray byte in {what} is found"));
            assert!(
                said.contains("a forced full draw makes another frame")
                    && said.contains(&format!("text row {ends}")),
                "down {down}, {what}, ends in row {ends}: {said}"
            );
        }
    }
}

#[test]
fn a_byte_in_the_lcd_in_a_row_the_blit_does_not_send_fails_the_lcd_check_and_names_the_row() {
    for down in [true, false] {
        for row in [0, 7] {
            let said = key_after(
                down,
                Stray {
                    frame: None,
                    lcd: Some(row),
                },
            )
            .unwrap_or_else(|| panic!("down {down}: a stray byte in the LCD's row {row} is found"));
            assert!(
                said.contains("LCD's memory differs") && said.contains(&format!("text row {row}")),
                "down {down}, row {row}: {said}"
            );
        }
    }
}
