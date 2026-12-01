use crate::support::*;

/// The reader and the engine in one image.
pub const EG: Image = Image {
    code: include_bytes!(concat!(env!("OUT_DIR"), "/eg_test.bin")),
    labels: include_str!(concat!(env!("OUT_DIR"), "/eg_test.lab")),
    org: 0x4000,
};

/// Workspaces: wholly in bank B, across the border, wholly in bank C. None touches the reader's
/// bounce buffer at FE00h.
/// The same with the workspace base a constant of the build (the throwaway of the measurement).
pub const EG_FIXED_IMAGE: Image = Image {
    code: include_bytes!(concat!(env!("OUT_DIR"), "/eg_fixed_test.bin")),
    labels: include_str!(concat!(env!("OUT_DIR"), "/eg_fixed_test.lab")),
    org: 0x4000,
};

pub const WS_BELOW: u16 = 0x8400;
pub const WS_ACROSS: u16 = 0xB600;
pub const WS_ABOVE: u16 = 0xC400;

/// Where the tests put the log's buffer, in bank B, clear of the workspaces, the reader and the test driver.
pub const LOG_AT: u16 = 0xB100;
pub const LOG_MOVED: u16 = 0xB300;

/// Where eg_resolve writes in the tests, 448 bytes clear of the logs and the workspaces.
pub const TERM_AT: u16 = 0xB440;
pub const TERM_MAX: u16 = 0x1B0;
pub const EG_LOG_MAX: usize = 304;

/// The library's own checksum, from its header, as a saved log carries it.
pub fn crc(library: &[u8]) -> u32 {
    u32::from_le_bytes([library[4], library[5], library[6], library[7]])
}

pub const OK: u8 = 0;
pub const BARRED: u8 = 80;
pub const NO_GOAL: u8 = 81;
pub const NOT_OPEN: u8 = 82;
pub const NOT_ASSERTION: u8 = 83;
pub const FORWARD: u8 = 84;
pub const NO_HYP: u8 = 85;
pub const BARE: u8 = 86;
pub const CAP_GOALS: u8 = 87;
pub const CAP_UNKNOWNS: u8 = 88;
pub const CAP_HEAP: u8 = 89;
pub const CONSTRUCTOR: u8 = 90;
pub const OCCURS: u8 = 91;
pub const DISTINCT: u8 = 92;
pub const TOO_LARGE: u8 = 93;
pub const MORE: u8 = 94;
pub const BAD_LOG: u8 = 95;
pub const LIBRARY: u8 = 96;
pub const THEOREM: u8 = 97;
pub const UNDO_NONE: u8 = 98;
pub const CAP_CONDS: u8 = 99;
pub const NO_SESSION: u8 = 100;
pub const NO_TERM: u8 = 101;

pub const LOG_LENGTH: u8 = 1;
pub const LOG_MAGIC: u8 = 2;
pub const LOG_VERSION: u8 = 3;
pub const LOG_LIBRARY: u8 = 4;
pub const LOG_SUM: u8 = 5;
pub const LOG_THEOREM: u8 = 6;
pub const LOG_TAG: u8 = 7;
pub const LOG_MARK: u8 = 8;
pub const LOG_REPLAY: u8 = 9;

/// A constant of the image, from its label file.
pub fn k(name: &str) -> usize {
    constant_of(EG.labels, name) as usize
}

/// The caller's side of the engine: a reader rig with a library open and a workspace placed at
/// `base`.
pub struct Eg {
    pub rig: Rig,
    pub base: u16,
    /// The deepest stack of any call so far, by entry, when the stack is probed.
    pub depths: Option<std::collections::BTreeMap<String, usize>>,
    /// Set to have the next call profiled; the result is added to `profiled`.
    pub profile: Option<crate::profile::Profile>,
    pub profiled: Vec<crate::profile::Profile>,
}

/// Where a probed stack starts, in bank B clear of the workspaces, the reader's state and the
/// driver; the 768 bytes below it are watched.
pub const STACK_TOP: u16 = 0x9800;
pub const STACK_ROOM: u16 = 0x300;

impl Eg {
    pub fn new(library: &[u8], base: u16) -> Eg {
        Eg::with_image(EG, library, base)
    }

    pub fn with_image(image: Image, library: &[u8], base: u16) -> Eg {
        let mut rig = Rig::with_image(image);
        rig.load(library);
        rig.open_ok();
        rig.sp = 0xFF00;
        Eg {
            rig,
            base,
            depths: None,
            profile: None,
            profiled: Vec::new(),
        }
    }

    pub fn regs(&self, a: u8, hl: u16) -> Regs {
        Regs {
            a,
            hl,
            ix: self.base,
            iy: 0x2468,
            ..Regs::default()
        }
    }

    /// Puts the stack in bank B and records, for every call after this, the deepest write below
    /// the stack pointer the engine was entered with.
    pub fn probe_stack(&mut self) {
        self.rig.sp = STACK_TOP;
        self.depths = Some(Default::default());
    }

    pub fn call(&mut self, entry: &str, regs: Regs) -> Out {
        if let Some(mut profile) = self.profile.take() {
            let out = self.call_profiled(entry, regs, &mut profile);
            self.profiled.push(profile);
            return out;
        }
        let probing = self.depths.is_some();
        if probing {
            self.rig.m.watch_writes(STACK_TOP - STACK_ROOM, STACK_ROOM);
        }
        let out = self.rig.call(entry, regs);
        if probing {
            let driver = self.rig.label("CALL_ENTRY")..self.rig.label("CALL_NOP");
            let writes = self.rig.m.take_writes();
            self.rig.m.unwatch_writes();
            let low = writes
                .iter()
                .filter(|w| !driver.contains(&w.pc))
                .map(|w| w.addr)
                .min();
            let depth = low.map_or(0, |a| usize::from(STACK_TOP - 2 - a));
            let seen = self.depths.as_mut().unwrap();
            let at = seen.entry(entry.to_string()).or_default();
            *at = (*at).max(depth);
        }
        assert_eq!(out.iy, 0x2468, "{entry} kept IY");
        out
    }

    pub fn apply(&mut self, goal: u8, number: usize) -> Out {
        let regs = self.regs(goal, number as u16);
        self.call("EG_APPLY", regs)
    }

    pub fn start(&mut self, theorem: usize) -> u8 {
        let regs = self.regs(0xA5, theorem as u16);
        self.call("EG_START", regs).status()
    }

    /// The log's header for the session's theorem, at `at`.
    pub fn log_start(&mut self, at: u16) -> u8 {
        let mut regs = self.regs(0xA5, at);
        regs.de = 0x5A5A;
        self.call("EG_LOG_START", regs).status()
    }

    pub fn log_append(&mut self, at: u16, goal: u8, word: u16) -> u8 {
        let mut regs = self.regs(goal, at);
        regs.de = word;
        self.call("EG_LOG_APPEND", regs).status()
    }

    pub fn log_screen(&mut self, at: u16, goal: u8) -> u8 {
        let regs = self.regs(goal, at);
        self.call("EG_LOG_SCREEN", regs).status()
    }

    /// The log at `at` as its count says.
    pub fn log_bytes(&mut self, at: u16) -> Vec<u8> {
        let head = self.rig.peek(at, 16);
        let count = usize::from(u16::from_le_bytes([head[12], head[13]]));
        self.rig.peek(at, 16 + 3 * count)
    }

    /// Puts `bytes` at `at` and opens them as a log.
    pub fn open(&mut self, at: u16, bytes: &[u8]) -> Out {
        self.rig.poke(at, bytes);
        let mut regs = self.regs(0xA5, at);
        regs.bc = bytes.len() as u16;
        self.call("EG_OPEN", regs)
    }

    pub fn replay(&mut self, at: u16, budget: u16) -> Out {
        let mut regs = self.regs(0xA5, at);
        regs.bc = budget;
        self.call("EG_REPLAY", regs)
    }

    pub fn undo(&mut self, at: u16) -> Out {
        let regs = self.regs(0xA5, at);
        self.call("EG_UNDO", regs)
    }

    /// eg_resolve of the term at `offset` into TERM_AT with room for `limit` bytes: the status and
    /// the bytes written.
    pub fn resolve(&mut self, offset: usize, limit: u16) -> (u8, Vec<u8>) {
        let mut regs = self.regs(0xA5, offset as u16);
        regs.de = TERM_AT;
        regs.bc = limit;
        let out = self.call("EG_RESOLVE", regs);
        let status = out.status();
        let bytes = if status == OK {
            self.rig.peek(TERM_AT, usize::from(out.bc))
        } else {
            Vec::new()
        };
        (status, bytes)
    }

    /// eg_following: the status and E.
    pub fn following(&mut self, after: u8) -> (u8, u8) {
        let mut regs = self.regs(after, 0x5A5A);
        regs.de = 0x5A5A;
        let out = self.call("EG_FOLLOWING", regs);
        (out.status(), out.de as u8)
    }

    /// eg_goal: the status and the entry's address.
    pub fn goal_at(&mut self, goal: u8) -> (u8, u16) {
        let out = self.call("EG_GOAL", self.regs(goal, 0x5A5A));
        (out.status(), out.hl)
    }

    /// eg_counts: the status and the registers.
    pub fn counts(&mut self) -> (u8, Out) {
        let mut regs = self.regs(0xA5, 0x5A5A);
        regs.bc = 0x5A5A;
        regs.de = 0x5A5A;
        let out = self.call("EG_COUNTS", regs);
        (out.status(), out)
    }

    /// Moves the workspace to `base` as TI-OS moves a variable: the old place is overwritten.
    pub fn move_to(&mut self, base: u16) {
        let ws = self.workspace();
        self.rig.poke(self.base, &vec![0x5A; k("EG_SIZE")]);
        self.rig.poke(base, &ws);
        self.base = base;
    }

    /// The ranges a call of the engine may write: its workspace, its fixed block, the reader's
    /// state, the stack and the reader's bounce buffer under it.
    pub fn may_write(&self) -> Vec<(usize, usize)> {
        let at = |name: &str| k(name);
        vec![
            (usize::from(self.base), at("EG_SIZE")),
            (at("EG_FIXED"), at("EG_FIXED_SIZE")),
            (at("LIB_STATE"), at("LIB_STATE_SIZE")),
            (0xFE00, 0x100),
            (at("TEST_TARGET"), at("WALK_MORE") + 1 - at("TEST_TARGET")),
        ]
    }

    /// Runs `f` with every write to 8000h to FFFFh recorded, and gives back the writes outside
    /// `may_write`.
    pub fn strays(&mut self, f: impl FnOnce(&mut Eg)) -> Vec<u16> {
        self.rig.m.watch_writes(0x8000, 0x8000);
        f(self);
        let writes = self.rig.m.take_writes();
        self.rig.m.unwatch_writes();
        let ok = self.may_write();
        writes
            .iter()
            .map(|w| w.addr)
            .filter(|&a| {
                !ok.iter()
                    .any(|&(at, len)| (at..at + len).contains(&usize::from(a)))
            })
            .collect()
    }

    pub fn workspace(&mut self) -> Vec<u8> {
        self.rig.peek(self.base, k("EG_SIZE"))
    }

    pub fn word(&mut self, offset: usize) -> u16 {
        let b = self.rig.peek(self.base + offset as u16, 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    pub fn var(&mut self, name: &str) -> u8 {
        self.rig.peek(self.base + k(name) as u16, 1)[0]
    }

    pub fn bytes(&mut self, offset: usize, len: usize) -> Vec<u8> {
        self.rig.peek(self.base + offset as u16, len)
    }
}
