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
}

impl Eg {
    pub fn new(library: &[u8], base: u16) -> Eg {
        Eg::with_image(EG, library, base)
    }

    pub fn with_image(image: Image, library: &[u8], base: u16) -> Eg {
        let mut rig = Rig::with_image(image);
        rig.load(library);
        rig.open_ok();
        rig.sp = 0xFF00;
        Eg { rig, base }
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

    pub fn call(&mut self, entry: &str, regs: Regs) -> Out {
        let out = self.rig.call(entry, regs);
        assert_eq!(out.iy, 0x2468, "{entry} kept IY");
        out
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
