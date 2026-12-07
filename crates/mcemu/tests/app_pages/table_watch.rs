//! The kernel's RAM across the OS calls the check job makes between kernel_init and the first
//! kernel_verify: store_has and store_open call _ChkFindSym, _Arc_Unarc, _DelVarArc, _EnoughMem and
//! _CreateAppVar, and the kernel verifies on the tables init left. The write watch records every
//! write into the kernel's two regions; a write that reached the spare page from anything but the
//! kernel's own code, or from the reader into its bounce buffer, is a hit. The spare page is also
//! compared whole before and after, apart from the bytes a recorded write reached, so a write
//! through another bank shows. Each case proves its branch of store_open by the OS calls it
//! entered and the status and fate the job got back.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::checkrig::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::table;
use mcemu::{Machine, Reached, Write};
use std::collections::HashSet;

/// The kernel's low region, $1200 bytes, and its high region, $2000 bytes (ram_map.inc). The watch
/// covers both and the OS's own $D700 to $DEFF between them, which the records ignore.
pub const LOW: (u16, u16) = (0xC500, 0xD700);
pub const HIGH: (u16, u16) = (0xDF00, 0xFF00);
/// The reader's bounce buffer, the last $100 bytes of the high region.
const BOUNCE: (u16, u16) = (0xFE00, 0xFF00);
/// The RAM page the kernel keeps its tables in: port 5 = 3, of which the machine has the one page.
const SPARE: u8 = 2;
/// T-states between two takes of the record, which holds 65536 writes.
const SLICE: u32 = 300_000;

/// What the kernel relies on from kernel_init to the end of kernel_verify. kernel_init sets up the
/// parameter block, the header and limits it copies, the ready mark, the CRC state, the serial, the
/// typecodes, the cache and the substitution table, which verify reads: subst_get compares a
/// binding's serial with the serial of the apply in progress before any apply has bound it.
/// kv_listed is left out because verify_body stores it before it reads it.
pub const RELIED_ON: [(u16, u16); 7] = [
    (0xC500, 0xC509),
    (0xC517, 0xC560),
    (0xC5A0, 0xC5A4),
    (0xC600, 0xC700),
    (0xC900, 0xCD00),
    (0xC547, 0xC549),
    (0xDF00, 0xE700),
];

fn inside((from, to): (u16, u16), addr: u16) -> bool {
    (from..to).contains(&addr)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writer {
    /// The kernel's own code, from kernel_init to the job's first far entry.
    Kernel,
    /// Anything else on the kernel's page: the check job and the engine.
    Job,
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

/// What the write watch saw between two points.
#[derive(Debug, Default)]
pub struct Window {
    pub kernel: usize,
    pub reader: usize,
    /// Writes the kernel's rules do not allow, in order.
    pub foreign: Vec<Hit>,
    /// Writes at the regions' addresses that reached another RAM page, which is TI-OS's own.
    pub other_pages: usize,
    /// Bytes of the regions in the spare page that changed with no recorded write to them.
    pub unrecorded: Vec<u16>,
}

impl Window {
    pub fn summary(&self) -> String {
        format!(
            "kernel {} reader {} foreign {} (other pages {}), unrecorded changes {}",
            self.kernel,
            self.reader,
            self.foreign.len(),
            self.other_pages,
            self.unrecorded.len()
        )
    }

    /// Whether anything touched a byte of `RELIED_ON` that the kernel's own code did not write.
    pub fn touched_relied_on(&self) -> bool {
        self.foreign
            .iter()
            .map(|h| h.addr)
            .chain(self.unrecorded.iter().copied())
            .any(|a| RELIED_ON.iter().any(|&r| inside(r, a)))
    }
}

fn spare(m: &mut Machine) -> Vec<u8> {
    m.ram_page(SPARE).to_vec()
}

/// A watch armed on the kernel's regions that collects what it sees as the machine runs.
pub struct Watcher {
    win: Window,
    before: Vec<u8>,
    recorded: HashSet<u16>,
    kernel: (u16, u16),
}

impl Watcher {
    /// `kernel` is the address range of the kernel's own code on its page.
    pub fn start(m: &mut Machine, kernel: (u16, u16)) -> Watcher {
        let before = spare(m);
        m.watch_writes(LOW.0, HIGH.1 - LOW.0);
        Watcher {
            win: Window::default(),
            before,
            recorded: HashSet::new(),
            kernel,
        }
    }

    fn writer(&self, m: &Machine, w: &Write) -> Writer {
        match m.code_flash_page(w) {
            Some(p) if p == KERNEL_PAGE && inside(self.kernel, w.pc) => Writer::Kernel,
            Some(p) if p == KERNEL_PAGE => Writer::Job,
            Some(p) if p == DATA_PAGE => Writer::Reader,
            Some(p) if (LIBRARY_PAGE + 1..=BASE).contains(&p) => Writer::App(p),
            _ => Writer::Os,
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
            self.recorded.insert(w.addr);
            let by = self.writer(m, &w);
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
        let after = spare(m);
        self.win.unrecorded = (LOW.0..LOW.1)
            .chain(HIGH.0..HIGH.1)
            .filter(|a| !self.recorded.contains(a))
            .filter(|&a| self.before[usize::from(a - 0xC000)] != after[usize::from(a - 0xC000)])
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

const BCALLS: [(&str, u16); 3] = [
    ("_Arc_Unarc", 0x4FD8),
    ("_DelVarArc", 0x4FC6),
    ("_CreateAppVar", 0x4E6A),
];
const BCALL_COUNTERS: u16 = 0xBC00;
const BCALL_HOOKS: u16 = 0xBC10;
const BCALL_HOOK_LEN: u16 = 16;

/// Sends each call of _Arc_Unarc, _DelVarArc and _CreateAppVar that store_open's file makes to a
/// RAM routine that counts it and makes the call, so the count shows which of them the OS was
/// entered for. The call site is the 3 bytes `rst 28h`, `.dw call`, which become `call hook`.
pub fn hook_bcalls(m: &mut Machine, built: &Built) {
    let page = &mcemu::decode_app(&built.file).unwrap()[0];
    let (from, to) = (built.label("so_check"), built.label("store_has"));
    m.load_ram(BCALL_COUNTERS, &[0; 6]);
    for (i, (name, entry)) in BCALLS.into_iter().enumerate() {
        let [e0, e1] = entry.to_le_bytes();
        let sites: Vec<u16> = (from..to)
            .filter(|&a| page[usize::from(a - 0x4000)..][..3] == [0xEF, e0, e1])
            .collect();
        assert_eq!(sites.len(), 1, "one call of {name} in store_open's file");
        let hook = BCALL_HOOKS + BCALL_HOOK_LEN * i as u16;
        let [c0, c1] = (BCALL_COUNTERS + 2 * i as u16).to_le_bytes();
        m.load_ram(
            hook,
            &[
                0xE5, 0x2A, c0, c1, 0x23, 0x22, c0, c1, 0xE1, 0xEF, e0, e1, 0xC9,
            ],
        );
        let [h0, h1] = hook.to_le_bytes();
        m.load_flash(BASE, usize::from(sites[0] - 0x4000), &[0xCD, h0, h1]);
    }
}

/// How many times the OS was entered for _Arc_Unarc, _DelVarArc and _CreateAppVar since the hooks.
pub fn bcalls(run: &mut Run) -> [u16; 3] {
    let b = run.peek(BCALL_COUNTERS, 6);
    std::array::from_fn(|i| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]))
}

/// What a window showed besides the writes: the OS calls entered, the job's CRC runs begun, the
/// fate store_open reported in B when the job took the table (None when store_open was not called)
/// and the status the job stopped on (None when it did not stop).
#[derive(Debug)]
pub struct Observed {
    pub win: Window,
    pub bcalls: [u16; 3],
    pub crc_runs: u16,
    pub fate: Option<u8>,
    pub stop: Option<u8>,
}

/// The kernel's own code: from kernel_init to the first far entry of the check job.
pub fn kernel_range(run: &Run) -> (u16, u16) {
    let app = &run.shell.app;
    let range = (app.label("kernel_init"), app.label("ckfar_store_has"));
    assert!(
        range.0 < range.1,
        "the kernel comes before the job's entries"
    );
    range
}

/// F2 on the Libraries screen, then the watch from the end of kernel_init to `end`.
pub fn observe(run: &mut Run, end: End) -> Observed {
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "ck_slow", WAIT);
    let (calls, crc) = (bcalls(run), run.crc_calls().0);
    let kernel = kernel_range(run);
    let table_at = run.shell.app.label("ck_table");
    let target = run.shell.app.label(end.label());
    let mut watch = Watcher::start(run.m(), kernel);
    let (mut fate, mut stop) = (None, None);
    if let End::Verify = end {
        watch.until(run.m(), KERNEL_PAGE, table_at);
        fate = Some((run.m().regs().bc >> 8) as u8);
    }
    watch.until(run.m(), KERNEL_PAGE, target);
    if let End::Stop = end {
        stop = Some((run.m().regs().af >> 8) as u8);
    }
    let win = watch.finish(run.m());
    let after = bcalls(run);
    let crc_runs = run.crc_calls().0 - crc;
    run.m().release_key(F2);
    Observed {
        win,
        bcalls: std::array::from_fn(|i| after[i] - calls[i]),
        crc_runs,
        fate: fate.filter(|_| crc_runs > 0),
        stop,
    }
}

/// What a case's branch of store_open must look like from outside.
pub struct Expect {
    /// Calls entered for _Arc_Unarc, _DelVarArc and _CreateAppVar.
    pub bcalls: [u16; 3],
    /// store_open's fate byte in B, or None when store_open is not called at all.
    pub fate: Option<u8>,
    /// The status the job stopped with, for a case that must refuse.
    pub stop: Option<u8>,
}

impl Expect {
    #[track_caller]
    pub fn holds(&self, seen: &Observed, what: &str) {
        assert_eq!(
            seen.bcalls, self.bcalls,
            "{what}: Arc_Unarc, DelVarArc, CreateAppVar"
        );
        assert_eq!(seen.fate, self.fate, "{what}: store_open's fate");
        assert_eq!(
            seen.stop, self.stop,
            "{what}: the status the job stopped on"
        );
        assert_eq!(
            seen.crc_runs > 0,
            self.fate.is_some() || self.stop.is_some(),
            "{what}: store_open was entered"
        );
    }
}

/// store_open's statuses and fates (store.inc).
pub const ST_NO_RAM: u8 = 1;
pub const ST_ARCHIVED: u8 = 2;
pub const ST_OTHER_LIBRARY: u8 = 4;
pub const ST_BAD_SIZE: u8 = 5;
pub const ST_ABSENT: u8 = 7;
pub const WAS_ARCHIVED: u8 = 0x80;

/// The header of this library's table: the magic, the version, the CRC and the count.
pub fn own_header() -> Vec<u8> {
    own()[..8].to_vec()
}

/// The four-byte CRC and the count of the fixture library.
fn header() -> ([u8; 4], u16) {
    table::header_of(proofs().library.as_ref().unwrap())
}

fn zeros() -> Vec<u8> {
    vec![0; usize::from(header().1)]
}

pub fn own() -> Vec<u8> {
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

/// One setup of the OS's variables on the stub, where the watch ends and what the branch must show.
struct Case {
    name: &'static str,
    setup: fn(&mut Machine),
    end: End,
    expect: Expect,
}

fn archived(m: &mut Machine, data: &[u8]) {
    table::install(m, data);
    m.archive_var(table::VAR);
}

fn cases() -> [Case; 8] {
    let ex = |bcalls, fate, stop| Expect { bcalls, fate, stop };
    [
        Case {
            name: "no table",
            setup: |_| {},
            end: End::Verify,
            expect: ex([0, 0, 1], Some(ST_ABSENT), None),
        },
        Case {
            name: "this library's table in RAM, found by store_has, store_open not called",
            setup: |m| table::install(m, &own()),
            end: End::Verify,
            expect: ex([0, 0, 0], None, None),
        },
        Case {
            name: "this library's table archived, moved back by store_open",
            setup: |m| archived(m, &own()),
            end: End::Verify,
            expect: ex([1, 0, 0], Some(WAS_ARCHIVED), None),
        },
        Case {
            name: "another library's table in RAM, replaced",
            setup: |m| table::install(m, &other()),
            end: End::Verify,
            expect: ex([0, 1, 1], Some(ST_OTHER_LIBRARY), None),
        },
        Case {
            name: "another library's table archived, moved back and replaced",
            setup: |m| archived(m, &other()),
            end: End::Verify,
            expect: ex([1, 1, 1], Some(WAS_ARCHIVED | ST_OTHER_LIBRARY), None),
        },
        Case {
            name: "a table of the wrong size, replaced",
            setup: |m| table::install(m, &wrong_size()),
            end: End::Verify,
            expect: ex([0, 1, 1], Some(ST_BAD_SIZE), None),
        },
        Case {
            name: "too little free RAM, refused",
            setup: |m| m.set_free_ram(SCARCE),
            end: End::Stop,
            expect: ex([0, 0, 0], None, Some(ST_NO_RAM)),
        },
        Case {
            name: "this library's table archived, too little free RAM, refused",
            setup: |m| {
                archived(m, &own());
                m.set_free_ram(SCARCE);
            },
            end: End::Stop,
            expect: ex([0, 0, 0], None, Some(ST_ARCHIVED)),
        },
    ]
}

/// The header of MCSTAT as the stub holds it once the machine is at rest at the next frame.
fn stub_header(run: &mut Run) -> Option<Vec<u8>> {
    run.run_to("far_ui_blit", WAIT);
    run.m().read_var(table::VAR).map(|v| v.data[..8].to_vec())
}

/// The stub's variable services (create_var, archive_var, read_var) are host calls whose writes
/// the watch leaves out, so on the stub this shows the writes of the app, the kernel and the
/// stub's ROM routines the app calls, not the services the test itself uses.
#[test]
fn on_the_stub_os_no_branch_of_store_open_writes_the_kernels_ram_before_the_first_verify() {
    for case in cases() {
        let mut run = Run::boot_with(proofs(), case.setup);
        hook_bcalls(run.m(), proofs());
        let seen = observe(&mut run, case.end);
        println!("{}: {}", case.name, seen.win.summary());
        case.expect.holds(&seen, case.name);
        assert_eq!(seen.win.foreign, [], "{}", case.name);
        assert_eq!(seen.win.unrecorded, [], "{}", case.name);
        assert!(!seen.win.touched_relied_on(), "{}", case.name);
        if let End::Verify = case.end {
            assert_eq!(
                stub_header(&mut run),
                Some(own_header()),
                "{}: the table's header",
                case.name
            );
        }
    }
}

/// F2 on the Libraries screen and the first verify, then the watch across an ON that pauses the
/// job, the job's answer, and the verifies after a second Run, which begin with kernel_init again.
pub fn observe_on_pause(run: &mut Run) -> Window {
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "kernel_verify", WAIT);
    let target = run.shell.app.label("kernel_verify");
    let paused = run.shell.app.label("cs_paused");
    let kernel = kernel_range(run);
    let inits = run.kernel_calls()[3];
    let mut watch = Watcher::start(run.m(), kernel);
    watch.until(run.m(), KERNEL_PAGE, target);
    run.m().press_key(mcemu::Machine::KEY_ON);
    watch.until(run.m(), KERNEL_PAGE, paused);
    run.m().release_key(mcemu::Machine::KEY_ON);
    run.m().release_key(F2);
    assert_eq!(
        run.kernel_calls()[3],
        inits,
        "no init before the run goes on"
    );
    watch.run_for(run.m(), 1_500_000);
    run.m().press_key(F2);
    for _ in 0..3 {
        watch.until(run.m(), KERNEL_PAGE, target);
    }
    assert!(
        run.kernel_calls()[3] > inits,
        "kernel_init was entered again before the next verify"
    );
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
    assert_eq!(win.unrecorded, []);
}
