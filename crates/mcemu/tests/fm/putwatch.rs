//! What fm_put, fm_drop and fm_trim write, taken from the build's label file: every CPU write into
//! banks B and C is recorded, so a write that stores the byte already there shows too, and the
//! pages are compared before and after.

use crate::errors::make_symbols_wide;
use crate::fixture;
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use mcemu::Speed;

const NOT_OPEN: u8 = 1;
const BAD: u8 = 6;
const INDEX: u8 = 7;
const LIMIT: u8 = 10;
const SPEED_PORT: u8 = 0x20;
const FAST: u8 = 1;

/// A place the routine may write: its first address and length.
#[derive(Clone)]
pub struct Region {
    pub name: String,
    pub at: u16,
    pub len: usize,
}

impl Region {
    fn holds(&self, addr: u16) -> bool {
        let (from, to) = (usize::from(self.at), usize::from(self.at) + self.len);
        (from..to).contains(&usize::from(addr))
    }
}

pub fn var(fm: &Fm, name: &str, len: usize) -> Region {
    Region {
        name: name.to_string(),
        at: fm.rig.label(name),
        len,
    }
}

pub fn spot(name: &str, at: u16, len: usize) -> Region {
    Region {
        name: name.to_string(),
        at,
        len,
    }
}

/// What every session writes: the caller's port 5, stack pointer and interrupt state, the ready
/// mark, the private stack, the driver's own block and the two words the driver pushes.
pub fn session(fm: &Fm) -> Vec<Region> {
    vec![
        var(fm, "FV_SP", 2),
        var(fm, "FV_P5", 1),
        var(fm, "FV_IFF", 1),
        var(fm, "KV_READY", 2),
        var(fm, "FM_STACK", 0x100),
        var(fm, "TEST_TARGET", 0x20),
        spot("the driver's two pushes", fm.rig.sp.wrapping_sub(4), 4),
    ]
}

/// RAM as banks B and C show it, and the ports the call left.
pub struct Snap {
    pages: Vec<Vec<u8>>,
}

pub fn snap(fm: &mut Fm) -> Snap {
    Snap {
        pages: (0..3).map(|n| fm.rig.m.ram_page(n).to_vec()).collect(),
    }
}

impl Snap {
    /// The addresses, as banks B and C show them with RAM pages 1 and 3 mapped, of the bytes that
    /// differ; page 0 holds the caller's stack and its differences are at C000h plus the offset.
    fn changed(&self, other: &Snap) -> Vec<u16> {
        let mut found = Vec::new();
        for (n, (a, b)) in self.pages.iter().zip(&other.pages).enumerate() {
            let base = if n == 1 { 0x8000u16 } else { 0xC000 };
            for at in (0..a.len()).filter(|&i| a[i] != b[i]) {
                found.push(base + at as u16);
            }
        }
        found
    }
}

/// Ports 5, 6, 7 and 20h as the call left them, and port 6 before it.
pub struct Ports {
    pub five: u8,
    pub six_before: u8,
    pub six: u8,
    pub seven: u8,
    pub speed: u8,
}

pub struct Watched {
    pub out: Out,
    pub written: Vec<u16>,
    pub changed: Vec<u16>,
    pub banks: Vec<(u8, u8)>,
    pub speed_writes: usize,
    pub ports_after: Ports,
    pub sp: u16,
}

impl Watched {
    /// The addresses written or changed that no region holds.
    pub fn stray(&self, allowed: &[Region]) -> Vec<u16> {
        let mut found: Vec<u16> = self
            .written
            .iter()
            .chain(&self.changed)
            .copied()
            .filter(|&a| !allowed.iter().any(|r| r.holds(a)))
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    pub fn wrote(&self, region: &Region) -> bool {
        self.written.iter().any(|&a| region.holds(a))
    }

    pub fn changed_in(&self, region: &Region) -> bool {
        self.changed.iter().any(|&a| region.holds(a))
    }
}

/// The caller's state at a call: interrupts, port 5, the speed, and registers no routine leaves.
#[derive(Clone, Copy, Debug)]
pub struct Caller {
    pub ei: bool,
    pub port5: u8,
    pub port7: u8,
}

pub fn callers() -> Vec<Caller> {
    let mut all = Vec::new();
    for ei in [false, true] {
        for port5 in [0, 3] {
            for port7 in [0x81, 0x89] {
                all.push(Caller { ei, port5, port7 });
            }
        }
    }
    all
}

pub fn watch(fm: &mut Fm, caller: Caller, target: &str, regs: Regs) -> Watched {
    fm.rig.ei = caller.ei;
    fm.rig.m.out_port(5, caller.port5);
    fm.rig.m.set_speed(Speed::Mhz15);
    let port6 = fm.rig.m.in_port(6);
    assert_eq!(fm.rig.m.in_port(SPEED_PORT), FAST, "the machine runs fast");
    let before = snap(fm);
    fm.rig.m.watch_writes(0x8000, 0x8000);
    fm.rig.m.trace_lcd(true);
    let out = fm.rig.call(target, regs);
    fm.rig.m.unwatch_writes();
    let written = fm.rig.m.take_writes().iter().map(|w| w.addr).collect();
    let speed_writes = fm
        .rig
        .m
        .take_lcd_trace()
        .iter()
        .filter(|a| a.port == SPEED_PORT && a.is_write())
        .count();
    fm.rig.m.trace_lcd(false);
    let banks = fm.rig.m.banks_written();
    let after = snap(fm);
    let ports_after = Ports {
        five: fm.rig.m.in_port(5),
        six_before: port6,
        six: fm.rig.m.in_port(6),
        seven: fm.rig.m.in_port(7),
        speed: fm.rig.m.in_port(SPEED_PORT),
    };
    Watched {
        out,
        written,
        changed: before.changed(&after),
        banks,
        speed_writes,
        ports_after,
        sp: fm.rig.m.regs().sp,
    }
}

/// What every exit hands back: the interrupt state, ports 5, 6, 7 and 20h, SP and the status in A
/// with Z, and no write to port 6, 7 or 20h at all.
pub fn the_callers_own(w: &Watched, fm: &Fm, c: Caller, status: u8, what: &str) {
    let what = format!("{what}, {c:?}");
    assert_eq!(w.out.status(), status, "{what}");
    assert_eq!(w.out.af & 0x40 != 0, status == 0, "{what}: Z");
    assert_eq!(w.out.iff, u8::from(c.ei), "{what}: interrupts");
    assert_eq!(
        (w.out.port5, w.out.port7),
        (c.port5, c.port7),
        "{what}: ports 5 and 7"
    );
    assert_eq!(w.ports_after.five, c.port5, "{what}: port 5");
    assert_eq!(w.ports_after.seven, c.port7, "{what}: port 7");
    assert_eq!(
        w.ports_after.six, w.ports_after.six_before,
        "{what}: port 6"
    );
    assert_eq!(w.ports_after.speed, FAST, "{what}: speed");
    assert_eq!(w.sp, fm.rig.sp, "{what}: SP");
    assert_eq!(w.speed_writes, 0, "{what}: writes to port 20h");
    for &(port, value) in &w.banks {
        match port {
            5 => assert!(
                [0x03, c.port5].contains(&value),
                "{what}: port 5 set to {value:02X}"
            ),
            _ => panic!("{what}: wrote {value:02X} to port {port}"),
        }
    }
    assert!(w.banks.contains(&(5, 3)), "{what}: fm mapped its page");
}

/// Writes `bytes` at the label `name` in the kernel's spare page.
pub fn seed(fm: &mut Fm, name: &str, bytes: &[u8]) {
    let at = usize::from(fm.rig.label(name) - SPARE_BASE);
    fm.rig.m.ram_page(SPARE_PAGE)[at..at + bytes.len()].copy_from_slice(bytes);
}

/// The variables a store keeps and every routine of the store writes.
pub fn store_vars(fm: &Fm) -> Vec<Region> {
    [
        ("FV_NW", 1),
        ("FV_NTOK", 2),
        ("FV_TOKP", 2),
        ("FV_NUSED", 2),
        ("FV_NHYPS", 1),
        ("FV_LAST", 1),
        ("FV_CURN", 1),
        ("FV_COUNT", 1),
        ("FV_HDR", 2),
        ("FV_TRE", 2),
        ("FV_WALK", 1),
        ("FV_NOHDR", 8),
    ]
    .map(|(n, l)| var(fm, n, l))
    .into()
}

/// Fails on a write or a change outside `allowed`, and on any change to the glyph copy, which a
/// load may patch for a moment and puts back.
pub fn assert_no_stray(w: &Watched, fm: &Fm, allowed: &[Region], what: &str) {
    let stray = w.stray(allowed);
    assert!(
        stray.is_empty(),
        "{what}: wrote outside the header's list at {stray:X?}"
    );
    assert!(
        !w.changed_in(&glyph_copy(fm)),
        "{what}: the glyph copy changed"
    );
}

/// The tokens and trees of the statements of `label`'s view, the conclusion first.
pub fn view_parts(bytes: &[u8], label: &str) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut fm = Fm::new(bytes);
    let parts = parts_of(&mut fm, &view_of(bytes, label));
    assert!(parts.len() >= 3, "{label}: {} statements", parts.len());
    parts
}

/// A machine the caller owns, fm open and holding `parts` as a view puts them, each with its node
/// table built, a cursor set, and the variables a drop or a trim clears set to other values.
pub fn holding(bytes: &[u8], parts: &[(Vec<u8>, Vec<u8>)], c: Caller) -> Fm {
    let mut fm = Fm::bare_in(bytes, c.port7);
    assert_eq!(fm.open().status(), 0, "fm_open");
    assert_eq!(fm.drop_all().status(), 0);
    put_all(&mut fm, parts);
    assert_eq!(fm.select(0xFF).status(), 0);
    assert_eq!(fm.cursor(0).status(), 0);
    seed(&mut fm, "FV_NOHDR", &[0xEE; 8]);
    seed(&mut fm, "FV_WALK", &[7]);
    fm
}

/// Registers no routine reads or keeps, so that a routine that returns at once leaves them.
pub fn junk() -> Regs {
    Regs {
        a: 0x55,
        bc: 0x5555,
        de: 0x5555,
        hl: 0x5555,
        ..Regs::default()
    }
}

/// The named regions of the brief all lie in the pages the watch snapshots and records.
#[test]
fn the_regions_the_brief_names_are_inside_what_the_watch_covers() {
    let fm = Fm::new(&fixture::proofs());
    let kernel_first = fm.rig.label("KERNEL_RAM_LOW");
    for (name, at, len) in [
        ("FM_RAM", fm.rig.label("FM_RAM"), 0x1E00),
        ("FM_LOW", fm.rig.label("FM_LOW"), 0x1100),
        ("FM_SCRATCH", fm.rig.label("FM_SCRATCH"), 0x100),
        ("the kernel's first page", kernel_first, 0x100),
        ("UI_VARS", fm.rig.label("UI_VARS"), 0x1A),
    ] {
        assert!(at >= 0x8000, "{name} starts in bank B or C");
        assert!(usize::from(at) + len <= 0x1_0000, "{name}");
    }
    assert!(fm.rig.label("KV_READY") - kernel_first < 0x100);
}

/// The copy of the glyph section, both halves, whose bytes a load patches for a moment.
pub fn glyph_copy(fm: &Fm) -> Region {
    var(fm, "FM_GLYPHS", 0x1000)
}
