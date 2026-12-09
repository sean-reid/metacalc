use crate::app::build;
use crate::realos::{Shown, libraries_model};
use crate::support::*;
use mcemu::{LCD_HEIGHT, LCD_WIDTH, Lcd, Machine, STUB_ROM, Stop};

const SLICE: u32 = 600_000;
const CLEAR: u8 = 0x0F;
const LIB_PAGE_ADDR: u16 = 0x9872;

type Keys = &'static [(&'static str, u8)];

/// Whether the screen is what the model's canvas draws for the app's Libraries screen with `library`.
fn shows_the_libraries_screen(lcd: &Lcd, library: Option<&[u8]>) -> bool {
    let want = libraries_model(library.map(|bytes| Shown::new("library", bytes)).as_ref());
    (0..LCD_HEIGHT).all(|y| (0..LCD_WIDTH).all(|x| lcd.pixel(x, y) == want.get(x, y)))
}

fn launched(file: &[u8], base: u8) -> Machine {
    let mut m = Machine::new(STUB_ROM).expect("stub ROM boots");
    m.install_app(file, base).expect("the app installs");
    m.launch(base).expect("the app launches");
    m
}

/// A key the Libraries screen ignores leaves the screen as it was, a key that opens a screen has CLEAR
/// close it, and CLEAR on the Libraries screen leaves. With no library the row is My proofs, which ENTER
/// and the first soft key leave alone, and the second and third soft keys open a notice and About. That each key is read and that
/// an ignored key draws nothing is shown by the app_pages tests.
fn assert_waits_for_clear_then_exits(m: &mut Machine, library: Option<&[u8]>) {
    assert_eq!(m.run_app(SLICE).stop, Stop::Limit);
    assert!(
        shows_the_libraries_screen(&m.lcd(), library),
        "the Libraries screen is on screen"
    );
    let ink = m.lcd().lit();
    assert!(ink > 100);
    let tap = |m: &mut Machine, name: &str, key: u8| {
        m.press_key(key);
        assert_eq!(m.run_app(SLICE).stop, Stop::Limit, "{name} down");
        m.release_key(key);
        assert_eq!(m.run_app(SLICE).stop, Stop::Limit, "{name} up");
    };
    let (quiet, opening): (Keys, Keys) = if library.is_some() {
        (
            &[("2nd", 0x36), ("up", 0x04)],
            &[("enter", 0x09), ("y=", 0x35)],
        )
    } else {
        (
            &[("2nd", 0x36), ("up", 0x04), ("enter", 0x09), ("y=", 0x35)],
            &[("window", 0x34), ("zoom", 0x33)],
        )
    };
    for &(name, key) in quiet {
        tap(m, name, key);
        assert!(
            shows_the_libraries_screen(&m.lcd(), library),
            "{name}: the screen is unchanged"
        );
    }
    for &(name, key) in opening {
        tap(m, name, key);
        assert!(
            !shows_the_libraries_screen(&m.lcd(), library),
            "{name}: a screen is open"
        );
        tap(m, "clear", CLEAR);
        assert!(
            shows_the_libraries_screen(&m.lcd(), library),
            "{name}: CLEAR closed the notice"
        );
    }
    m.press_key(CLEAR);
    assert_eq!(m.run_app(SLICE).stop, Stop::Exited);
}

#[test]
fn the_app_without_a_library_draws_its_libraries_screen_waits_for_clear_and_exits() {
    let app = build("run-five-pages", None);
    assert_eq!(app.pages.len(), 5);
    let mut m = launched(&app.file, 0x69);
    assert_waits_for_clear_then_exits(&mut m, None);
}

#[test]
fn the_app_with_a_library_does_the_same_and_leaves_its_library_page_in_ram() {
    let (_, library) = small_library();
    let app = build("run-multi-page", Some(&library));
    assert_eq!(app.pages.len(), 6);
    let mut m = launched(&app.file, 0x30);
    assert_waits_for_clear_then_exits(&mut m, Some(&library));
    assert_eq!(m.read_ram(LIB_PAGE_ADDR, 1), [0x30 - 5]);
}
