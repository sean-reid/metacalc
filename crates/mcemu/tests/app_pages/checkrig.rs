//! The checking screen run between keys on the stub OS: the app's own idle loop with the real
//! kernel and the status table, stopped at each frame it is about to blit, with the host model's
//! frame as the oracle, and a counter on every call of the kernel's verify.

use crate::app::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::table;
use crate::ui_support::same_frame;
use mcemu::Machine;
use mcemu::drive::run_to_label;
use mcui::{Installed, Key, Status};
use std::cell::Cell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[path = "checkrig_scans.rs"]
mod scans_count;
use scans_count::RELEASE_SCANS;
pub use scans_count::Scans;

/// The counters of the kernel's entries and the code that counts them, in RAM the rig's hooks leave
/// free. A hook keeps HL in `SAVED_HL`, so it writes nothing to the app's stack.
pub const VERIFIES: u16 = 0xBB20;
const CRC_BEGINS: u16 = 0xBB22;
const CRC_CHUNKS: u16 = 0xBB24;
const INITS: u16 = 0xBB26;
const RESETS: u16 = 0xBB28;
const REFS: u16 = 0xBB2A;
const SAVED_HL: u16 = 0xBB2E;
const HOOKS_AT: u16 = 0xBB30;
/// The bytes of one hook: the count in 13 bytes and the 7 of the entry it replaced.
const HOOK_LEN: u16 = 20;
const KERNEL_ENTRIES: [(&str, u16); 6] = [
    ("kernel_verify", VERIFIES),
    ("kernel_crc_begin", CRC_BEGINS),
    ("kernel_crc_chunk", CRC_CHUNKS),
    ("kernel_init", INITS),
    ("kernel_reset", RESETS),
    ("kernel_refs", REFS),
];
/// The RAM the rig's counters and hooks occupy: the counters, the saved HL, the six hooks and the
/// hook `fail_chunk` puts after them.
pub const RIG_RAM: (u16, u16) = (VERIFIES, FAIL_CHUNK_AT + FAIL_CHUNK_LEN - VERIFIES);
const FAIL_CHUNK_AT: u16 = 0xBBB0;
const FAIL_CHUNK_LEN: u16 = 28;
const _: () = assert!(HOOKS_AT + 6 * HOOK_LEN <= FAIL_CHUNK_AT);
/// The byte of the OS flags that holds onInterrupt.
const ON_FLAGS: u16 = 0x89F9;
/// The most T-states one wait for a frame or a key may take.
pub const WAIT: u32 = 600_000_000;
/// The most T-states the wait for five scans may take (five scans of 9.28 ms at 15 MHz are 696,000),
/// and the steps it runs in.
const RELEASE_LIMIT: u32 = 1_200_000;
const RELEASE_STEP: u32 = 3_000;
/// The steps between two frames of the screen, CKS_EVERY in screen_checking.inc.
pub const EVERY: usize = 32;

fn scans(shared: &Mutex<Scans>) -> MutexGuard<'_, Scans> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Run {
    pub shell: Shell,
    pub built: &'static Built,
    /// Whether the machine runs the reference OS, whose variables are read from its symbol table.
    pub real: bool,
    /// The keypad scans since the key last let go with `release`, shared with the machine's press hook.
    scans: Arc<Mutex<Scans>>,
    pub released_at: u32,
    crossings: Option<Crossings>,
}

/// The far calls made from one code page that start at one far entry, counted from the write to far_a that the entry's
/// first instruction makes, which the machine's write watch records.
struct Crossings {
    page: u8,
    at: u16,
    taken: u32,
}

thread_local! {
    static KERNEL_HOOKS: Cell<bool> = const { Cell::new(true) };
}

/// Runs `f` with the machines it boots on this thread left without the counters and hooks of the
/// kernel's entries, so that nothing is written into the app's pages.
pub fn without_kernel_hooks<T>(f: impl FnOnce() -> T) -> T {
    KERNEL_HOOKS.with(|h| h.set(false));
    let out = f();
    KERNEL_HOOKS.with(|h| h.set(true));
    out
}

/// The bytes of the hook that counts calls of `routine` at `counter` and then does what the entry did.
fn hook_code(built: &Built, routine: &str, counter: u16) -> Vec<u8> {
    let [s0, s1] = SAVED_HL.to_le_bytes();
    let [c0, c1] = counter.to_le_bytes();
    let mut code = vec![0x22, s0, s1, 0x2A, c0, c1, 0x23, 0x22, c0, c1, 0x2A, s0, s1];
    code.extend(kernel_resume(built, routine));
    assert_eq!(code.len(), usize::from(HOOK_LEN));
    code
}

/// Puts the counters and hooks of the kernel's entries in a machine the app is installed on.
pub fn hook_kernel(m: &mut Machine, built: &Built) {
    if !KERNEL_HOOKS.with(Cell::get) {
        return;
    }
    m.load_ram(VERIFIES, &[0; 12]);
    for (i, (routine, counter)) in KERNEL_ENTRIES.into_iter().enumerate() {
        let at = HOOKS_AT + HOOK_LEN * i as u16;
        m.load_ram(at, &hook_code(built, routine, counter));
        hook_kernel_entry(m, built, routine, at);
    }
}

/// Panics unless every hook `hook_kernel` put in RAM is still there. The kernel's entries in the app's flash jump to
/// them, so a start of the app after the OS or the Try engine has used that RAM would run what is left.
pub fn assert_kernel_hooks(m: &mut Machine, built: &Built) {
    if !KERNEL_HOOKS.with(Cell::get) {
        return;
    }
    for (i, (routine, counter)) in KERNEL_ENTRIES.into_iter().enumerate() {
        let at = usize::from(HOOKS_AT + HOOK_LEN * i as u16) - 0x8000;
        let want = hook_code(built, routine, counter);
        assert!(
            m.ram_page(1)[at..at + want.len()] == want[..],
            "the rig's hook for {routine} is gone from RAM: a second start would jump into it"
        );
    }
}

impl Run {
    /// The app on `built` booted on the stub OS with `data` as the status table if there is one,
    /// and a counter on the kernel's verify.
    pub fn boot(built: &'static Built, data: Option<&[u8]>) -> Run {
        Run::boot_with(built, |m| {
            if let Some(data) = data {
                table::install(m, data);
            }
        })
    }

    /// `boot` with `setup` run on the launched machine first, to set the OS's variables up.
    pub fn boot_with(built: &'static Built, setup: impl FnOnce(&mut Machine)) -> Run {
        let mut shell = Shell::boot_with(built, Enter::Real, setup);
        assert_eq!((shell.depth(), shell.blits()), (1, 1));
        hook_kernel(&mut shell.app.m, built);
        Run {
            shell,
            built,
            real: false,
            scans: Arc::default(),
            released_at: 0,
            crossings: None,
        }
    }

    /// The app on `built` booted on the stub OS with `data` as the status table if there is one and
    /// nothing written into the machine: no counter, no hook, the app's code as the build made it.
    pub fn boot_bare(built: &'static Built, data: Option<&[u8]>) -> Run {
        let app = App::boot_with(built, |m| {
            if let Some(data) = data {
                table::install(m, data);
            }
        });
        Run {
            shell: Shell::over(app),
            built,
            real: false,
            scans: Arc::default(),
            released_at: 0,
            crossings: None,
        }
    }

    /// A run over a shell on the reference OS whose machine has the rig's hooks and the kernel's
    /// counters installed.
    pub fn from_shell(shell: Shell, built: &'static Built) -> Run {
        Run {
            shell,
            built,
            real: true,
            scans: Arc::default(),
            released_at: 0,
            crossings: None,
        }
    }

    /// Bytes of bank B, read from RAM page 1 whatever the OS has mapped there at the moment.
    pub fn peek(&mut self, at: u16, len: usize) -> Vec<u8> {
        assert!((0x8000..0xC000).contains(&at) && usize::from(at) + len <= 0xC000);
        let from = usize::from(at - 0x8000);
        self.m().ram_page(1)[from..from + len].to_vec()
    }

    pub fn blits(&mut self) -> u16 {
        let b = self.peek(BLITS, 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    pub fn scr_keys(&mut self) -> u16 {
        let b = self.peek(SCR_KEYS, 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    /// The frame on the canvas.
    pub fn frame(&mut self) -> Vec<u8> {
        self.peek(UI_FRAME, FRAME_LEN)
    }

    /// The open frames, bottom first.
    pub fn frames(&mut self) -> Vec<Vec<u8>> {
        let depth = self.depth();
        let stack = self.shell.app.label("SCR_STACK");
        self.peek(stack, 16 * depth)
            .chunks(16)
            .map(<[u8]>::to_vec)
            .collect()
    }

    pub fn top_kind(&mut self) -> u8 {
        self.frames().last().unwrap()[0]
    }

    /// The machine. While the key last let go with `release` is within its gap, a press of it by
    /// any path is ignored by the OS, so the machine's `press_key` panics; a test about that gap
    /// calls `allow_raw_press` once for each gap.
    pub fn m(&mut self) -> &mut Machine {
        self.count_scans();
        &mut self.shell.app.m
    }

    /// Lets the test press the key it just let go without waiting, which the OS ignores inside the
    /// gap. It covers the gap of the last `release` and ends at the next `release` or `press`.
    pub fn allow_raw_press(&mut self) {
        scans(&self.scans).raw_press_allowed = true;
    }

    /// The keypad scans counted since the last `release`, 0 when none has been made.
    pub fn scans_since_release(&mut self) -> usize {
        self.count_scans();
        scans(&self.scans).seen()
    }

    fn count_scans(&mut self) {
        scans(&self.scans).count(&mut self.shell.app.m);
    }

    /// How many times each kernel entry has been called since the boot, in the order verify,
    /// crc_begin, crc_chunk, init, reset, refs.
    pub fn kernel_calls(&mut self) -> [u16; 6] {
        let b = self.peek(VERIFIES, 12);
        std::array::from_fn(|i| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]))
    }

    /// How many times the kernel's verify has been called since the boot.
    pub fn verifies(&mut self) -> u16 {
        let b = self.peek(VERIFIES, 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    /// How many times the kernel's crc_begin and crc_chunk have been called since the boot.
    pub fn crc_calls(&mut self) -> (u16, u16) {
        let b = self.peek(CRC_BEGINS, 4);
        (
            u16::from_le_bytes([b[0], b[1]]),
            u16::from_le_bytes([b[2], b[3]]),
        )
    }

    pub fn byte(&mut self, label: &str) -> u8 {
        let at = self.shell.app.label(label);
        self.peek(at, 1)[0]
    }

    /// Runs to the instruction at `label` on the app's page and leaves the machine there, within
    /// `limit` T-states.
    pub fn run_to(&mut self, label: &str, limit: u32) {
        self.run_to_on(BASE, label, limit);
    }

    /// `run_to` for the instruction at `label` on the page numbered `page`, as port 6 reads there.
    pub fn run_to_on(&mut self, page: u8, label: &str, limit: u32) {
        let at = self.shell.app.label(label);
        if let Err(missed) = run_to_label(self.m(), page, at, limit) {
            let (pc, page) = (missed.pc, missed.page);
            panic!(
                "the app never reached {label} in {limit} T-states: at {pc:04X} on page {page:02X}"
            )
        }
    }

    /// Runs to the next blit and returns the frame about to be shown, which stands in UI_FRAME;
    /// the machine moves one instruction past the blit's entry.
    pub fn next_blit(&mut self) -> Vec<u8> {
        self.reach_blit();
        self.pass_blit()
    }

    /// Runs to the entry of the next blit and stops there, so the app's state can be read before the frame is checked.
    pub fn reach_blit(&mut self) {
        self.run_to("far_ui_blit", WAIT);
    }

    /// Checks the frame of the blit `reach_blit` stopped at against what the shell was told, and moves on.
    pub fn pass_blit(&mut self) -> Vec<u8> {
        let frame = self.peek(UI_FRAME, FRAME_LEN);
        let what = format!("the frame of blit {}", self.blits());
        if let Err(crate::frame_rig::Found(why)) = self.shell.try_check_at_blit(&what) {
            panic!("{why}");
        }
        self.m().resume(1);
        frame
    }

    /// The frame of the next blit and the table's values one instruction past the blit's entry,
    /// which are the state the frame was built from since nothing runs between the draw and the
    /// blit. The values are read where the machine stands, without running it on.
    pub fn next_frame(&mut self) -> (Vec<u8>, Option<Vec<u8>>) {
        let frame = self.next_blit();
        let values = self.values_here();
        (frame, values)
    }

    /// Holds `scan` down until the shell hands it to scr_key, then lets go.
    pub fn tap(&mut self, scan: u8) {
        let code = u16::from(key_code(scan));
        self.press(scan);
        loop {
            self.run_to("scr_key", WAIT);
            if self.m().regs().af >> 8 == code {
                break;
            }
            self.m().resume(1);
        }
        self.release(scan);
        self.m().resume(1);
    }

    /// Lets go of `scan`. The OS takes the same key again only after its fifth scan with no key
    /// down, so a `press` of that key first runs on until five scans have followed the release;
    /// the frames the key draws are caught after the tap returns, which running on here would pass.
    /// A test about the gap after a release calls `Machine::release_key` itself.
    pub fn release(&mut self, scan: u8) {
        self.m().release_key(scan);
        self.m().clear_port_writes();
        scans(&self.scans).release(scan);
        let shared = Arc::clone(&self.scans);
        self.shell
            .app
            .m
            .set_press_hook(Some(Box::new(move |m, key| {
                let mut counted = scans(&shared);
                counted.count(m);
                counted.check_press(key);
            })));
        self.released_at = self.shell.app.m.clock();
    }

    /// Presses `scan`, after running on until five scans have followed the last `release` if
    /// that let go of the same key, which is when the OS has forgotten it. Another key is taken at once.
    pub fn press(&mut self, scan: u8) {
        let mut waited = 0;
        loop {
            self.count_scans();
            let (seen, acks) = {
                let counted = scans(&self.scans);
                match counted.released {
                    Some((key, seen)) if key == scan && seen < RELEASE_SCANS => {
                        (seen, counted.acks)
                    }
                    _ => break,
                }
            };
            let bytes = self.os_bytes();
            assert!(
                waited < RELEASE_LIMIT,
                "{seen} scans and {acks} interrupts in {waited} T-states after the release of \
                 {scan:02X}, expected {RELEASE_SCANS} scans; interrupts may have been masked for the \
                 rest; scan code, byte 8443h and last key: {bytes:02X?}"
            );
            self.run(RELEASE_STEP);
            waited += RELEASE_STEP;
        }
        {
            let mut counted = scans(&self.scans);
            counted.released = None;
            counted.raw_press_allowed = false;
        }
        self.shell.app.m.set_press_hook(None);
        self.shell.app.m.press_key(scan);
    }

    /// The OS's scan code, its count of scans with no key down (5 after a scan with a key down, 1 or 0
    /// after four or five without) and its last key.
    fn os_bytes(&mut self) -> [u8; 3] {
        let ram = self.shell.app.m.ram_page(1);
        [ram[0x43F], ram[0x443], ram[0x445]]
    }

    /// Runs `t` T-states.
    pub fn run(&mut self, t: u32) {
        let real = self.real;
        let m = self.m();
        let run = if real {
            m.run_time(t.div_ceil(6))
        } else {
            m.run_app(t)
        };
        assert_eq!(run.stop, mcemu::Stop::Limit, "the machine stopped");
        self.drain_crossings();
    }

    /// From now on counts the far calls that start at the far entry `entry` on code page `page`, which the app
    /// makes through the stubs of that page. Arming twice keeps the count.
    pub fn count_far_calls(&mut self, page: u8, entry: &str) {
        if self.crossings.is_some() {
            return;
        }
        let (at, far_a) = (self.built.label(entry), self.built.label("far_a"));
        self.m().watch_writes(far_a, 1);
        self.crossings = Some(Crossings { page, at, taken: 0 });
    }

    /// The far calls counted since they were armed, 0 when they are not.
    pub fn far_calls(&mut self) -> u32 {
        self.drain_crossings();
        self.crossings.as_ref().map_or(0, |c| c.taken)
    }

    fn drain_crossings(&mut self) {
        let Some((page, at)) = self.crossings.as_ref().map(|c| (c.page, c.at)) else {
            return;
        };
        let writes = self.m().take_writes();
        let taken = writes
            .iter()
            .filter(|w| w.pc == at && (w.pc_physical >> 14) as u8 == page)
            .count();
        if let Some(c) = self.crossings.as_mut() {
            c.taken += taken as u32;
        }
    }

    /// The raw bytes of the status table, if it is in RAM, read once the CPU is outside any call that
    /// maps another bank: on the stub the machine runs on until it is.
    pub fn raw_table(&mut self) -> Option<Vec<u8>> {
        if !self.real {
            self.shell.at_rest();
        }
        self.raw_table_here()
    }

    /// `raw_table` without running the machine, for a read at a stop chosen on purpose: the stub's
    /// lookup runs a stub entry that reads and writes through the mapped banks, so it panics when
    /// the CPU is inside a call that maps another.
    pub fn raw_table_here(&mut self) -> Option<Vec<u8>> {
        if self.real {
            return crate::real::vat::table(self.m());
        }
        self.shell.app.assert_at_rest();
        self.m().read_var(table::VAR).map(|v| v.data)
    }

    /// Every variable the OS holds, as one string to compare a list taken before with one taken after.
    pub fn vars(&mut self) -> String {
        if self.real {
            return format!("{:?}", crate::real::vat::list(self.m()));
        }
        self.shell.at_rest();
        format!("{:?}", self.m().var_list())
    }

    /// Makes the kernel's chunk call number `call`, counted from 1, answer `status` at once with
    /// nothing read, and calls the kernel for every other.
    pub fn fail_chunk(&mut self, call: u8, status: u8) {
        const AT: u16 = FAIL_CHUNK_AT;
        let [c0, c1] = CRC_CHUNKS.to_le_bytes();
        let built = self.built;
        let [s0, s1] = SAVED_HL.to_le_bytes();
        let mut code = vec![
            0x22, s0, s1, 0x2A, c0, c1, 0x23, 0x22, c0, c1, 0x7D, 0xFE, call, 0x2A, s0, s1, 0x28,
            0x07,
        ];
        code.extend(kernel_resume(built, "kernel_crc_chunk"));
        code.extend([0x3E, status, 0xC9]);
        assert_eq!(code.len(), usize::from(FAIL_CHUNK_LEN));
        self.m().load_ram(AT, &code);
        hook_kernel_entry(self.m(), built, "kernel_crc_chunk", AT);
    }

    /// The value, 0 to 3, the table holds for each assertion.
    pub fn values(&mut self) -> Option<Vec<u8>> {
        Some(values_of(&self.raw_table()?))
    }

    /// `values` without running the machine, as `raw_table_here` reads.
    pub fn values_here(&mut self) -> Option<Vec<u8>> {
        Some(values_of(&self.raw_table_here()?))
    }

    /// How many assertions have a value, read as `values_here` does.
    pub fn settled_here(&mut self) -> usize {
        self.values_here()
            .expect("a table")
            .iter()
            .filter(|&&v| v != 0)
            .count()
    }

    /// How many assertions have a value.
    pub fn settled(&mut self) -> usize {
        self.values()
            .expect("a table")
            .iter()
            .filter(|&&v| v != 0)
            .count()
    }

    /// Holds each of `scans` down for 120,000 T-states and runs 480,000 more after it, as the
    /// shell rig's taps do, with the check going on meanwhile.
    pub fn tap_scans(&mut self, scans: &[u8]) {
        for &scan in scans {
            self.m().press_key(scan);
            self.run(120_000);
            self.m().release_key(scan);
            self.run(480_000);
        }
    }

    /// Sets the OS's ON break flag, as its interrupt does for an ON press that has come and gone.
    pub fn set_on_flag(&mut self) {
        let flags = self.peek(ON_FLAGS, 1)[0];
        self.shell.app.poke(ON_FLAGS, &[flags | 0x10]);
    }

    /// Whether the OS's ON break flag is set.
    pub fn on_flag(&mut self) -> bool {
        self.peek(ON_FLAGS, 1)[0] & 0x10 != 0
    }

    /// The number the table keeps as the next assertion to check.
    pub fn next_number(&mut self) -> u16 {
        let data = self.raw_table().expect("a table");
        u16::from_le_bytes([data[8], data[9]])
    }

    pub fn library(&self) -> &'static [u8] {
        self.built.library.as_deref().expect("a library")
    }

    pub fn depth(&mut self) -> usize {
        let at = self.shell.app.label("scr_count");
        usize::from(self.peek(at, 1)[0])
    }
}

/// The kernel's call counts once the screen has ended the job: check_end calls kernel_reset once.
pub fn ended(mut calls: [u16; 6]) -> [u16; 6] {
    calls[4] += 1;
    calls
}

/// The value, 0 to 3, a table's bytes hold for each assertion.
/// The code scr_key is called with for a scancode.
pub fn key_code(scan: u8) -> u8 {
    match scan {
        CLEAR => 6,
        F1 => 7,
        F2 => 8,
        F3 => 9,
        F4 => 10,
        F5 => 11,
        DOWN => 2,
        _ => panic!("no key code for scancode {scan:02X}"),
    }
}

pub fn values_of(data: &[u8]) -> Vec<u8> {
    let count = usize::from(u16::from_le_bytes([data[6], data[7]]));
    (0..count)
        .map(|i| crate::try_marks_rig::table_value(data, i))
        .collect()
}

/// The model's status for each value a table holds.
pub fn status_of(values: &[u8]) -> Vec<Status> {
    values
        .iter()
        .map(|&v| match v {
            0 => Status::Unchecked,
            2 => Status::Failed,
            _ => Status::Checked,
        })
        .collect()
}

/// The model on the checking screen of stage `row` with these values in the status table.
pub fn checking_model(built: &Built, values: &[u8], row: usize) -> mcui::Ui {
    let mut ui = model::ui(built, &status_of(values));
    for _ in 0..row {
        ui.press(Key::Down);
    }
    ui.press(Key::F2);
    assert!(
        matches!(ui.state(), mcui::State::Checking { .. }),
        "the model opened the checking screen"
    );
    ui
}

/// The model's reading phase of stage `row`, `read` chunks in.
pub fn reading_model(built: &Built, row: usize, read: usize) -> mcui::Ui {
    let count = table::header_of(built.library.as_ref().unwrap()).1;
    let mut ui = checking_model(built, &vec![0; usize::from(count)], row);
    assert!(ui.begin_reading(), "the model began reading");
    for _ in 0..read {
        assert!(ui.read_chunk(), "the model read a chunk");
    }
    ui
}

/// Whether the host model's kernel accepts each assertion of `library`, one verify after another on
/// a single kernel.
pub fn host_verdicts(library: &[u8]) -> Vec<bool> {
    let installed = Installed {
        name: "library".into(),
        bytes: library.to_vec(),
    };
    let count = usize::from(table::header_of(library).1);
    let lib = mcui::data::Lib::new(installed, vec![Status::Unchecked; count])
        .expect("the host model loads the library");
    (0..count).map(|i| lib.verify(i)).collect()
}

/// The values the table holds once the host's verdicts are in for the first `n` assertions and
/// the rest are unchecked.
pub fn expected_values(built: &Built, verdicts: &[bool], n: usize) -> Vec<u8> {
    let status: Vec<Status> = verdicts
        .iter()
        .enumerate()
        .map(|(i, &ok)| match (i < n, ok) {
            (false, _) => Status::Unchecked,
            (true, true) => Status::Checked,
            (true, false) => Status::Failed,
        })
        .collect();
    table::values(built, &status)
}

/// Compares a frame with the model's.
pub fn shows(what: &str, got: &[u8], ui: &mcui::Ui) {
    same_frame(what, got, &model::frame(ui));
}
