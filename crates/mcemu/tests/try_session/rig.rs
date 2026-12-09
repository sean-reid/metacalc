//! A caller of the app's routines with a register file of its own: the engine takes IX, which
//! `App::call` fixes, and the tests watch every write of a call and read the interrupt state back.

use crate::app::*;
use crate::realos::BASE;
use mcemu::{Machine, Reached, Regs, Write};

/// The driver and the stack of a call, in the 69 bytes of saveSScreen between APP_STAGE's end and
/// TRY_VARS, clear of every region of the app and of the heap the workspace lies in.
pub const DRIVER_AT: u16 = 0x8986;
pub const STACK_TOP: u16 = 0x89CB;
pub const STACK_ROOM: u16 = 59;
const FLAGS: u16 = 0x89F0;
/// The most T-states a call may take, each stretch between two interrupts and all of them together.
const LIMIT: u32 = 200_000_000;
const WAITS: u8 = 64;
/// Where the driver jumps to when the call returns: an address near the end of every page that no
/// code of the app runs at, so the run stops there with the callee's page still mapped.
const STOP: u16 = 0x7FE0;

/// Workspaces below C000h and across it, in user RAM above the variables of a fresh stub OS.
pub const WS_BELOW: u16 = 0xA000;
pub const WS_ACROSS: u16 = 0xB600;

/// An engine constant from the label file of an app build; they do not depend on the library.
pub fn k(name: &str) -> usize {
    plain().label(name) as usize
}

pub struct Caller {
    pub app: App,
    /// The addresses and the length a watched call records the writes to.
    pub watch: (u16, u16),
    /// Stops of the next call, in the order the code reaches them: the call runs to each, hands the registers to `with`,
    /// which may change them, and goes on. A call that never reaches one fails.
    pub pauses: Vec<Pause>,
}

/// An instruction a call stops at, on `page`, and what is done with the registers there.
pub struct Pause {
    pub page: u8,
    pub at: u16,
    pub with: Box<dyn FnOnce(&mut Regs)>,
}

/// What a call came back with.
pub struct Back {
    pub regs: Regs,
    pub tstates: u32,
    pub ports: (u8, u8, u8),
    pub writes: Vec<Write>,
    /// How many interrupts the OS took during the call.
    pub interrupts: u32,
}

/// The most the stub OS's interrupt handler takes of the stack with no ON edge: the return address and
/// one call (crates/mcemu/stub/os.z80's header).
pub const STUB_HANDLER_FRAME: u16 = 4;

impl Back {
    pub fn status(&self) -> u8 {
        (self.regs.af >> 8) as u8
    }
}

impl Caller {
    pub fn boot(built: &'static Built) -> Caller {
        let mut app = App::boot(built);
        app.driver = DRIVER_AT;
        app.stack = STACK_TOP;
        app.scratch = vec![
            (DRIVER_AT, DRIVER_AT + 8),
            (STACK_TOP - STACK_ROOM, STACK_TOP),
        ];
        Caller {
            app,
            watch: (0x8000, 0x8000),
            pauses: Vec::new(),
        }
    }

    /// The app started from the APPS menu of the reference OS and left at its key wait.
    pub fn on_real_os(built: &'static Built) -> Caller {
        let mut app = App::on_real_os(built);
        app.driver = DRIVER_AT;
        app.stack = STACK_TOP;
        app.scratch = vec![
            (DRIVER_AT, DRIVER_AT + 8),
            (STACK_TOP - STACK_ROOM, STACK_TOP),
        ];
        Caller {
            app,
            watch: (0x8000, 0x8000),
            pauses: Vec::new(),
        }
    }

    pub fn m(&mut self) -> &mut Machine {
        &mut self.app.m
    }

    /// Calls `label` with port 6 on `page`, interrupts on or off as asked, IX as given, and
    /// the writes of the call recorded when `watch` is set. The call ends at
    /// STOP.
    pub fn call(
        &mut self,
        page: u8,
        label: &str,
        input: In,
        ix: u16,
        ei: bool,
        watch: bool,
    ) -> Back {
        let target = self.app.label(label);
        self.call_at(page, target, label, input, ix, ei, watch)
    }

    /// `call` for a routine at `target`, which `what` names in a failure.
    #[allow(clippy::too_many_arguments)]
    pub fn call_at(
        &mut self,
        page: u8,
        target: u16,
        what: &str,
        input: In,
        ix: u16,
        ei: bool,
        watch: bool,
    ) -> Back {
        let stop = STOP;
        let [lo, hi] = target.to_le_bytes();
        let [slo, shi] = stop.to_le_bytes();
        let driver = self.app.driver;
        let sp = self.app.stack;
        let watched = self.watch;
        let m = &mut self.app.m;
        m.load_ram(driver, &[0xCD, lo, hi, 0xC3, slo, shi]);
        m.out_port(0x06, page);
        m.set_regs(&Regs {
            af: u16::from(input.a) << 8 | u16::from(input.f),
            bc: input.bc,
            de: input.de,
            hl: input.hl,
            ix,
            iy: FLAGS,
            sp,
            pc: driver,
            af2: 0x2222,
            bc2: 0x3333,
            de2: 0x4444,
            hl2: 0x5555,
            i: 0xFF,
            iff1: u8::from(ei),
            iff2: u8::from(ei),
            im: 1,
        });
        if watch {
            m.watch_writes(watched.0, watched.1);
        }
        let start = m.clock();
        let mut interrupts = 0;
        for pause in std::mem::take(&mut self.pauses) {
            let mut reached = m.run_to(pause.page, pause.at, LIMIT);
            while reached == Reached::Vector38 {
                interrupts += 1;
                reached = m.run_to(pause.page, pause.at, LIMIT);
            }
            assert_eq!(
                reached,
                Reached::Target,
                "the call to {what} reached {:04X}h",
                pause.at
            );
            let mut regs = m.regs();
            (pause.with)(&mut regs);
            m.set_regs(&regs);
        }
        let mut reached = m.run_to(page, stop, LIMIT);
        while reached == Reached::Vector38 {
            interrupts += 1;
            assert!(
                m.clock().wrapping_sub(start) < LIMIT,
                "the call to {what} ran past {LIMIT} T-states over {interrupts} interrupts"
            );
            reached = m.run_to(page, stop, LIMIT);
        }
        assert_eq!(reached, Reached::Target, "the call to {what}");
        let tstates = m.clock().wrapping_sub(start);
        let writes = if watch {
            m.unwatch_writes();
            m.take_writes()
        } else {
            Vec::new()
        };
        let regs = m.regs();
        let ports = (m.in_port(5), m.in_port(6), m.in_port(7));
        m.out_port(0x06, BASE);
        Back {
            regs,
            tstates,
            ports,
            writes,
            interrupts,
        }
    }
}

impl Caller {
    /// The far calls from the Try page to the engine's page a watched call made: the writes to far_a by the first
    /// instruction of far_page3 on the Try page, where every stub of the engine's calls jumps.
    pub fn engine_calls(&self, back: &Back) -> u32 {
        let (at, far_a) = (self.app.label("far_page3"), self.app.label("far_a"));
        let page = TRY_PAGE;
        let taken = back
            .writes
            .iter()
            .filter(|w| w.addr == far_a && w.pc == at && (w.pc_physical >> 14) as u8 == page)
            .count();
        taken as u32
    }

    /// The stack the OS's interrupt handler uses: a driver that enables interrupts and halts WAITS times runs until
    /// each is taken and handled; the most the handler wrote below the stack's top, the return address of the
    /// interrupted halt counted, and the interrupts taken.
    pub fn interrupt_frame(&mut self) -> (u16, u32) {
        let [slo, shi] = STOP.to_le_bytes();
        let (driver, sp) = (self.app.driver, self.app.stack);
        let m = &mut self.app.m;
        m.load_ram(
            driver,
            &[0x06, WAITS, 0xFB, 0x76, 0x10, 0xFC, 0xC3, slo, shi],
        );
        m.out_port(0x06, BASE);
        m.set_regs(&Regs {
            af: 0xFF,
            bc: 0x1234,
            de: 0x5678,
            hl: 0x9ABC,
            ix: 0x1234,
            iy: FLAGS,
            sp,
            pc: driver,
            af2: 0x2222,
            bc2: 0x3333,
            de2: 0x4444,
            hl2: 0x5555,
            i: 0xFF,
            iff1: 1,
            iff2: 1,
            im: 1,
        });
        m.watch_writes(0x8000, 0x8000);
        let start = m.clock();
        let mut interrupts = 0;
        let mut reached = m.run_to(BASE, STOP, LIMIT);
        while reached == Reached::Vector38 {
            interrupts += 1;
            assert!(
                m.clock().wrapping_sub(start) < LIMIT,
                "the wait for an interrupt ran past {LIMIT} T-states over {interrupts} interrupts"
            );
            reached = m.run_to(BASE, STOP, LIMIT);
        }
        assert_eq!(reached, Reached::Target, "the wait for an interrupt");
        m.unwatch_writes();
        let lowest = m
            .take_writes()
            .iter()
            .map(|w| w.addr)
            .filter(|a| (sp - STACK_ROOM..sp).contains(a))
            .min()
            .expect("the handler used the stack");
        (sp - lowest, interrupts)
    }
}

/// The engine's entries take the workspace in IX and are called on the kernel page, which the
/// screen reaches through the wrappers of eg_wrappers.inc.
pub struct Eg {
    pub caller: Caller,
    pub base: u16,
}

impl Eg {
    /// The app booted around a library, the workspace filled with a marker.
    pub fn new(built: &'static Built, base: u16) -> Eg {
        let mut caller = Caller::boot(built);
        caller.m().load_ram(base, &vec![0x5A; k("EG_SIZE")]);
        Eg { caller, base }
    }

    pub fn call(&mut self, entry: &str, a: u8, hl: u16, ei: bool, watch: bool) -> Back {
        // The flags and the other registers come in non-zero so that a bare ret fails.
        let input = In {
            a,
            hl,
            f: 0xFF,
            bc: 0x1234,
            de: 0,
        };
        self.caller
            .call(KERNEL_PAGE, entry, input, self.base, ei, watch)
    }

    pub fn workspace(&mut self) -> Vec<u8> {
        let base = self.base;
        self.caller.m().read_ram(base, k("EG_SIZE"))
    }
}
