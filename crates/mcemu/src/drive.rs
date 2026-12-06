//! Driving the launched app by keys: the labels of a build, the keypad's scancodes, a tap that keeps
//! the OS's gap between presses, and the waits that bring the app to its key wait.

use crate::{Machine, Reached, Run, Stop};
use std::fmt;

/// The address of `name` in the text of a build's label file, `name = $4A3C` a line, compared
/// without regard to case.
pub fn find_label(labels: &str, name: &str) -> Option<u16> {
    labels.lines().find_map(|line| {
        let (key, value) = line.split_once(" = ")?;
        key.eq_ignore_ascii_case(name)
            .then(|| u16::from_str_radix(&value[1..], 16).unwrap())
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
const KBD_KEY: u16 = 0x8445;
/// What port 7 reads while bank B shows the RAM the app keeps its variables in, and the page port 5
/// shows in bank C inside a reader, fm or kernel call.
const RAM_BANK_B: u8 = 0x81;
const SPARE_PAGE: u8 = 3;
const FLASH_PAGE_SIZE: usize = 0x4000;
/// T-states a key is held down for, and the longest the machine runs on after its release for the
/// scan code to clear (five scans of 9.3 ms is 280,000 at 6 MHz).
const HOLD: u32 = 120_000;
const CLEAR_LIMIT: u32 = 2_000_000;
const SLICE: u32 = 20_000;

/// Holds `scan` for `hold` T-states, releases it and runs `after` more, as the tests tap a key. Gives
/// back the run of the first stretch that did not end at its limit, the app having left or stopped.
pub fn tap_for(m: &mut Machine, scan: u8, hold: u32, after: u32) -> Result<(), Run> {
    m.press_key(scan);
    let held = m.run_app(hold);
    if held.stop != Stop::Limit {
        return Err(held);
    }
    m.release_key(scan);
    let rest = m.run_app(after);
    if rest.stop != Stop::Limit {
        return Err(rest);
    }
    Ok(())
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
    /// The named point was entered this many times already since the last key.
    Past(String, u32),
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
            Fail::Past(name, n) => {
                write!(f, "{name} was entered {n} times since the last key already")
            }
        }
    }
}

/// The app on the stub OS, driven by keys from its boot to its key wait and from key wait to key wait.
pub struct Driver {
    pub m: Machine,
    base: u8,
    wait: u16,
    /// Whether the app has reached app_wait since the last key it was given: it stands there or
    /// blocks in app_key.
    idle: bool,
    /// How many times the point `tap` was told to count was the next to run since the last key.
    counted: u32,
}

impl Driver {
    /// A launched app, not yet run: `wait` is the address of app_wait on page `base`.
    pub fn new(m: Machine, base: u8, wait: u16) -> Driver {
        Driver {
            m,
            base,
            wait,
            idle: false,
            counted: 0,
        }
    }

    fn physical(&self, at: u16) -> usize {
        usize::from(self.base) * FLASH_PAGE_SIZE + usize::from(at - 0x4000)
    }

    /// What ended a run that came back short of the point asked for: the machine stopped, or the
    /// limit passed.
    fn gave_up(&mut self, what: String) -> Fail {
        let (pc, page) = (self.m.pc(), self.m.in_port(6));
        match self.m.resume(1).stop {
            Stop::Limit => Fail::Limit { what, pc, page },
            stop => Fail::Stopped(stop),
        }
    }

    /// Runs on for `budget` T-states, or until `stop` hits, and counts how many times the instruction
    /// at `at` on the base page was the next to run. The run goes on past a hit, except the last
    /// one `stop` allows, where the machine stays.
    fn watch(&mut self, at: u16, budget: u32, stop: Option<u32>) -> Result<u32, Fail> {
        let (start, mut hits) = (self.m.clock(), 0);
        loop {
            let spent = self.m.clock().wrapping_sub(start);
            if spent >= budget || stop == Some(hits) {
                return Ok(hits);
            }
            if self.m.physical_pc() == self.physical(at) {
                self.m.resume(1);
                continue;
            }
            match self.m.run_to(self.base, at, budget - spent) {
                Reached::Target => hits += 1,
                Reached::Vector38 => {}
                Reached::Limit => {
                    if self.m.clock().wrapping_sub(start) < budget {
                        return Err(self.gave_up("the run ended early".into()));
                    }
                    return Ok(hits);
                }
            }
        }
    }

    /// Whether the OS has cleared its last-key byte. Inside a reader, fm or kernel call bank B can
    /// show the library's flash page and bank C the spare RAM page, so the byte is not read there.
    fn cleared(&mut self) -> bool {
        let in_call = self.m.in_port(7) != RAM_BANK_B || self.m.in_port(5) == SPARE_PAGE;
        !in_call && self.m.read_ram(KBD_KEY, 1)[0] == 0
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

    /// Gives the app `key` as a hand does: held for `HOLD` T-states, then released, and run on until
    /// the OS has cleared its last-key byte. The app is settled if it reached app_wait on the way;
    /// `settle` waits for the rest. A key `_GetKey` keeps to itself leaves the app as idle as it was.
    ///
    /// With a `count` of `(at, n)` the run counts the times the instruction at `at` is the next to
    /// run, from the press, and stops at the `n`th if that comes after the release, in the middle of the
    /// wait for the byte, which the next tap finishes; `reach` goes on from there.
    pub fn tap(&mut self, key: &Key, count: Option<(u16, u32)>) -> Result<(), Fail> {
        self.clear(key)?;
        let prior = self.idle && key.silent;
        let (at, goal) = count.map_or((self.wait, None), |(at, n)| (at, Some(n)));
        self.m.press_key(key.scan);
        let mut hits = self.watch(at, HOLD, None)?;
        self.m.release_key(key.scan);
        let mut spent = 0;
        while goal.is_none_or(|n| hits < n) && !self.cleared() {
            if spent >= CLEAR_LIMIT {
                return Err(self.gave_up(format!(
                    "the OS held {} in {CLEAR_LIMIT} T-states",
                    key.name
                )));
            }
            hits += self.watch(at, SLICE, goal.map(|n| n.saturating_sub(hits)))?;
            spent += SLICE;
        }
        self.idle = prior || (goal.is_none() && hits > 0);
        self.counted = if goal.is_some() { hits } else { 0 };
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

    /// Runs on until the instruction at `at` has been the next to run `n` times since the last key,
    /// each within `limit` T-states; the tap that took the key counted its share. Past `n` already
    /// is an error. `name` is what the point is called in the errors.
    pub fn reach(&mut self, at: u16, name: &str, n: u32, limit: u32) -> Result<(), Fail> {
        if n < self.counted {
            return Err(Fail::Past(name.into(), self.counted));
        }
        let base = self.base;
        while self.counted < n {
            if self.m.physical_pc() == self.physical(at) {
                self.m.resume(1);
            }
            if run_to_label(&mut self.m, base, at, limit).is_err() {
                return Err(
                    self.gave_up(format!("the app never reached {name} in {limit} T-states"))
                );
            }
            self.counted += 1;
        }
        self.idle = false;
        Ok(())
    }
}
