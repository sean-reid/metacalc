//! What fm is after a walk: closed, and rebuilt by fm_open to what a machine that never ran a walk
//! has. The walk is linked into the image that holds fm, without the goal builds, which would
//! not fit bank A, in page 0 from $0900, the stub OS ending at $08DB: the kernel, the reader, the
//! canvas, fm and the walk, less lib_typecodes (LIB_NO_TYPECODES), which the image never calls, do not fit bank A from $1400.

use crate::limits::chain;
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcui::canvas::GUTTER;

const FM_PW: Image = Image {
    code: include_bytes!(concat!(env!("OUT_DIR"), "/fm_pw_test.bin")),
    labels: include_str!(concat!(env!("OUT_DIR"), "/fm_pw_test.lab")),
    org: 0x0900,
};

const NOT_OPEN: u8 = 1;
const SPARE_BASE: u16 = 0xC000;
const WIDTH: u16 = 90;

fn machine(bytes: &[u8]) -> Rig {
    let mut rig = Rig::with_image(FM_PW);
    rig.load(bytes);
    rig.open_ok();
    let font = rig.label("UI_FONT");
    rig.call(
        "UI_SET_FONT",
        Regs {
            hl: font,
            ..Regs::default()
        },
    );
    rig.call("UI_CLEAR", Regs::default());
    rig
}

fn fm_open(rig: &mut Rig) -> u8 {
    rig.call("FM_OPEN", Regs::default()).status()
}

fn fm_assertion(rig: &mut Rig, n: u16) -> u8 {
    let regs = Regs {
        hl: n,
        ..Regs::default()
    };
    rig.call("FM_ASSERTION", regs).status()
}

/// The width table: the width of every symbol of the library whose flags byte has bit 7 set, with
/// its flags. The entries past the library's symbols are never read and fm_open leaves them.
fn widths(rig: &mut Rig) -> Vec<(usize, u8, u8)> {
    let at = |name: &str| usize::from(rig.label(name) - SPARE_BASE);
    let (w, f, count) = (at("FM_SYMW"), at("FM_SYMF"), at("FV_NSYMS"));
    let page = rig.m.ram_page(SPARE_PAGE);
    let symbols = usize::from(page[count]);
    (0..symbols)
        .filter(|&i| page[f + i] & 0x80 != 0)
        .map(|i| (i, page[w + i], page[f + i]))
        .collect()
}

fn drawn(rig: &mut Rig) -> Vec<u8> {
    let regs = |de: u16, hl: u16, bc: u16| Regs {
        hl,
        de,
        bc,
        ..Regs::default()
    };
    assert_eq!(rig.call("FM_SELECT", regs(0, 0, 0)).status(), 0);
    assert_eq!(rig.call("FM_ROWS", regs(WIDTH << 8, 0, 0)).status(), 0);
    rig.call("UI_CLEAR", Regs::default());
    let de = (WIDTH << 8) | GUTTER as u16;
    assert_eq!(rig.call("FM_DRAW", regs(de, 0, 8)).status(), 0);
    let at = rig.label("UI_FRAME");
    rig.peek(at, 768)
}

/// fm opened and loaded with theorem `n`, a walk of it, then the calls that need a session: they
/// answer NOT_OPEN, and after fm_open the statement loads with the widths and the frame of a
/// machine that never ran a walk. The walk's applied column starts at the cache, so the walk
/// always reaches it.
fn closed_then_reopened(bytes: &[u8], n: u16) {
    let tc = provable(bytes).unwrap();
    let mut never = machine(bytes);
    assert_eq!(fm_open(&mut never), 0);
    assert_eq!(fm_assertion(&mut never, n), 0);
    let want_widths = widths(&mut never);
    let want_frame = drawn(&mut never);
    assert!(
        want_widths.len() >= 2,
        "{} symbols measured",
        want_widths.len()
    );
    assert!(want_frame.iter().any(|&b| b != 0), "something is drawn");

    let mut rig = machine(bytes);
    assert_eq!(fm_open(&mut rig), 0);
    assert_eq!(fm_assertion(&mut rig, n), 0);
    assert_eq!(widths(&mut rig), want_widths, "before the walk");
    rig.seed_result();
    let (status, mores) = rig.sliced(n, tc, 4);
    assert_eq!((status, mores > 0), (ST_OK, true));
    assert_ne!(
        widths(&mut rig),
        want_widths,
        "the walk overwrote the cache"
    );
    assert_eq!(
        fm_assertion(&mut rig, n),
        NOT_OPEN,
        "fm_assertion after a walk"
    );
    let statement = Regs {
        hl: n,
        ..Regs::default()
    };
    assert_eq!(
        rig.call("FM_STATEMENT", statement).status(),
        NOT_OPEN,
        "fm_statement after a walk"
    );
    assert_eq!(fm_open(&mut rig), 0);
    assert_eq!(fm_assertion(&mut rig, n), 0);
    assert_eq!(widths(&mut rig), want_widths, "after fm_open");
    assert_eq!(drawn(&mut rig), want_frame, "the frame after fm_open");
}

#[test]
fn fm_is_closed_by_a_walk_that_reaches_its_symbol_cache_and_opened_again_it_measures_as_before() {
    let (bytes, n) = chain(127, false);
    assert_eq!(outline_shape(&bytes, usize::from(n)).goals, 255);
    closed_then_reopened(&bytes, n);
}

#[test]
fn fm_is_closed_by_a_walk_of_five_goals_whose_first_rows_already_lie_over_its_symbol_cache() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s");
    assert_eq!(outline_shape(&bytes, usize::from(n)).goals, 5);
    closed_then_reopened(&bytes, n);
}

#[test]
fn the_image_that_holds_fm_and_the_walk_ends_inside_bank_a() {
    let end = usize::from(FM_PW.org) + FM_PW.code.len();
    assert!(end <= 0x8000, "the image ends at {end:#x}");
    println!("fm and the walk end at {end:#x}");
}
