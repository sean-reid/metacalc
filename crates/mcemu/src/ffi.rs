//! The only module with unsafe code: a safe handle over the C harness.

use std::ptr::NonNull;

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}

#[repr(C)]
struct RawSnap {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn mcemu_new(rom: *const u8, len: usize) -> *mut Raw;
    fn mcemu_fill_hooks(
        calc: *mut Raw,
        opened: u16,
        closed: u16,
        heap_end: u16,
        start: u16,
        len: u16,
        value: u8,
    );
    fn mcemu_new_os(rom: *const u8, len: usize) -> *mut Raw;
    fn mcemu_run_time(calc: *mut Raw, microseconds: i32) -> u32;
    fn mcemu_free(calc: *mut Raw);
    fn mcemu_mem(calc: *mut Raw) -> *mut u8;
    fn mcemu_rom_size(calc: *const Raw) -> usize;
    fn mcemu_ram_size(calc: *const Raw) -> usize;
    fn mcemu_ltop(calc: *mut Raw, addr: u32) -> u32;
    fn mcemu_out(calc: *mut Raw, port: u8, value: u8);
    fn mcemu_in(calc: *mut Raw, port: u8) -> u8;
    fn mcemu_banks(calc: *mut Raw, out: *mut [[u8; 32]; 3]);
    fn mcemu_stick_lcd_busy(calc: *mut Raw, on: i32);
    fn mcemu_khz(calc: *const Raw) -> i32;
    fn mcemu_clock(calc: *const Raw) -> u32;
    fn mcemu_run_to(calc: *mut Raw, physical: u32, limit: i32) -> i32;
    fn mcemu_run_to_either(calc: *mut Raw, first: u32, second: u32, limit: i32) -> i32;
    fn mcemu_out_unlocked(calc: *mut Raw, port: u8, value: u8);
    fn mcemu_get_regs(calc: *const Raw, out: *mut Regs);
    fn mcemu_set_regs(calc: *mut Raw, regs: *const Regs);
    fn mcemu_resume(calc: *mut Raw, limit: i32, elapsed: *mut u32) -> u32;
    fn mcemu_key(calc: *mut Raw, scancode: i32, down: i32);
    fn mcemu_run(calc: *mut Raw, pc: u16, limit: i32, elapsed: *mut u32) -> u32;
    fn mcemu_pc(calc: *const Raw) -> u16;
    fn mcemu_watch(calc: *mut Raw, start: u16, len: u32);
    fn mcemu_unwatch(calc: *mut Raw);
    fn mcemu_watch_suspend(calc: *mut Raw) -> i32;
    fn mcemu_watch_resume(calc: *mut Raw);
    fn mcemu_watch_len(calc: *mut Raw) -> usize;
    fn mcemu_watch_take(calc: *mut Raw, out: *mut Write, cap: usize, lost: *mut usize) -> usize;
    fn mcemu_port_len(calc: *mut Raw) -> usize;
    fn mcemu_port_cap() -> usize;
    fn mcemu_port_take(calc: *mut Raw, out: *mut PortWrite, cap: usize) -> usize;
    fn mcemu_set_lcd_busy_window(calc: *mut Raw, clocks: u32);
    fn mcemu_lcd_trace(calc: *mut Raw, on: i32);
    fn mcemu_lcd_trace_len(calc: *mut Raw) -> usize;
    fn mcemu_lcd_trace_cap() -> usize;
    fn mcemu_lcd_trace_take(calc: *mut Raw, out: *mut LcdAccess, cap: usize) -> usize;
    fn mcemu_lcd(calc: *mut Raw, out: *mut u8, width: i32, height: i32) -> i32;
    fn mcemu_lcd_ram(calc: *mut Raw, out: *mut u8, width: i32, height: i32) -> i32;
    fn mcemu_snapshot(calc: *mut Raw) -> *mut RawSnap;
    fn mcemu_restore(calc: *mut Raw, snap: *const RawSnap);
    fn mcemu_snapshot_free(snap: *mut RawSnap);
}

/// The Z80 registers the tests set and read.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Regs {
    pub af: u16,
    pub bc: u16,
    pub de: u16,
    pub hl: u16,
    pub ix: u16,
    pub iy: u16,
    pub sp: u16,
    pub pc: u16,
    pub af2: u16,
    pub bc2: u16,
    pub de2: u16,
    pub hl2: u16,
    pub i: u8,
    pub iff1: u8,
    pub iff2: u8,
    pub im: u8,
}

/// One write the CPU made into a watched range.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Write {
    /// The CPU clock in T-states when the write ran, before the writing instruction's own cost
    /// is added.
    pub clock: u32,
    /// The flat memory offset of `pc` under the bank mapping at the time of the write, flash
    /// first and then RAM.
    pub pc_physical: u32,
    /// The flat offset of `addr` under the same mapping: with the flash first, the RAM page and
    /// the offset in it tell which page a write to bank C reached.
    pub addr_physical: u32,
    pub addr: u16,
    /// The logical address of the writing instruction's first byte; an interrupt's pushes carry
    /// the instruction that completed before it.
    pub pc: u16,
    /// The byte read back at `addr` after the write, so a write to flash or ROM records the byte
    /// that stays.
    pub value: u8,
}

/// A write to port 1, 3 or 4 and the CPU clock in T-states when it ran.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortWrite {
    pub clock: u32,
    pub port: u8,
    pub value: u8,
}

/// One access to the LCD ports, 10h to 13h, or a write to the speed port, 20h, and the CPU clock in
/// T-states when it ran. `value` is what was written, or what the read returned.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LcdAccess {
    pub clock: u32,
    pub port: u8,
    pub value: u8,
    write: u8,
    pad: u8,
}

impl LcdAccess {
    pub fn is_write(&self) -> bool {
        self.write != 0
    }
}

/// A copy of a machine, taken by `Calc::snapshot`.
pub struct Snapshot(NonNull<RawSnap>);

impl Drop for Snapshot {
    fn drop(&mut self) {
        // SAFETY: the handle is live and not used again.
        unsafe { mcemu_snapshot_free(self.0.as_ptr()) }
    }
}

pub struct Calc(NonNull<Raw>);

impl Calc {
    pub fn snapshot(&mut self) -> Snapshot {
        // SAFETY: the handle is live; the C side copies what it needs and keeps nothing of the machine's.
        Snapshot(NonNull::new(unsafe { mcemu_snapshot(self.0.as_ptr()) }).expect("a snapshot"))
    }

    pub fn restore(&mut self, snapshot: &Snapshot) {
        // SAFETY: both handles are live and the snapshot is of this machine.
        unsafe { mcemu_restore(self.0.as_ptr(), snapshot.0.as_ptr()) }
    }

    pub fn new(rom: &[u8]) -> Option<Calc> {
        // SAFETY: the pointer and length describe `rom`, which the C side copies and does not keep.
        NonNull::new(unsafe { mcemu_new(rom.as_ptr(), rom.len()) }).map(Calc)
    }

    /// Has the stub's gap routines fill the bytes they open and free, from the host, so it costs
    /// no emulated time. `opened` and `closed` are the addresses of the last instruction of each
    /// routine, `cells` the stub's heap end, gap start and gap length words.
    pub fn fill_hooks(&mut self, opened: u16, closed: u16, cells: [u16; 3], value: u8) {
        let [heap_end, start, len] = cells;
        // SAFETY: the handle is live; the C side keeps the numbers, not the pointer.
        unsafe { mcemu_fill_hooks(self.0.as_ptr(), opened, closed, heap_end, start, len, value) }
    }

    /// Resets a real OS image without running it.
    pub fn new_os(rom: &[u8]) -> Option<Calc> {
        // SAFETY: the pointer and length describe `rom`, which the C side copies and does not keep.
        NonNull::new(unsafe { mcemu_new_os(rom.as_ptr(), rom.len()) }).map(Calc)
    }

    pub fn run_time(&mut self, microseconds: i32) -> u32 {
        // SAFETY: the handle is live.
        unsafe { mcemu_run_time(self.0.as_ptr(), microseconds) }
    }

    /// Flash followed by RAM, as the core lays them out.
    pub fn mem_mut(&mut self) -> &mut [u8] {
        // SAFETY: the core allocates rom_size + ram_size bytes at `mem` and owns them until free.
        unsafe {
            let len = mcemu_rom_size(self.0.as_ptr()) + mcemu_ram_size(self.0.as_ptr());
            std::slice::from_raw_parts_mut(mcemu_mem(self.0.as_ptr()), len)
        }
    }

    pub fn rom_size(&self) -> usize {
        // SAFETY: the handle is live.
        unsafe { mcemu_rom_size(self.0.as_ptr()) }
    }

    pub fn logical_to_physical(&mut self, addr: u16) -> usize {
        // SAFETY: the handle is live; the core maps any 16-bit address.
        unsafe { mcemu_ltop(self.0.as_ptr(), addr.into()) as usize }
    }

    pub fn out_port(&mut self, port: u8, value: u8) {
        // SAFETY: the handle is live.
        unsafe { mcemu_out(self.0.as_ptr(), port, value) }
    }

    /// Reads a port that has no side effects, such as 5 and 7.
    pub fn in_port(&mut self, port: u8) -> u8 {
        // SAFETY: the handle is live.
        unsafe { mcemu_in(self.0.as_ptr(), port) }
    }

    /// Ports 5, 6 and 7 with the values written to them since the last run began.
    pub fn banks_written(&mut self) -> Vec<(u8, u8)> {
        let mut sets = [[0u8; 32]; 3];
        // SAFETY: the C side writes exactly the 96 bytes of `sets`.
        unsafe { mcemu_banks(self.0.as_ptr(), &mut sets) };
        let mut found = Vec::new();
        for (port, set) in (5u8..).zip(sets) {
            for value in 0..=255u8 {
                if set[usize::from(value >> 3)] >> (value & 7) & 1 == 1 {
                    found.push((port, value));
                }
            }
        }
        found
    }

    pub fn stick_lcd_busy(&mut self, on: bool) {
        // SAFETY: the handle is live.
        unsafe { mcemu_stick_lcd_busy(self.0.as_ptr(), on.into()) }
    }

    pub fn set_lcd_busy_window(&mut self, clocks: u32) {
        // SAFETY: the handle is live.
        unsafe { mcemu_set_lcd_busy_window(self.0.as_ptr(), clocks) }
    }

    pub fn trace_lcd(&mut self, on: bool) {
        // SAFETY: the handle is live.
        unsafe { mcemu_lcd_trace(self.0.as_ptr(), on.into()) }
    }

    /// The LCD port accesses and speed writes since the last call, and whether the record filled up.
    pub fn take_lcd_trace(&mut self) -> (Vec<LcdAccess>, bool) {
        // SAFETY: the handle is live.
        let len = unsafe { mcemu_lcd_trace_len(self.0.as_ptr()) };
        let mut out = vec![LcdAccess::default(); len];
        // SAFETY: `out` has room for `len` records, which is all the C side copies.
        let n = unsafe { mcemu_lcd_trace_take(self.0.as_ptr(), out.as_mut_ptr(), len) };
        out.truncate(n);
        // SAFETY: no arguments.
        (out, n == unsafe { mcemu_lcd_trace_cap() })
    }

    pub fn khz(&self) -> i32 {
        // SAFETY: the handle is live.
        unsafe { mcemu_khz(self.0.as_ptr()) }
    }

    /// 1 when the run reached the address, 2 when it reached 0038h first, 0 at the limit.
    pub fn run_to(&mut self, physical: u32, limit: i32) -> i32 {
        // SAFETY: the handle is live.
        unsafe { mcemu_run_to(self.0.as_ptr(), physical, limit) }
    }

    /// 1 or 3 when the run reached the first or the second address, 2 when it reached 0038h first,
    /// 0 at the limit.
    pub fn run_to_either(&mut self, first: u32, second: u32, limit: i32) -> i32 {
        // SAFETY: the handle is live.
        unsafe { mcemu_run_to_either(self.0.as_ptr(), first, second, limit) }
    }

    pub fn clock(&self) -> u32 {
        // SAFETY: the handle is live.
        unsafe { mcemu_clock(self.0.as_ptr()) }
    }

    pub fn out_port_unlocked(&mut self, port: u8, value: u8) {
        // SAFETY: the handle is live.
        unsafe { mcemu_out_unlocked(self.0.as_ptr(), port, value) }
    }

    pub fn regs(&self) -> Regs {
        let mut regs = Regs::default();
        // SAFETY: the handle is live and `regs` has the layout the C side writes.
        unsafe { mcemu_get_regs(self.0.as_ptr(), &mut regs) };
        regs
    }

    pub fn set_regs(&mut self, regs: &Regs) {
        // SAFETY: the handle is live and `regs` has the layout the C side reads.
        unsafe { mcemu_set_regs(self.0.as_ptr(), regs) }
    }

    /// Runs on from the current state; returns the core's stop reason and the T-states elapsed.
    pub fn resume(&mut self, limit: i32) -> (u32, u32) {
        let mut elapsed = 0;
        // SAFETY: the handle is live and `elapsed` outlives the call.
        let reason = unsafe { mcemu_resume(self.0.as_ptr(), limit, &mut elapsed) };
        (reason, elapsed)
    }

    pub fn key(&mut self, scancode: u8, down: bool) {
        // SAFETY: the handle is live.
        unsafe { mcemu_key(self.0.as_ptr(), scancode.into(), down.into()) }
    }

    /// Returns the core's stop reason and the T-states elapsed.
    pub fn run(&mut self, pc: u16, limit: i32) -> (u32, u32) {
        let mut elapsed = 0;
        // SAFETY: the handle is live and `elapsed` outlives the call.
        let reason = unsafe { mcemu_run(self.0.as_ptr(), pc, limit, &mut elapsed) };
        (reason, elapsed)
    }

    pub fn pc(&self) -> u16 {
        // SAFETY: the handle is live.
        unsafe { mcemu_pc(self.0.as_ptr()) }
    }

    pub fn watch(&mut self, start: u16, len: u32) {
        // SAFETY: the handle is live.
        unsafe { mcemu_watch(self.0.as_ptr(), start, len) }
    }

    pub fn unwatch(&mut self) {
        // SAFETY: the handle is live.
        unsafe { mcemu_unwatch(self.0.as_ptr()) }
    }

    /// Stops recording without clearing the record; returns whether a watch was armed.
    pub fn suspend_watch(&mut self) -> bool {
        // SAFETY: the handle is live.
        unsafe { mcemu_watch_suspend(self.0.as_ptr()) != 0 }
    }

    pub fn resume_watch(&mut self) {
        // SAFETY: the handle is live.
        unsafe { mcemu_watch_resume(self.0.as_ptr()) }
    }

    /// Returns the writes recorded since the last call and the count the record had no room for.
    pub fn take_writes(&mut self) -> (Vec<Write>, usize) {
        // SAFETY: the handle is live.
        let len = unsafe { mcemu_watch_len(self.0.as_ptr()) };
        let mut out = vec![Write::default(); len];
        let mut lost = 0;
        // SAFETY: `out` has room for `len` records and `lost` outlives the call.
        let n = unsafe { mcemu_watch_take(self.0.as_ptr(), out.as_mut_ptr(), len, &mut lost) };
        out.truncate(n);
        (out, lost)
    }

    /// How many port writes the record holds.
    pub fn port_log_cap() -> usize {
        // SAFETY: no arguments.
        unsafe { mcemu_port_cap() }
    }

    /// How many LCD accesses the trace holds.
    pub fn lcd_trace_cap() -> usize {
        // SAFETY: no arguments.
        unsafe { mcemu_lcd_trace_cap() }
    }

    /// The writes to ports 1, 3 and 4 since the last call, and whether the record filled up.
    pub fn take_port_writes(&mut self) -> (Vec<PortWrite>, bool) {
        // SAFETY: the handle is live.
        let len = unsafe { mcemu_port_len(self.0.as_ptr()) };
        let mut out = vec![PortWrite::default(); len];
        // SAFETY: `out` has room for `len` records, which is all the C side copies.
        let n = unsafe { mcemu_port_take(self.0.as_ptr(), out.as_mut_ptr(), len) };
        out.truncate(n);
        // SAFETY: no arguments.
        (out, n == unsafe { mcemu_port_cap() })
    }

    pub fn lcd(&mut self, out: &mut [u8], width: usize, height: usize) -> bool {
        assert_eq!(out.len(), width * height);
        // SAFETY: `out` holds width * height bytes, which is all the C side writes.
        unsafe {
            mcemu_lcd(
                self.0.as_ptr(),
                out.as_mut_ptr(),
                width as i32,
                height as i32,
            ) == 0
        }
    }

    pub fn lcd_ram(&mut self, out: &mut [u8], width: usize, height: usize) {
        assert_eq!(out.len(), width * height);
        // SAFETY: `out` holds width * height bytes, which is all the C side writes.
        let status = unsafe {
            mcemu_lcd_ram(
                self.0.as_ptr(),
                out.as_mut_ptr(),
                width as i32,
                height as i32,
            )
        };
        assert_eq!(
            status, 0,
            "the core's LCD size or read length is not what the harness assumes"
        );
    }
}

impl Drop for Calc {
    fn drop(&mut self) {
        // SAFETY: the handle is live and never used again.
        unsafe { mcemu_free(self.0.as_ptr()) }
    }
}
