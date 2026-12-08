//! What Open costs on the My proofs screen and the stack it uses: ENTER and F1 on a sound row with the formula drawing closed
//! and then open, and on each row that pushes a notice, called through the entry page's stub as the shell calls it, printed on
//! passing runs; the stack is asserted exactly and, on the reference OS, the T-states within 2%.

use crate::list_rig::Plant;
use crate::myp_rig::*;
use crate::rig::k;
use crate::screen::{KEY_ENTER, KEY_F1, PUSH, depth};

/// What a key measured: a name, T-states, stack bytes.
type Figure = (&'static str, u32, u16);

/// The frame the key pushed: Try with the number's low byte, or a notice of Try's table with the text's number.
fn pushed(s: &mut Screen) -> Vec<u8> {
    let at = s.c.app.label("scr_new");
    s.c.m().read_ram(at, 3)
}

fn key(s: &mut Screen, name: &'static str, scan: u8, want: [u8; 3]) -> Figure {
    let (answer, back) = s.key(scan);
    assert_eq!(answer, PUSH, "{name}: pushes");
    assert_eq!(pushed(s)[..], want, "{name}: the frame pushed");
    (name, back.tstates, depth(&back))
}

fn measure(real: bool) -> Vec<Figure> {
    let mut out = Vec::new();
    let try_frame = [11, 0, th(1) as u8];
    let mut s = open(real, &[sound(1, 3, false)]);
    s.enter();
    s.draw();
    out.push(key(&mut s, "ENTER, formulas closed", KEY_ENTER, try_frame));
    out.push(key(&mut s, "ENTER, formulas open", KEY_ENTER, try_frame));
    out.push(key(&mut s, "F1, formulas open", KEY_F1, try_frame));
    let rows: [(&'static str, Plant, u8); 4] = [
        (
            "an archived row",
            sound(1, 3, false).archived(),
            k("TYT_ARCHIVED") as u8,
        ),
        ("a changed row", changed(1), 11),
        ("a damaged row", damaged(1), 4),
        ("a foreign row", foreign(0x201), k("TYT_OPEN_FOREIGN") as u8),
    ];
    for (name, plant, text) in rows {
        let mut s = open(real, &[plant]);
        s.enter();
        s.draw();
        out.push(key(&mut s, name, KEY_ENTER, [2, 9, text]));
    }
    out
}

/// The stack each key uses, the caller's return address counted, on the stub OS and the reference OS.
const STACK: [(&str, u16, u16); 7] = [
    ("ENTER, formulas closed", 18, 18),
    ("ENTER, formulas open", 18, 18),
    ("F1, formulas open", 18, 18),
    ("an archived row", 14, 14),
    ("a changed row", 14, 14),
    ("a damaged row", 14, 14),
    ("a foreign row", 14, 14),
];

/// The figures on the reference OS at 6 MHz.
const TSTATES: [(&str, u32); 7] = [
    ("ENTER, formulas closed", 62_685),
    ("ENTER, formulas open", 60_769),
    ("F1, formulas open", 60_788),
    ("an archived row", 1_295),
    ("a changed row", 1_332),
    ("a damaged row", 1_353),
    ("a foreign row", 1_356),
];

fn check(real: bool) {
    let figures = measure(real);
    let os = if real {
        "the reference OS"
    } else {
        "the stub OS"
    };
    for f in &figures {
        println!(
            "{os}: {:<24} {:>8} T-states, {:>3} bytes of stack",
            f.0, f.1, f.2
        );
    }
    for (name, stub, reference) in STACK {
        let got = figures.iter().find(|f| f.0 == name).expect("measured").2;
        let want = if real { reference } else { stub };
        assert_eq!(got, want, "{name}: bytes of stack on {os}");
    }
    if real {
        for (name, want) in TSTATES {
            let got = figures.iter().find(|f| f.0 == name).expect("measured").1;
            assert!(
                u64::from(got.abs_diff(want)) * 50 <= u64::from(want),
                "{name}: {got} T-states against {want}, past 2%"
            );
        }
    }
}

#[test]
fn what_open_costs_on_the_stub_os() {
    check(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn what_open_costs_on_the_reference_os() {
    check(true);
}
