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
