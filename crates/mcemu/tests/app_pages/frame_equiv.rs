//! The frame checks leave the machine as an unchecked walk has it: one scripted walk over the sections
//! screen, the list and the theorem screen, run with the forced full draw and without it, ends with the
//! same registers, clock, RAM, LCD memory, port reads and LCD port accesses.

use crate::frame_rig::{Mask, bound_counts, mask_counts, reset_mask_counts, set_forced_draw};
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::Walker;
use mcui::Key;

#[derive(PartialEq, Debug)]
struct Ended {
    regs: mcemu::Regs,
    clock: u32,
    ram: Vec<u8>,
    pages: [Vec<u8>; 2],
    lcd: Vec<bool>,
    ports: Vec<u8>,
    lcd_trace: Vec<mcemu::LcdAccess>,
    blits: u16,
}

fn walk(forced: bool) -> Ended {
    set_forced_draw(forced);
    let mut walker = Walker::on_list(rich(), None, 5);
    walker.list.run.shell.app.m.trace_lcd(true);
    walker.goto(30);
    let list = &mut walker.list;
    list.open_sections();
    for (scan, key) in [
        (DOWN, Key::Down),
        (DOWN, Key::Down),
        (DOWN, Key::Down),
        (DOWN, Key::Down),
        (DOWN, Key::Down),
        (DOWN, Key::Down),
        (DOWN, Key::Down),
        (UP, Key::Up),
        (UP, Key::Up),
        (RIGHT, Key::Right),
        (DOWN, Key::Down),
        (LEFT, Key::Left),
        (UP, Key::Up),
    ] {
        assert!(list.sections_key(scan, key), "the cursor moves");
    }
    list.leave(CLEAR, Key::Clear);
    walker.open();
    walker.press(DOWN, Key::Down);
    let shell = &mut walker.list.run.shell;
    shell.finish_frame();
    shell.at_rest();
    let m = &mut shell.app.m;
    let lcd = m.lcd_ram();
    let ended = Ended {
        regs: m.regs(),
        clock: m.clock(),
        ram: m.read_ram(0x8000, 0x8000),
        pages: [m.ram_page(0).to_vec(), m.ram_page(1).to_vec()],
        lcd: (0..64).flat_map(|y| lcd.row(y).to_vec()).collect(),
        ports: (0..8).map(|p| m.in_port(p)).collect(),
        lcd_trace: m.take_lcd_trace(),
        blits: shell.blits(),
    };
    set_forced_draw(true);
    ended
}

#[test]
fn a_walk_with_the_forced_full_draw_ends_as_one_without_it() {
    reset_mask_counts();
    let with = walk(true);
    let masks = mask_counts();
    let (bounded, unbounded) = bound_counts();
    println!("{bounded} frames bounded by the model's frames, {unbounded} with no model frame");
    assert!(
        bounded > 20,
        "{bounded} frames of the walk have the model's rows to cover"
    );
    let without = walk(false);
    assert!(
        masks.len() >= 3 && masks.contains_key(&0xFF) && masks.contains_key(&0x7F),
        "the walk drew full, scrolled and in view frames: {masks:02X?}"
    );
    assert!(with.blits > 20, "{} frames drawn", with.blits);
    assert_eq!(with.blits, without.blits, "frames drawn");
    assert_eq!(with.regs, without.regs, "registers");
    assert_eq!(with.clock, without.clock, "clock");
    assert!(with.ram == without.ram, "RAM at 8000h to FFFFh");
    assert!(with.pages == without.pages, "RAM pages 0 and 1");
    assert!(with.lcd == without.lcd, "LCD memory");
    assert_eq!(with.ports, without.ports, "ports 0 to 7 read back");
    assert!(
        with.lcd_trace == without.lcd_trace,
        "the LCD's port accesses"
    );
    assert!(
        with.lcd_trace.len() > 10_000,
        "{} LCD port accesses",
        with.lcd_trace.len()
    );
}

/// The check of a frame of the screen on top with its usual mask, after `ui_sent` is made `sent`.
fn found_after_poking_sent(walker: &mut Walker, sent: u8) -> Option<String> {
    let shell = &mut walker.list.run.shell;
    shell.finish_frame();
    let at = shell.app.label("ui_sent");
    shell.app.poke(at, &[sent]);
    shell
        .try_check_frame("a frame", None, Mask::Full)
        .err()
        .map(|found| found.0)
}

#[test]
fn a_frame_of_the_list_or_the_theorem_screen_that_sent_fewer_than_all_eight_rows_fails_the_check() {
    let mut walker = Walker::on_list(rich(), None, 5);
    assert_eq!(found_after_poking_sent(&mut walker, 0xFF), None, "the list");
    let said = found_after_poking_sent(&mut walker, 0x7F).expect("a partial frame on the list");
    assert!(said.contains("ui_sent is 7F, not FF"), "{said}");
    walker.goto(30);
    walker.open();
    assert_eq!(
        found_after_poking_sent(&mut walker, 0xFF),
        None,
        "the theorem"
    );
    let said = found_after_poking_sent(&mut walker, 0x07).expect("a partial frame on the theorem");
    assert!(said.contains("ui_sent is 07, not FF"), "{said}");
}
