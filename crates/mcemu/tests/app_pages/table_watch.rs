//! The kernel's RAM across the OS calls the check job makes between kernel_init and the first
//! kernel_verify: store_has and store_open call _ChkFindSym, _Arc_Unarc, _DelVarArc, _EnoughMem and
//! _CreateAppVar, and the kernel verifies on the tables init left. The write watch records every
//! write into the kernel's two regions; a write that reached the spare page from anything but the
//! kernel, or from the reader into its bounce buffer, is a hit.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::checkrig::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::table;
use mcemu::{Machine, Reached, Write};

/// The kernel's low region, $1200 bytes, and its high region, $2000 bytes (ram_map.inc). The watch
/// covers both and the OS's own $D700 to $DEFF between them, which the records ignore.
const LOW: (u16, u16) = (0xC500, 0xD700);
const HIGH: (u16, u16) = (0xDF00, 0xFF00);
/// The reader's bounce buffer, the last $100 bytes of the high region.
const BOUNCE: (u16, u16) = (0xFE00, 0xFF00);
/// The RAM page the kernel keeps its tables in: port 5 = 3, of which the machine has the one page.
const SPARE: u8 = 2;
/// T-states between two takes of the record, which holds 65536 writes.
const SLICE: u32 = 300_000;

/// What the kernel relies on from kernel_init to kernel_verify, from ram.inc and init.inc: the
/// parameter block and the header and limits init copies, the ready mark, the typecodes and the
/// cache. The rest of the regions is rewritten by each call that uses it.
const RELIED_ON: [(u16, u16); 5] = [
    (0xC500, 0xC509),
    (0xC517, 0xC560),
    (0xC5A0, 0xC5A2),
    (0xC600, 0xC700),
    (0xC900, 0xCD00),
];

fn inside((from, to): (u16, u16), addr: u16) -> bool {
    (from..to).contains(&addr)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writer {
    Kernel,
    Reader,
    App(u8),
    Os,
}

/// One write into the spare page's kernel regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub addr: u16,
    pub value: u8,
    pub pc: u16,
    pub by: Writer,
}

/// What the write watch saw between two points, and whether the bytes the kernel relies on are as
/// they were.
#[derive(Debug, Default)]
pub struct Window {
    pub kernel: usize,
    pub reader: usize,
    /// Writes the kernel's rules do not allow, in order.
    pub foreign: Vec<Hit>,
    /// Writes at the regions' addresses that reached another RAM page, which is TI-OS's own.
    pub other_pages: usize,
    pub relied_on_changed: Vec<u16>,
}

impl Window {
    pub fn summary(&self) -> String {
        format!(
            "kernel {} reader {} foreign {} (other pages {}), relied-on bytes changed {}",
            self.kernel,
            self.reader,
            self.foreign.len(),
            self.other_pages,
            self.relied_on_changed.len()
        )
    }
}

fn relied_on(m: &mut Machine) -> Vec<(u16, u8)> {
    let page = m.ram_page(SPARE).to_vec();
    RELIED_ON
        .iter()
        .flat_map(|&(from, to)| from..to)
        .map(|a| (a, page[usize::from(a - 0xC000)]))
        .collect()
}

fn writer(m: &Machine, w: &Write) -> Writer {
    match m.code_flash_page(w) {
        Some(p) if p == KERNEL_PAGE => Writer::Kernel,
        Some(p) if p == DATA_PAGE => Writer::Reader,
        Some(p) if (LIBRARY_PAGE + 1..=BASE).contains(&p) => Writer::App(p),
        _ => Writer::Os,
    }
}

/// A watch armed on the kernel's regions that collects what it sees as the machine runs.
pub struct Watcher {
    win: Window,
    before: Vec<(u16, u8)>,
}

impl Watcher {
    pub fn start(m: &mut Machine) -> Watcher {
        let before = relied_on(m);
        m.watch_writes(LOW.0, HIGH.1 - LOW.0);
        Watcher {
            win: Window::default(),
            before,
        }
    }

    fn take(&mut self, m: &mut Machine) {
        for w in m.take_writes() {
            if !inside(LOW, w.addr) && !inside(HIGH, w.addr) {
                continue;
            }
            if m.ram_page_of(&w) != Some(SPARE) {
                self.win.other_pages += 1;
                continue;
            }
            let by = writer(m, &w);
            match by {
                Writer::Kernel => self.win.kernel += 1,
                Writer::Reader if inside(BOUNCE, w.addr) => self.win.reader += 1,
                _ => self.win.foreign.push(Hit {
                    addr: w.addr,
                    value: w.value,
                    pc: w.pc,
                    by,
                }),
            }
        }
    }

    /// Runs to the instruction at `addr` of flash page `page`, taking the record as it goes.
    pub fn until(&mut self, m: &mut Machine, page: u8, addr: u16) {
        let start = m.clock();
        loop {
            let reached = m.run_to(page, addr, SLICE);
            self.take(m);
            if reached == Reached::Target {
                return;
            }
            assert!(
                m.clock().wrapping_sub(start) < WAIT,
                "the machine never reached {addr:04X} on page {page:02X}, it is at {:04X}",
                m.pc()
            );
        }
    }

    /// Runs `us` microseconds of emulated time, taking the record as it goes.
    pub fn run_for(&mut self, m: &mut Machine, us: u32) {
        let mut left = us;
        while left > 0 {
            let step = left.min(50_000);
            m.run_time(step);
            self.take(m);
            left -= step;
        }
    }

    pub fn finish(mut self, m: &mut Machine) -> Window {
        self.take(m);
        m.unwatch_writes();
        let after = relied_on(m);
        self.win.relied_on_changed = self
            .before
            .iter()
            .zip(&after)
            .filter(|(b, a)| b != a)
            .map(|(b, _)| b.0)
            .collect();
        self.win
    }
}

/// Where the watch ends: the first verify, or the job's stop for a table it cannot make.
#[derive(Clone, Copy, Debug)]
pub enum End {
    Verify,
    Stop,
}

impl End {
    fn label(self) -> &'static str {
        match self {
            End::Verify => "kernel_verify",
            End::Stop => "ck_stop",
        }
    }
}

/// F2 on the Libraries screen, then the watch from the end of kernel_init to `end`.
pub fn observe(run: &mut Run, end: End) -> Window {
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "ck_slow", WAIT);
    let target = run.shell.app.label(end.label());
    let mut watch = Watcher::start(run.m());
    watch.until(run.m(), KERNEL_PAGE, target);
    let win = watch.finish(run.m());
    run.m().release_key(F2);
    win
}

/// A RAM routine that maps the spare page into bank C, stores `value` at `addr`, puts port 5 back
/// and halts; returns the address of the store.
fn plant(m: &mut Machine, at: u16, addr: u16, value: u8) -> u16 {
    let [lo, hi] = addr.to_le_bytes();
    m.load_ram(
        at,
        &[
            0xF3, 0xDB, 0x05, 0x47, 0x3E, 0x03, 0xD3, 0x05, 0x3E, value, 0x32, lo, hi, 0x78, 0xD3,
            0x05, 0x76,
        ],
    );
    at + 10
}

/// The four-byte CRC and the count of the fixture library.
fn header() -> ([u8; 4], u16) {
    table::header_of(proofs().library.as_ref().unwrap())
}

fn zeros() -> Vec<u8> {
    vec![0; usize::from(header().1)]
}

fn own() -> Vec<u8> {
    let (crc, count) = header();
    table::bytes(crc, count, 0, &zeros())
}

fn other() -> Vec<u8> {
    let (mut crc, count) = header();
    crc[0] ^= 1;
    table::bytes(crc, count, 0, &zeros())
}

fn wrong_size() -> Vec<u8> {
    [own(), vec![0; 4]].concat()
}

/// The stub OS leaves 20 bytes free: not even the 16 bytes store_open asks for beyond the table.
const SCARCE: usize = 20;

/// One setup of the OS's variables on the stub and where the watch ends.
struct Case {
    name: &'static str,
    setup: fn(&mut Machine),
    end: End,
}

fn archived(m: &mut Machine, data: &[u8]) {
    table::install(m, data);
    m.archive_var(table::VAR);
}

const CASES: [Case; 8] = [
    Case {
        name: "no table",
        setup: |_| {},
        end: End::Verify,
    },
    Case {
        name: "this library's table in RAM",
        setup: |m| table::install(m, &own()),
        end: End::Verify,
    },
    Case {
        name: "this library's table archived",
        setup: |m| archived(m, &own()),
        end: End::Verify,
    },
    Case {
        name: "another library's table in RAM",
        setup: |m| table::install(m, &other()),
        end: End::Verify,
    },
    Case {
        name: "another library's table archived",
        setup: |m| archived(m, &other()),
        end: End::Verify,
    },
    Case {
        name: "a table of the wrong size",
        setup: |m| table::install(m, &wrong_size()),
        end: End::Verify,
    },
    Case {
        name: "too little free RAM",
        setup: |m| m.set_free_ram(SCARCE),
        end: End::Stop,
    },
    Case {
        name: "this library's table archived, too little free RAM",
        setup: |m| {
            archived(m, &own());
            m.set_free_ram(SCARCE);
        },
        end: End::Stop,
    },
];

#[test]
fn on_the_stub_os_no_branch_of_store_open_writes_the_kernels_ram_before_the_first_verify() {
    for case in CASES {
        let mut run = Run::boot_with(proofs(), case.setup);
        let win = observe(&mut run, case.end);
        println!("{}: {}", case.name, win.summary());
        assert_eq!(win.foreign, [], "{}", case.name);
        assert_eq!(win.relied_on_changed, [], "{}", case.name);
    }
}

#[test]
fn the_watch_reports_a_write_planted_in_the_window() {
    let mut run = Run::boot(proofs(), None);
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "ck_slow", WAIT);
    let mut watch = Watcher::start(run.m());
    let saved = run.m().regs();
    let at = plant(run.m(), 0xA000, 0xC610, 0x55);
    let _ = run.m().run(0xA000, 10_000);
    run.m().set_regs(&saved);
    let target = run.shell.app.label("kernel_verify");
    watch.until(run.m(), KERNEL_PAGE, target);
    let win = watch.finish(run.m());
    assert_eq!(
        win.foreign,
        [Hit {
            addr: 0xC610,
            value: 0x55,
            pc: at,
            by: Writer::Os
        }]
    );
    assert_eq!(win.relied_on_changed, [0xC610]);
}

/// F2 on the Libraries screen and the first verify, then the watch across an ON that pauses the
/// job and the verifies that follow it.
pub fn observe_on_pause(run: &mut Run) -> Window {
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "kernel_verify", WAIT);
    let target = run.shell.app.label("kernel_verify");
    let mut watch = Watcher::start(run.m());
    watch.until(run.m(), KERNEL_PAGE, target);
    run.m().press_key(mcemu::Machine::KEY_ON);
    watch.run_for(run.m(), 100_000);
    run.m().release_key(mcemu::Machine::KEY_ON);
    run.m().release_key(F2);
    watch.run_for(run.m(), 1_500_000);
    run.m().press_key(F2);
    for _ in 0..3 {
        watch.until(run.m(), KERNEL_PAGE, target);
    }
    let win = watch.finish(run.m());
    run.m().release_key(F2);
    win
}

#[test]
fn on_the_stub_os_an_on_that_pauses_the_job_and_its_resume_write_nothing_into_the_kernels_ram() {
    let mut run = Run::boot(proofs(), None);
    let win = observe_on_pause(&mut run);
    println!("ON pause: {}", win.summary());
    assert_eq!(win.foreign, []);
}
