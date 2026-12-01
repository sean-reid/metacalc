use crate::mirror::Mirror;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::Catalog;
use mcpack::mm::Grammar;

/// Port 7 at 82h to 87h maps the emulator's one spare page at 8000h, the page port 5 maps at
/// C000h when it holds 2 to 7, so BE00h and FE00h are one byte; at 81h they are two.
#[test]
fn bank_b_and_bank_c_are_one_page_when_port_7_holds_a_spare_page() {
    let mut rig = Rig::new();
    rig.m.out_port(5, CALLER_PORT5);
    for (port7, one_page) in [
        (0x81, false),
        (0x82, true),
        (0x84, true),
        (0x85, true),
        (0x87, true),
    ] {
        rig.m.out_port(7, port7);
        rig.poke(0xBE10, &[0x11]);
        rig.poke(0xFE10, &[0x22]);
        let (b, c) = (rig.peek(0xBE10, 1)[0], rig.peek(0xFE10, 1)[0]);
        assert_eq!(
            b == c,
            one_page,
            "port 7 at {port7:02X}: {b:02X} and {c:02X}"
        );
    }
}

/// With port 7 at a spare page a workspace across the border has the reader's bounce buffer at
/// FE00h on its own bytes at BE00h, offset 800h, in the heap: a start that reads the library
/// overwrites them. At the app's 81h they are untouched.
#[test]
fn a_read_through_the_bounce_buffer_overwrites_the_workspace_when_port_7_holds_a_spare_page() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog, &library);
    let at = WS_ACROSS + 0x800;
    assert!(at & 0xFF == 0 && at >> 8 == 0xBE);
    let mut found = Vec::new();
    for port7 in [APP_PORT7, 0x84] {
        let mut eg = Eg::new(&library, WS_ACROSS);
        eg.rig.m.out_port(7, port7);
        eg.rig.open_ok();
        eg.rig.poke(WS_ACROSS, &vec![0x5A; k("EG_SIZE")]);
        let regs = eg.regs(0xA5, mirror.number("t1") as u16);
        let out = eg.rig.call("EG_START", regs);
        assert_eq!(out.status(), OK);
        let heap = eg.rig.peek(at, 16);
        let bounce = eg.rig.peek(0xFE00, 16);
        found.push((heap != [0x5A; 16], heap == bounce));
    }
    assert_eq!(found, [(false, false), (true, true)]);
}
