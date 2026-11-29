//! The blitcheck probe on the reference OS: the screens it draws at both speeds with no difference,
//! and CLEAR from its first screen. Ignored, because it needs the reference ROM.

#[path = "common/blitcheck.rs"]
mod bk;
#[path = "common/keytables.rs"]
mod keytables;
#[path = "common/lcdcheck.rs"]
mod kit;
#[path = "common/osscreen.rs"]
mod osscreen;
#[path = "common/realos.rs"]
mod realos;

use bk::*;
use kit::SCAN_5;
use osscreen::*;
use realos::*;

fn refs(rows: &[String]) -> Vec<&str> {
    rows.iter().map(String::as_str).collect()
}

fn start() -> RealOs {
    let img = image_of_probe();
    let mut os = RealOs::boot(&img);
    os.tap(KEY_APPS, 150, 600);
    os.tap(KEY_2, 150, 300);
    os.run_ms(4000);
    os
}

fn image_of_probe() -> Vec<u8> {
    kit::image(PROBE).app
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_screens_show_no_difference_at_both_speeds_on_the_reference_os() {
    let home_speed = RealOs::boot(&image_of_probe()).m.in_port(0x20);
    let mut os = start();
    os.m.ram_page(1)[GRAPH_FLAGS] &= !1;
    let zero = [(0, 0, 0); CASES];
    let page = |s: char, from, to| lines(s, from, to, &zero);
    assert_screen(&mut os, "blitcheck", "6 first", &refs(&page('6', 0, 8)));
    os.tap(SCAN_5, 150, 300);
    os.run_ms(500);
    assert_screen(
        &mut os,
        "blitcheck",
        "6 second",
        &refs(&page2('6', 8, &zero, "any key")),
    );
    os.tap(SCAN_5, 150, 300);
    os.run_ms(4000);
    assert_screen(&mut os, "blitcheck", "F first", &refs(&page('F', 0, 8)));
    os.tap(SCAN_5, 150, 300);
    os.run_ms(500);
    let last = page2('F', 8, &zero, "any key");
    assert_screen(&mut os, "blitcheck", "F second", &refs(&last));
    os.tap(SCAN_5, 150, 300);
    os.run_ms(500);
    let rows = [
        "blitchck v1",
        "6MHz bad 000",
        "15MHz bad 000",
        "",
        "",
        "",
        "",
        "all 000 any key",
    ];
    assert_screen(&mut os, "blitcheck", "final", &rows);
    assert_eq!(os.m.in_port(0x20), 0, "the speed found is back");
    os.tap(SCAN_5, 150, 300);
    os.run_ms(1500);
    assert_blank_home(&mut os, "after blitcheck");
    assert_eq!(
        os.m.ram_page(1)[GRAPH_FLAGS] & 1,
        1,
        "graphDraw is set after the exit"
    );
    assert_eq!(os.m.in_port(0x20), home_speed, "the OS's own speed is back");
    assert_eq!((os.m.in_port(5), os.m.in_port(7)), (0, 0x81), "the banks");
}

#[test]
#[ignore = "needs the reference ROM image"]
fn clear_leaves_the_probe_from_its_first_screen_with_a_clean_home_screen_and_the_flag_set() {
    let home_speed = RealOs::boot(&image_of_probe()).m.in_port(0x20);
    let mut os = start();
    os.m.ram_page(1)[GRAPH_FLAGS] &= !1;
    let zero = [(0, 0, 0); CASES];
    assert_screen(
        &mut os,
        "blitcheck",
        "before clear",
        &refs(&lines('6', 0, 8, &zero)),
    );
    os.tap(KEY_CLEAR, 150, 300);
    os.run_ms(1500);
    assert_blank_home(&mut os, "after clear");
    assert_eq!(
        os.m.ram_page(1)[GRAPH_FLAGS] & 1,
        1,
        "graphDraw is set after the exit"
    );
    assert_eq!(os.m.in_port(0x20), home_speed);
}
