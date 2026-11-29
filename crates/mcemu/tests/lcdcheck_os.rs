//! The lcdcheck probe on the reference OS: the screens it draws and what it reports across the OS's
//! own key waits, with and without bytes the test writes to the LCD and plotSScreen meanwhile.

#[path = "common/keytables.rs"]
mod keytables;
#[path = "common/lcdcheck.rs"]
mod kit;
#[path = "common/osscreen.rs"]
mod osscreen;
#[path = "common/realos.rs"]
mod realos;

use kit::*;
use osscreen::*;
use realos::*;

fn pass_screen(speed: &str, in20: u8) -> Vec<String> {
    [
        format!("lcdchk v1 {speed}"),
        "d01 00768 00000".into(),
        "d23 00000 00000".into(),
        "dtot 00000".into(),
        "c01 00013 00013".into(),
        "c23 00000 00000".into(),
        "ctot 00013".into(),
        format!("any key in20={in20:02X}"),
    ]
    .to_vec()
}

fn case_screen(name: &str, key: u8, slots: [&str; 4]) -> Vec<String> {
    let mut rows = vec![format!("key {name} k={key:02X}")];
    for (label, slot) in ["pre ", "lcd ", "plt ", "r7  "].iter().zip(slots) {
        rows.push(format!("{label}{slot}"));
    }
    rows.extend(["".into(), "".into(), "any key".into()]);
    rows
}

fn refs(rows: &[String]) -> Vec<&str> {
    rows.iter().map(String::as_str).collect()
}

fn word(os: &mut RealOs, img: &Image, name: &str) -> Vec<u8> {
    let at = usize::from(img.label(name)) - 0x8000;
    os.ram(at, 4)
}

fn start() -> (RealOs, Image) {
    let img = image(PROBE);
    let mut os = RealOs::boot(&img.app);
    os.tap(KEY_APPS, 150, 600);
    os.tap(KEY_2, 150, 300);
    os.run_ms(3000);
    (os, img)
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_pass_screens_show_what_the_reference_os_gives_at_both_speeds() {
    let (mut os, img) = start();
    assert_screen(
        &mut os,
        "lcdcheck",
        "pass 6",
        &refs(&pass_screen("6MHz", 0)),
    );
    assert_eq!(os.ram(usize::from(img.label("S_SPEED0")) - 0x8000, 1), [0]);
    os.tap(SCAN_5, 150, 300);
    os.run_ms(3000);
    assert_screen(
        &mut os,
        "lcdcheck",
        "pass 15",
        &refs(&pass_screen("15MHz", 1)),
    );
    assert_eq!(os.m.in_port(0x20), 0, "the speed found is back");
}

#[test]
#[ignore = "needs the reference ROM image"]
fn the_cases_show_the_pattern_and_the_prompt_and_report_the_bytes_written_during_the_waits() {
    let img = image(PROBE);
    let mut os = RealOs::boot(&img.app);
    let home_speed = os.m.in_port(0x20);
    os.m.ram_page(1)[GRAPH_FLAGS] &= !1;
    os.tap(KEY_APPS, 150, 600);
    os.tap(KEY_2, 150, 300);
    os.run_ms(3000);
    assert_eq!(os.m.in_port(0x20), 0, "the OS starts an app at 6 MHz");
    assert_eq!(
        os.m.ram_page(1)[GRAPH_FLAGS] & 1,
        0,
        "graphDraw is clear while the probe runs"
    );
    os.tap(SCAN_5, 150, 300);
    os.run_ms(3000);
    os.tap(SCAN_5, 150, 300);
    os.run_ms(1500);
    let contrast = os.ram(CONTRAST, 1);
    let frame = pattern();
    let i = usize::from(SCAN_5) - 1;
    let codes = [
        keytables::PLAIN[i],
        keytables::SECOND[i],
        keytables::ALPHA[i],
    ];
    let prompts = ["press 5", "2nd then 5", "ALPHA then 5"];
    let names = ["plain", "2nd", "alpha"];
    let at = |row: usize, col: usize| row * STRIDE + col;
    let results = [
        ["000 r-- c--", "001 r10 c03", "000 r-- c--", "000 r-- c--"],
        ["000 r-- c--", "000 r-- c--", "002 r00 c00", "000 r-- c--"],
        ["000 r-- c--", "001 r55 c11", "000 r-- c--", "002 r56 c00"],
    ];
    for case in 0..3 {
        let screen = os.packed_screen();
        assert_eq!(
            &screen[..COMPARED],
            &frame[..COMPARED],
            "case {case}: the pattern is on the LCD"
        );
        assert!(
            text(&mut os)[7].starts_with(prompts[case]),
            "case {case}: the prompt"
        );
        match case {
            0 => poke_lcd(&mut os.m, 10, 3, !pat(at(10, 3))),
            1 => {
                for off in [at(0, 0), at(55, 11)] {
                    let bytes = [!pat(off)];
                    os.m.load_ram(img.label("UI_FRAME") + off as u16, &bytes);
                }
            }
            _ => {
                poke_lcd(&mut os.m, 55, 11, !pat(at(55, 11)));
                poke_lcd(&mut os.m, 56, 0, !pat(at(56, 0)));
                poke_lcd(&mut os.m, 63, 11, !pat(at(63, 11)));
            }
        }
        match case {
            1 => os.tap(SCAN_2ND, 150, 300),
            2 => os.tap(SCAN_ALPHA, 150, 300),
            _ => {}
        }
        os.tap(SCAN_5, 150, 300);
        os.run_ms(1000);
        let rows = case_screen(names[case], codes[case], results[case]);
        assert_screen(&mut os, "lcdcheck", &format!("case {case}"), &refs(&rows));
        let pre = word(&mut os, &img, "S_PRE");
        assert_eq!(Slot::from(&pre), NONE);
        os.tap(SCAN_5, 150, 300);
        os.run_ms(1500);
    }
    assert_blank_home(&mut os, "after the probe");
    assert_eq!(
        os.m.ram_page(1)[GRAPH_FLAGS] & 1,
        1,
        "graphDraw is set after the exit"
    );
    assert_eq!(os.ram(CONTRAST, 1), contrast, "the contrast");
    assert_eq!(os.m.in_port(0x20), home_speed, "the OS's own speed is back");
    assert_eq!((os.m.in_port(5), os.m.in_port(7)), (0, 0x81), "the banks");
}

#[test]
#[ignore = "needs the reference ROM image"]
fn clear_leaves_the_probe_from_its_first_screen_with_a_clean_home_screen_and_the_flag_set() {
    let img = image(PROBE);
    let mut os = RealOs::boot(&img.app);
    let home_speed = os.m.in_port(0x20);
    os.m.ram_page(1)[GRAPH_FLAGS] &= !1;
    os.tap(KEY_APPS, 150, 600);
    os.tap(KEY_2, 150, 300);
    os.run_ms(3000);
    assert_screen(
        &mut os,
        "lcdcheck",
        "before clear",
        &refs(&pass_screen("6MHz", 0)),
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
