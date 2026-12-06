//! Driving the launched app by keys: the labels of a build, the keypad's scancodes, a tap that keeps
//! the OS's gap between presses, and the waits that bring the app to its key wait.

use crate::{Machine, Reached, ReachedEither, Stop};
use std::fmt;

/// The address of `name` in the text of a build's label file, `name = $4A3C` a line, compared
/// without regard to case. A line whose value is not `$hhhh` is skipped.
pub fn find_label(labels: &str, name: &str) -> Option<u16> {
    labels.lines().find_map(|line| {
        let (key, value) = line.split_once(" = ")?;
        if !key.eq_ignore_ascii_case(name) {
            return None;
        }
        u16::from_str_radix(value.strip_prefix('$')?, 16).ok()
    })
}

pub const F1: u8 = 0x35;
pub const F2: u8 = 0x34;
pub const F3: u8 = 0x33;
pub const F4: u8 = 0x32;
pub const F5: u8 = 0x31;
pub const ENTER: u8 = 0x09;
pub const CLEAR: u8 = 0x0F;
pub const DOWN: u8 = 0x01;
pub const LEFT: u8 = 0x02;
pub const RIGHT: u8 = 0x03;
pub const UP: u8 = 0x04;
pub const SECOND: u8 = 0x36;
pub const MODE: u8 = 0x37;
/// The key that carries the letter A, and 2nd+1, which the app ignores.
pub const LETTER: u8 = 0x2F;
pub const ONE: u8 = 0x22;

/// One key of the keypad: the name a script gives it, its scancode, and whether `_GetKey` keeps it
/// to itself, as it does a modifier, so the app sees nothing until the key after it.
#[derive(Debug)]
pub struct Key {
    pub name: &'static str,
    pub scan: u8,
    pub silent: bool,
}

const fn key(name: &'static str, scan: u8) -> Key {
    Key {
        name,
        scan,
        silent: false,
    }
}

const fn modifier(name: &'static str, scan: u8) -> Key {
    Key {
        name,
        scan,
        silent: true,
    }
}

/// The keys by name: the constants above under the names the rigs give them, and the keypad's others
/// under the legend printed on the key. A scancode is one more than the key's place in the table
/// of `_GetKey`'s codes, which the stub's key tests compare with the reference OS.
pub const KEYS: &[Key] = &[
    key("F1", F1),
    key("F2", F2),
    key("F3", F3),
    key("F4", F4),
    key("F5", F5),
    key("ENTER", ENTER),
    key("CLEAR", CLEAR),
    key("DOWN", DOWN),
    key("LEFT", LEFT),
    key("RIGHT", RIGHT),
    key("UP", UP),
    modifier("SECOND", SECOND),
    modifier("2ND", SECOND),
    modifier("ALPHA", 0x30),
    key("MODE", MODE),
    key("LETTER", LETTER),
    key("ONE", ONE),
    key("0", 0x21),
    key("1", ONE),
    key("2", 0x1A),
    key("3", 0x12),
    key("4", 0x23),
    key("5", 0x1B),
    key("6", 0x13),
    key("7", 0x24),
    key("8", 0x1C),
    key("9", 0x14),
    key("MATH", LETTER),
    key("X^2", 0x2D),
    key("X^-1", 0x2E),
    key("SIN", 0x26),
    key("COS", 0x1E),
    key("TAN", 0x16),
    key("PRGM", 0x1F),
    key("(", 0x1D),
    key(")", 0x15),
    key("MUL", 0x0C),
    key("*", 0x0C),
    key("DIV", 0x0D),
    key("ADD", 0x0A),
    key("SUB", 0x0B),
    key("POWER", 0x0E),
    key("NEG", 0x11),
    key("DOT", 0x19),
    key("COMMA", 0x25),
    key("DEL", 0x38),
    key("VARS", 0x17),
    key("STAT", 0x20),
    key("APPS", 0x27),
    key("XTON", 0x28),
    key("STO", 0x2A),
    key("LN", 0x2B),
    key("LOG", 0x2C),
    key("GRAPH", 0x31),
    key("TRACE", 0x32),
    key("ZOOM", 0x33),
    key("WINDOW", 0x34),
    key("Y=", 0x35),
    key("^", 0x0E),
    key("/", 0x0D),
    key("+", 0x0A),
    key("-", 0x0B),
    key(".", 0x19),
    key(",", 0x25),
];

/// The key a script calls `name`, in either case.
pub fn key_named(name: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.name.eq_ignore_ascii_case(name))
}

/// The OS's last-key byte, which the stub clears at the fifth keypad scan with no key down.
pub const KBD_KEY: u16 = 0x8445;
/// What port 7 reads while bank B shows the RAM the app keeps its variables in.
pub const RAM_BANK_B: u8 = 0x81;
/// The page port 5 shows in bank C inside a reader, fm or kernel call (LIB_SPARE_PAGE in lib/ram.inc).
pub const SPARE_PAGE: u8 = 3;
const FLASH_PAGE_SIZE: usize = 0x4000;
/// T-states a key is held down for, and the longest the machine runs on after its release for the
/// scan code to clear (five scans of 9.3 ms is 280,000 at 6 MHz).
const HOLD: u32 = 120_000;
const CLEAR_LIMIT: u32 = 2_000_000;
const SLICE: u32 = 20_000;

/// Whether the CPU is inside a reader, fm or kernel call, where bank B can show the library's flash
/// page and bank C the spare RAM page. It reads ports 5 and 7, which have no side effects.
pub fn in_call(m: &mut Machine) -> bool {
    m.in_port(7) != RAM_BANK_B || m.in_port(5) == SPARE_PAGE
}

/// Where `run_to_label` gave up: the pc and the page port 6 shows.
#[derive(Debug, PartialEq, Eq)]
pub struct Missed {
    pub pc: u16,
    pub page: u8,
}

/// Runs to the instruction at `at` of flash page `page` and leaves the machine there, within `limit`
/// T-states, passing the interrupt vector.
pub fn run_to_label(m: &mut Machine, page: u8, at: u16, limit: u32) -> Result<(), Missed> {
    let start = m.clock();
    loop {
        match m.run_to(page, at, limit) {
            Reached::Target => return Ok(()),
            Reached::Vector38 => {}
            Reached::Limit => {
                return Err(Missed {
                    pc: m.pc(),
                    page: m.in_port(6),
                });
            }
        }
        if m.clock().wrapping_sub(start) >= limit {
            return Err(Missed {
                pc: m.pc(),
                page: m.in_port(6),
            });
        }
    }
}

/// Why a wait or a tap ended without the app reaching the point it was sent to.
#[derive(Debug, PartialEq, Eq)]
pub enum Fail {
    /// The limit passed first; the machine was at `pc` on `page`.
    Limit { what: String, pc: u16, page: u8 },
    /// The app left or the machine stopped.
    Stopped(Stop),
    /// A key was down where the app must be at rest.
    KeyDown(u8),
    /// The app was at rest after `seen` of the `wanted` entries of scr_idle a tap counts.
    Settled { seen: u32, wanted: u32 },
    /// The limit passed before the next entry of scr_idle a tap counts; the machine was at `pc` on
    /// `page`.
    Missed { limit: u32, pc: u16, page: u8 },
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::Limit { what, pc, page } => {
                write!(f, "{what}: at {pc:04X} on page {page:02X}")
            }
            Fail::Stopped(Stop::Exited) => write!(f, "the app left to the home screen"),
            Fail::Stopped(Stop::Returned) => write!(f, "the app returned from its entry point"),
            Fail::Stopped(stop) => write!(f, "the machine stopped: {stop:?}"),
            Fail::KeyDown(scan) => write!(f, "key {scan:02X} is down"),
            Fail::Settled { seen, wanted } => write!(
                f,
                "the app settled after {seen} of {wanted} entries of scr_idle since the key's release"
            ),
            Fail::Missed { limit, pc, page } => write!(
                f,
                "the app never reached scr_idle in {limit} T-states: at {pc:04X} on page {page:02X}"
            ),
        }
    }
}

/// What a tap counts once the key is up: entries of the instruction at `at`, up to the `n`th, each
/// reached within `limit` T-states of the one before.
#[derive(Clone, Copy, Debug)]
pub struct Count {
    pub at: u16,
    pub n: u32,
    pub limit: u32,
}

/// What the app passed on its way: the idle call, or app_wait where the shell blocks in app_key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    Idle,
    Wait,
}

/// The app on the stub OS, driven by keys from its boot to its key wait and from key wait to key wait.
pub struct Driver {
    pub m: Machine,
    base: u8,
    wait: u16,
    /// Whether the app has reached app_wait since the last key it was given: it stands there or
    /// blocks in app_key.
    idle: bool,
}

impl Driver {
    /// A launched app, not yet run: `wait` is the address of app_wait on page `base`.
    pub fn new(m: Machine, base: u8, wait: u16) -> Driver {
        Driver {
            m,
            base,
            wait,
            idle: false,
        }
    }

    fn physical(&self, at: u16) -> usize {
        usize::from(self.base) * FLASH_PAGE_SIZE + usize::from(at - 0x4000)
    }

    /// Where a run that came back short of the point asked for stands, `Ok((pc, page))` when only
    /// the limit passed and the machine stopped in the app's own code otherwise.
    fn stood(&mut self) -> Result<(u16, u8), Fail> {
        let (pc, page) = (self.m.pc(), self.m.in_port(6));
        match self.m.resume(1).stop {
            Stop::Limit => Ok((pc, page)),
            stop => Err(Fail::Stopped(stop)),
        }
    }

    /// What ended a run that came back short of the point asked for: the machine stopped, or the
    /// limit passed.
    fn gave_up(&mut self, what: String) -> Fail {
        match self.stood() {
            Ok((pc, page)) => Fail::Limit { what, pc, page },
            Err(fail) => fail,
        }
    }

    /// Runs on for `budget` T-states, or until `each` answers true for an event, and tells it each
    /// time the instruction at `idle` or app_wait is the next to run, the machine standing there
    /// after the one it answers true for. Without an `idle` only app_wait is an event.
    fn run_events(
        &mut self,
        idle: Option<u16>,
        budget: u32,
        each: &mut dyn FnMut(Event) -> bool,
    ) -> Result<(), Fail> {
        let start = self.m.clock();
        let (first, second) = (idle.unwrap_or(self.wait), self.wait);
        loop {
            let spent = self.m.clock().wrapping_sub(start);
            if spent >= budget {
                return Ok(());
            }
            let at = self.m.physical_pc();
            if at == self.physical(first) || at == self.physical(second) {
                let run = self.m.resume(1);
                if run.stop != Stop::Limit {
                    return Err(Fail::Stopped(run.stop));
                }
                continue;
            }
            match self
                .m
                .run_to_either(self.base, first, second, budget - spent)
            {
                ReachedEither::First => {
                    let event = if idle.is_some() {
                        Event::Idle
                    } else {
                        Event::Wait
                    };
                    if each(event) {
                        return Ok(());
                    }
                }
                ReachedEither::Second => {
                    if each(Event::Wait) {
                        return Ok(());
                    }
                }
                ReachedEither::Vector38 => {}
                ReachedEither::Limit => {
                    if self.m.clock().wrapping_sub(start) < budget {
                        return Err(self.gave_up("the run ended early".into()));
                    }
                    return Ok(());
                }
            }
        }
    }

    /// Whether the OS has cleared its last-key byte. Inside a reader, fm or kernel call bank B can
    /// show the library's flash page and bank C the spare RAM page, so the byte is not read there.
    fn cleared(&mut self) -> bool {
        !in_call(&mut self.m) && self.m.read_ram(KBD_KEY, 1)[0] == 0
    }

    /// Runs on until `cleared`, which is what lets the same key be taken again.
    fn clear(&mut self, key: &Key) -> Result<(), Fail> {
        for _ in 0..CLEAR_LIMIT / SLICE {
            if self.cleared() {
                return Ok(());
            }
            let run = self.m.run_app(SLICE);
            if run.stop != Stop::Limit {
                return Err(Fail::Stopped(run.stop));
            }
        }
        Err(self.gave_up(format!(
            "the OS held {} in {CLEAR_LIMIT} T-states",
            key.name
        )))
    }

    /// Gives the app `key` as a hand does: held for `HOLD` T-states, then released. The key is up
    /// again on every way out. Without a `count` the machine then runs on until the OS has cleared
    /// its last-key byte, and the app is settled if it reached app_wait on the way; `settle` waits
    /// for the rest. A key `_GetKey` keeps to itself leaves the app as idle as it was.
    ///
    /// With a `count` nothing is counted while the key is down. Once it is up the run counts the
    /// entries of `count.at` and leaves the machine at the `n`th, in the middle of the OS's wait for
    /// the byte, which the next tap finishes; the app is not settled, so `settle` goes on from there.
    /// If the app is at rest before the `n`th, the tap fails at once.
    pub fn tap(&mut self, key: &Key, count: Option<Count>) -> Result<(), Fail> {
        self.clear(key)?;
        let mut rest = self.idle && key.silent;
        let idle = count.map(|c| c.at);
        self.m.press_key(key.scan);
        let held = self.run_events(idle, HOLD, &mut |event| {
            rest = event == Event::Wait;
            false
        });
        self.m.release_key(key.scan);
        held?;
        let Some(count) = count else {
            let mut spent = 0;
            while !self.cleared() {
                if spent >= CLEAR_LIMIT {
                    return Err(self.gave_up(format!(
                        "the OS held {} in {CLEAR_LIMIT} T-states",
                        key.name
                    )));
                }
                self.run_events(None, SLICE, &mut |_| {
                    rest = true;
                    false
                })?;
                spent += SLICE;
            }
            self.idle = rest;
            return Ok(());
        };
        self.idle = false;
        let wanted = count.n;
        if rest {
            return Err(Fail::Settled { seen: 0, wanted });
        }
        let mut seen = 0;
        while seen < wanted {
            let mut got = None;
            self.run_events(idle, count.limit, &mut |event| {
                got = Some(event);
                true
            })?;
            match got {
                Some(Event::Idle) => seen += 1,
                Some(Event::Wait) => return Err(Fail::Settled { seen, wanted }),
                None => {
                    let limit = count.limit;
                    let (pc, page) = self.stood()?;
                    return Err(Fail::Missed { limit, pc, page });
                }
            }
        }
        Ok(())
    }

    /// Runs until no key is down and the app is at rest: it has reached app_wait on its base page,
    /// where the shell blocks in app_key when scr_idle has nothing more to do and no key waits. The
    /// limit is in T-states from the call, and an error when it passes.
    pub fn settle(&mut self, limit: u32) -> Result<(), Fail> {
        if let Some(scan) = (0..64).find(|&s| self.m.key_is_down(s)) {
            return Err(Fail::KeyDown(scan));
        }
        if !self.idle {
            let (base, wait) = (self.base, self.wait);
            if run_to_label(&mut self.m, base, wait, limit).is_err() {
                return Err(self.gave_up(format!("the app never settled in {limit} T-states")));
            }
            self.idle = true;
        }
        Ok(())
    }
}
