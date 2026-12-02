//! The app on the stub OS with counters in RAM: how many frames it blitted and how many times each
//! kind's enter ran, and the keys the shell takes.

use crate::app::*;
pub use crate::frame_counts::{assert_lcd_checks, count_lcd_check, reset_lcd_checks};
use crate::list_rig::LIMIT;
use crate::realos::BASE;
use mcemu::{Machine, Stop};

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

pub const KIND_LIBRARIES: u8 = 1;
pub const KIND_NOTICE: u8 = 2;
pub const KIND_ABOUT: u8 = 3;
pub const KIND_STAGE: u8 = 4;
pub const KIND_CHECKING: u8 = 5;
pub const KIND_LIST: u8 = 6;
pub const NOTICE_LIST: u8 = 0;
pub const NOTICE_DAMAGED: u8 = 1;
pub const NOTICE_ERROR: u8 = 2;
pub const NOTICE_PROOFS: u8 = 3;
pub const NOTICE_PICK: u8 = 4;

const TAP: u32 = 120_000;
/// The rig's counters: bytes 8F00h to 8F18h of bank B, in the stretch of the OS's system RAM between 8E2Bh
/// and 90D3h that neither OS writes across a launch, keys, an auto power down, a Try session and the
/// putaway (the write watch in try_screen.rs), below the heap, which starts at 9D95h, and outside every
/// region of the app's RAM map. GUARD bytes on each side hold a value no run of the OS's or the app's
/// writes leaves in place, and every stop asserts them.
pub const COUNTER_BLOCK: (u16, u16) = (0x8EF8, 0x28);
pub const COUNTERS: (u16, u16) = (0x8F00, 0x8F18);
const GUARD: usize = 8;
const GUARD_BYTE: u8 = 0xA6;
pub const BLITS: u16 = 0x8F00;
const ENTERS: u16 = 0x8F02;
pub const FLAG: u16 = 0x8F0E;
pub const SCR_KEYS: u16 = 0x8F10;
const WAITING: u16 = 0x8F12;
pub const IDLES: u16 = 0x8F14;
const ARMS: u16 = 0x8F16;
/// The hooks are code in the erased tail of flash page 0, which both OSes keep mapped at 0000h to 3FFFh
/// and nothing writes: the stub's page ends erased from 096Dh and the reference OS's from 3E3Eh. Each
/// instruction fetched from flash costs one T-state more than from RAM.
pub const HOOKS: (u16, u16) = (0x3F00, 0x4000);
const BLIT_HOOK: u16 = 0x3F00;
pub const ARM_HOOK: u16 = 0x3F10;
/// The bytes of the hook on app_arm: the counter's five instructions, `ld a,(APP_SENTINEL_FRAME)` and `jp`.
pub const ARM_HOOK_LEN: u16 = 15;
const KEY_HOOK: u16 = 0x3F20;
const WAITING_HOOK: u16 = 0x3F38;
const IDLE_HOOK: u16 = 0x3F48;
pub const ENTER_HOOK: u16 = 0x3F60;
pub const SAVE_SCREEN: u16 = 0x86EC;

/// Loads a hook into flash page 0 at `at`, which must end by `limit`, where the next hook or the end of
/// the page begins, over bytes the OS left erased.
fn put(m: &mut Machine, at: u16, limit: u16, code: &[u8]) {
    assert!(
        usize::from(at) + code.len() <= usize::from(limit),
        "the {} byte hook at {at:04X} runs past {limit:04X}",
        code.len()
    );
    let old = m.read_flash(0, usize::from(at), code.len());
    assert!(
        old.iter().all(|&b| b == 0xFF),
        "flash page 0 is not erased at {at:04X}: {old:02X?}"
    );
    m.load_flash(0, usize::from(at), code);
}

/// The bytes of the rig's hooks as flash page 0 holds them.
pub fn hook_image(m: &mut Machine) -> Vec<u8> {
    m.read_flash(0, usize::from(HOOKS.0), usize::from(HOOKS.1 - HOOKS.0))
}

/// The bytes scr_key and scr_idle start with: `ld c,id`, `ld hl,scr_patch`, `ld (hl),0`, `call scr_on_top`.
pub const ENTRY_LEN: u16 = 10;

/// What a framework without scr_patch starts those routines with: `ld c,id`, `call scr_on_top`.
const BARE_ENTRY_LEN: u16 = 5;

/// How many bytes `built`'s scr_key and scr_idle start with before the call to scr_on_top.
pub fn entry_len(built: &Built) -> u16 {
    if built.try_label("scr_patch").is_some() {
        ENTRY_LEN
    } else {
        BARE_ENTRY_LEN
    }
}

/// The first `entry_len` bytes of the routine at `at`, which must be what the framework's source
/// starts with: a hook that runs them again would otherwise go on running a routine that changed.
fn entry_of(m: &mut Machine, built: &Built, at: u16, id: u8) -> Vec<u8> {
    let [o0, o1] = built.label("scr_on_top").to_le_bytes();
    let want = match built.try_label("scr_patch") {
        Some(patch) => {
            let [p0, p1] = patch.to_le_bytes();
            vec![0x0E, id, 0x21, p0, p1, 0x36, 0x00, 0xCD, o0, o1]
        }
        None => vec![0x0E, id, 0xCD, o0, o1],
    };
    let got = m.read_flash(BASE, usize::from(at - 0x4000), want.len());
    assert_eq!(
        got, want,
        "the routine at {at:04X} no longer starts as its rig hook assumes"
    );
    got
}

/// `push hl`, `ld hl,(counter)`, `inc hl`, `ld (counter),hl`, `pop hl`, `jp then`.
fn counting_hook(counter: u16, then: u16) -> Vec<u8> {
    let [c0, c1] = counter.to_le_bytes();
    let [t0, t1] = then.to_le_bytes();
    vec![0xE5, 0x2A, c0, c1, 0x23, 0x22, c0, c1, 0xE1, 0xC3, t0, t1]
}

/// An enter that fails with `status` for every notice but the error notice, whose own enter
/// builds its line: `inc hl`, `ld a,(hl)`, `dec hl`, `cp 2`, `jp z,real`, `ld a,status`, `ret`.
fn failing_notices(status: u8, real: u16) -> Vec<u8> {
    let [r0, r1] = real.to_le_bytes();
    vec![
        0x23,
        0x7E,
        0x2B,
        0xFE,
        NOTICE_ERROR,
        0xCA,
        r0,
        r1,
        0x3E,
        status,
        0xC9,
    ]
}

/// An enter that fails with `status` while the byte at `FLAG` is not 0, and is `real` otherwise:
/// `ld a,(FLAG)`, `or a`, `jp z,real`, `ld a,status`, `ret`.
fn failing_while_flagged(status: u8, real: u16) -> Vec<u8> {
    let [f0, f1] = FLAG.to_le_bytes();
    let [r0, r1] = real.to_le_bytes();
    vec![0x3A, f0, f1, 0xB7, 0xCA, r0, r1, 0x3E, status, 0xC9]
}

/// An enter that fails once with `status` when the byte at `FLAG` is not 0 and clears it, and is
/// `real` otherwise: `ld a,(FLAG)`, `or a`, `jp z,real`, `xor a`, `ld (FLAG),a`, `ld a,status`, `ret`.
fn failing_once(status: u8, real: u16) -> Vec<u8> {
    let [f0, f1] = FLAG.to_le_bytes();
    let [r0, r1] = real.to_le_bytes();
    vec![
        0x3A, f0, f1, 0xB7, 0xCA, r0, r1, 0xAF, 0x32, f0, f1, 0x3E, status, 0xC9,
    ]
}

/// An enter that fails with `status`: `ld a,status`, `ret`.
fn failing_all(status: u8) -> Vec<u8> {
    vec![0x3E, status, 0xC9]
}

#[derive(Clone, Copy)]
pub enum Enter {
    Real,
    /// Every notice, the error notice included, fails with this status.
    FailAll(u8),
    /// The next notice enter after `Shell::flag` is set fails with this status, once.
    FailNoticeOnce(u8),
    /// Every notice but the error notice fails with this status.
    FailNotices(u8),
    /// The About screen's enter fails with this status while `Shell::flag` is set.
    FailAboutWhenFlagged(u8),
    /// The enter of this kind fails with this status while `Shell::flag` is set.
    FailWhenFlagged(u8, u8),
}

/// Puts the rig's counters and hooks into a machine the app is installed on, stub or reference OS:
/// the counters of blits, of scr_key calls, of each kind's enter, of app_key_waiting and of
/// scr_idle, and the failing enters `enter` asks for.
pub fn install_hooks(m: &mut Machine, built: &Built, enter: Enter) {
    let mut block = vec![GUARD_BYTE; usize::from(COUNTER_BLOCK.1)];
    block[GUARD..usize::from(COUNTER_BLOCK.1) - GUARD].fill(0);
    m.load_ram(COUNTER_BLOCK.0, &block);
    // scr_key starts `ld c,SCR_AT_KEY`, `ld hl,scr_patch`, `ld (hl),0`, `call scr_on_top`: ten bytes the
    // hook runs itself, after it has checked that the routine starts that way.
    let key = built.label("scr_key");
    let [c0, c1] = SCR_KEYS.to_le_bytes();
    let [r0, r1] = (key + entry_len(built)).to_le_bytes();
    let mut hook = vec![0xE5, 0x2A, c0, c1, 0x23, 0x22, c0, c1, 0xE1];
    hook.extend(entry_of(m, built, key, 0x04));
    hook.extend([0xC3, r0, r1]);
    put(m, KEY_HOOK, ENTER_HOOK, &hook);
    let [h0, h1] = KEY_HOOK.to_le_bytes();
    m.load_flash(BASE, usize::from(key - 0x4000), &[0xC3, h0, h1]);
    count_idle_point(m, built);
    count_arms(m, built);
    let far = built.label("far_page1");
    put(m, BLIT_HOOK, KEY_HOOK, &counting_hook(BLITS, far));
    hook_stub(m, built, "far_ui_blit", BLIT_HOOK);
    let reals =
        ["libs_enter", "notice_enter", "about_enter", "stage_enter"].map(|n| built.label(n));
    for (i, real) in reals.into_iter().enumerate() {
        let at = ENTER_HOOK + 0x20 * i as u16;
        let kind = i as u8 + 1;
        let counter = ENTERS + 2 * i as u16;
        let failing = |tail: Vec<u8>| {
            let mut code = counting_hook(counter, 0);
            code.truncate(9);
            code.extend(tail);
            code
        };
        let hook = match (enter, kind) {
            (Enter::FailNotices(status), KIND_NOTICE) => failing(failing_notices(status, real)),
            (Enter::FailNoticeOnce(status), KIND_NOTICE) => failing(failing_once(status, real)),
            (Enter::FailAll(status), KIND_NOTICE) => failing(failing_all(status)),
            (Enter::FailAboutWhenFlagged(status), KIND_ABOUT) => {
                failing(failing_while_flagged(status, real))
            }
            (Enter::FailWhenFlagged(k, status), _) if k == kind => {
                failing(failing_while_flagged(status, real))
            }
            _ => counting_hook(counter, real),
        };
        put(m, at, at + 0x20, &hook);
        patch_enter(m, built, kind, at);
    }
}

/// What `Shell::at_rest` ran through: the instructions and the T-states.
#[derive(Debug, Default, Clone, Copy)]
pub struct Rest {
    pub steps: u32,
    pub tstates: u32,
}

pub struct Shell {
    pub app: App,
    /// How many times the usual time a key gets to finish: a library of 10,000 assertions makes
    /// each enter take longer than the allowance of the others.
    pub patience: u32,
    /// The count of blits when the LCD was last checked against the frame.
    pub checked: Option<u16>,
    /// What the frame checks remember between frames.
    pub notes: crate::frame_rig::Notes,
    /// The hooks' bytes as the rig wrote them and the counter block as it stood when the shell was made;
    /// every stop checks flash page 0 still holds the hooks and the counter block's guards are as they were.
    hooks: Vec<u8>,
    block: Vec<u8>,
}

pub fn patch_slot(m: &mut Machine, built: &Built, kind: u8, slot: usize, to: u16) {
    let at = usize::from(built.label("screen_kinds") - 0x4000) + usize::from(kind - 1) * 10 + slot;
    m.load_flash(BASE, at, &to.to_le_bytes());
}

fn patch_enter(m: &mut Machine, built: &Built, kind: u8, to: u16) {
    patch_slot(m, built, kind, 0, to);
}

/// Points the idle slot of `kind`'s row in the kind table at `to`.
pub fn patch_idle(m: &mut Machine, built: &Built, kind: u8, to: u16) {
    patch_slot(m, built, kind, 8, to);
}

/// Counts every call of app_arm, which the shell makes once after each blit returns: `jp` to a hook
/// that counts and runs app_arm's first instruction, `ld a,(APP_SENTINEL_FRAME)`.
fn count_arms(m: &mut Machine, built: &Built) {
    let arm = built.label("app_arm");
    let [f0, f1] = built.label("APP_SENTINEL_FRAME").to_le_bytes();
    let first = m.read_flash(BASE, usize::from(arm - 0x4000), 3);
    assert_eq!(
        first,
        [0x3A, f0, f1],
        "app_arm no longer starts as its rig hook assumes"
    );
    let [r0, r1] = (arm + 3).to_le_bytes();
    let mut hook = counting_hook(ARMS, 0);
    hook.truncate(9);
    hook.extend([0x3A, f0, f1, 0xC3, r0, r1]);
    assert_eq!(hook.len(), usize::from(ARM_HOOK_LEN));
    put(m, ARM_HOOK, KEY_HOOK, &hook);
    let [h0, h1] = ARM_HOOK.to_le_bytes();
    m.load_flash(BASE, usize::from(arm - 0x4000), &[0xC3, h0, h1]);
}

/// Counts every call of app_key_waiting and of scr_idle, as the hook on scr_key counts scr_key:
/// each hook runs the instructions it replaced and jumps on.
fn count_idle_point(m: &mut Machine, built: &Built) {
    fn jump(m: &mut Machine, at: u16, to: u16) {
        let [h0, h1] = at.to_le_bytes();
        m.load_flash(BASE, usize::from(to - 0x4000), &[0xC3, h0, h1]);
    }
    let waiting = built.label("app_key_waiting");
    let [w0, w1] = (waiting + 3).to_le_bytes();
    let mut hook = counting_hook(WAITING, 0);
    hook.truncate(9);
    hook.extend([0x3A, 0x3F, 0x84, 0xC3, w0, w1]);
    put(m, WAITING_HOOK, IDLE_HOOK, &hook);
    jump(m, WAITING_HOOK, waiting);
    let idle = built.label("scr_idle");
    let [r0, r1] = (idle + entry_len(built)).to_le_bytes();
    let mut hook = counting_hook(IDLES, 0);
    hook.truncate(9);
    hook.extend(entry_of(m, built, idle, 0x08));
    hook.extend([0xC3, r0, r1]);
    put(m, IDLE_HOOK, HOOKS.1, &hook);
    jump(m, IDLE_HOOK, idle);
}

impl Shell {
    /// The app booted to its first key wait with a counter on the blit and on every kind's enter.
    pub fn boot(built: &'static Built, enter: Enter) -> Shell {
        Shell::boot_with(built, enter, |_| {})
    }

    /// `boot` with `setup` run on the launched machine first, to put a status table in RAM.
    pub fn boot_with(
        built: &'static Built,
        enter: Enter,
        setup: impl FnOnce(&mut Machine),
    ) -> Shell {
        let app = App::boot_with(built, |m| {
            setup(m);
            install_hooks(m, built, enter);
        });
        Shell::over(app)
    }

    /// A shell on an app whose machine `install_hooks` has been run on.
    pub fn over(mut app: App) -> Shell {
        let hooks = hook_image(&mut app.m);
        let block = app
            .m
            .read_ram(COUNTER_BLOCK.0, usize::from(COUNTER_BLOCK.1));
        Shell {
            app,
            patience: 1,
            checked: None,
            notes: Default::default(),
            hooks,
            block,
        }
    }

    /// Whether the CPU is inside a reader, fm or kernel call, where bank B can show the library's flash
    /// page and bank C the spare RAM page.
    pub fn in_call(&mut self) -> bool {
        self.app.in_call()
    }

    /// Runs on, an instruction at a time, until the CPU is outside a reader, fm or kernel call, and
    /// returns with the RAM the app keeps its variables, stack and the rig's counters in mapped as the
    /// app sees it. Gives up after `LIMIT` T-states, as the list rig does for a settle.
    pub fn at_rest(&mut self) -> Rest {
        let mut rest = Rest::default();
        while self.in_call() {
            let run = self.app.m.run_app(1);
            assert_eq!(run.stop, Stop::Limit);
            rest.steps += 1;
            rest.tstates += run.tstates;
            assert!(
                rest.tstates < LIMIT,
                "still inside a reader, fm or kernel call after {} T-states, {} instructions: the rig \
                 waits for the CPU to leave it before it reads RAM",
                rest.tstates,
                rest.steps
            );
        }
        assert!(
            hook_image(&mut self.app.m) == self.hooks,
            "flash page 0 no longer holds the bytes of the rig's hooks"
        );
        self.assert_counters_hold();
        rest
    }

    /// The counter block's guards are as they were: a fill or a copy over the block from anything else
    /// would break them. The counters themselves can go back, as a restored snapshot does.
    fn assert_counters_hold(&mut self) {
        let now = self
            .app
            .m
            .read_ram(COUNTER_BLOCK.0, usize::from(COUNTER_BLOCK.1));
        let end = now.len() - GUARD;
        assert_eq!(
            now[..GUARD],
            self.block[..GUARD],
            "the block's low guard was written"
        );
        assert_eq!(
            now[end..],
            self.block[end..],
            "the block's high guard was written"
        );
    }

    /// `len` bytes of RAM at `at`, read once the CPU is outside any reader, fm or kernel call that maps
    /// another bank (`at_rest`).
    pub fn peek(&mut self, at: u16, len: usize) -> Vec<u8> {
        self.at_rest();
        self.app.peek(at, len)
    }

    fn word(&mut self, at: u16) -> u16 {
        let b = self.peek(at, 2);
        u16::from_le_bytes([b[0], b[1]])
    }

    /// The frame on the canvas, read once the CPU is outside any reader, fm or kernel call that maps
    /// another bank (`at_rest`).
    pub fn frame(&mut self) -> Vec<u8> {
        self.at_rest();
        self.app.frame()
    }

    /// Frames blitted since the boot, the first one included.
    pub fn blits(&mut self) -> u16 {
        self.word(BLITS)
    }

    /// Times the enter of `kind` has run since the boot.
    pub fn enters(&mut self, kind: u8) -> u16 {
        self.word(ENTERS + 2 * u16::from(kind - 1))
    }

    /// Times the shell has armed the sentinel since the boot: once for each frame whose blit has
    /// returned.
    pub fn arms(&mut self) -> u16 {
        self.word(ARMS)
    }

    /// Times the app has called app_key_waiting since the boot.
    pub fn key_waiting_calls(&mut self) -> u16 {
        self.word(WAITING)
    }

    /// Times the app has called scr_idle since the boot.
    pub fn idle_calls(&mut self) -> u16 {
        self.word(IDLES)
    }

    /// Times the app has called scr_key since the boot.
    pub fn scr_keys(&mut self) -> u16 {
        self.word(SCR_KEYS)
    }

    pub fn flag(&mut self, on: bool) {
        self.at_rest();
        self.app.poke(FLAG, &[u8::from(on)]);
    }

    pub fn depth(&mut self) -> usize {
        self.at_rest();
        let at = self.app.label("scr_count");
        usize::from(self.app.peek(at, 1)[0])
    }

    /// The open frames, bottom first.
    pub fn frames(&mut self) -> Vec<Vec<u8>> {
        self.at_rest();
        let depth = self.depth();
        let stack = self.app.label("SCR_STACK");
        self.app
            .m
            .read_ram(stack, 16 * depth)
            .chunks(16)
            .map(<[u8]>::to_vec)
            .collect()
    }

    /// Fills every byte of SCR_STACK and SCR_VARS that holds nothing at rest with a pattern: the
    /// framework's count and table, and the frames of the open screens, stay as they are.
    pub fn dirty_dead(&mut self) {
        use crate::realos::varied;
        let depth = self.depth();
        let (vars, stack) = (self.app.label("SCR_VARS"), self.app.label("SCR_STACK"));
        let (vars_size, stack_size) = (
            usize::from(self.app.label("SCR_VARS_SIZE")),
            usize::from(self.app.label("SCR_STACK_SIZE")),
        );
        self.app.poke(vars + 1, &varied(2, 0xC3));
        self.app.poke(vars + 5, &varied(vars_size - 5, 0xC4));
        let live = 16 * depth;
        self.app
            .m
            .load_ram(stack + live as u16, &varied(stack_size - live, 0x5A));
    }

    pub fn top_kind(&mut self) -> u8 {
        self.frames().last().unwrap()[0]
    }

    /// Taps a key the app turns into a key code, which reaches scr_key exactly once.
    pub fn tap(&mut self, scan: u8) {
        let before = self.scr_keys();
        self.press(scan);
        assert_eq!(
            self.scr_keys(),
            before + 1,
            "scancode {scan:02X} reached scr_key once"
        );
    }

    /// Taps 2nd, which gives the app no key code.
    pub fn tap_modifier(&mut self, scan: u8) {
        let before = self.scr_keys();
        self.press(scan);
        assert_eq!(self.scr_keys(), before, "scancode {scan:02X} is no key");
    }

    /// Taps a key while a refresh fails, which the shell answers with the error notice: the key
    /// never reaches scr_key.
    pub fn tap_lost(&mut self, scan: u8) {
        let before = self.scr_keys();
        self.press(scan);
        assert_eq!(
            self.scr_keys(),
            before,
            "scancode {scan:02X} was lost to the failure"
        );
    }

    fn press(&mut self, scan: u8) {
        self.app.m.press_key(scan);
        assert_eq!(self.app.m.run_app(TAP).stop, Stop::Limit);
        self.app.m.release_key(scan);
        assert_eq!(
            self.app.m.run_app(4 * TAP * self.patience).stop,
            Stop::Limit
        );
    }

    /// The regions' bytes after the app left: every one of both is filled as the home screen has it.
    pub fn assert_regions_put_away(&mut self) {
        let (stack, vars) = (self.app.label("SCR_STACK"), self.app.label("SCR_VARS"));
        let (stack_size, vars_size) = (
            usize::from(self.app.label("SCR_STACK_SIZE")),
            usize::from(self.app.label("SCR_VARS_SIZE")),
        );
        assert_eq!(self.app.peek(stack, stack_size), vec![0x20; stack_size]);
        assert_eq!(self.app.peek(vars, vars_size), vec![0; vars_size]);
    }

    /// Presses `scan` and runs until the app leaves.
    pub fn leave(&mut self, scan: u8) {
        self.app.m.press_key(scan);
        assert_eq!(
            self.app.m.run_app(8 * TAP).stop,
            Stop::Exited,
            "the app leaves"
        );
    }

    /// The frame is `want`, the last blit sent every row, nothing has been drawn since, and the
    /// LCD's memory holds the frame (`check_frame`). Counted by `lcd_checks` on this thread.
    #[track_caller]
    pub fn shows(&mut self, what: &str, want: &[u8]) {
        self.check_frame(what, Some(want), crate::frame_rig::Mask::Full);
    }

    /// ui_sent is FFh, ui_dirty is 0 and the controller's memory equals the frame.
    #[track_caller]
    pub fn assert_lcd_holds_the_frame(&mut self, what: &str) {
        self.check_frame(what, None, crate::frame_rig::Mask::Full);
    }

    /// As `assert_lcd_holds_the_frame` for a frame the app drew on its own, which may send only the
    /// rows it wrote: ui_sent is not 0.
    #[track_caller]
    pub fn assert_lcd_holds_the_idle_frame(&mut self, what: &str) {
        self.check_frame(what, None, crate::frame_rig::Mask::Idle);
    }

    pub fn sentinel(&mut self) -> (u16, u16) {
        (
            self.app.label("APP_SENTINEL"),
            self.app.label("APP_SENTINEL_FRAME"),
        )
    }
}

/// The frames the host model draws, packed as the app's frame is.
pub mod model {
    use crate::app::Built;
    use crate::realos::libraries_ui;
    use crate::ui_support::pack;
    use mcui::{Key, State, Status, Ui};

    /// The model's interface for `built`, on the Libraries screen, with its status table as
    /// `status` has it: none for every assertion unchecked.
    pub fn ui(built: &Built, status: &[Status]) -> Ui {
        let mut shown = built.shown();
        if let Some(shown) = shown.as_mut() {
            shown.status = status.to_vec();
        }
        libraries_ui(shown.as_ref())
    }

    /// The frame of `ui`.
    pub fn frame(ui: &Ui) -> Vec<u8> {
        pack(&ui.frame())
    }

    /// The Libraries screen of `built` with no status table.
    pub fn libraries(built: &Built) -> Vec<u8> {
        frame(&ui(built, &[]))
    }

    pub fn notice(title: &str, line: &str) -> Vec<u8> {
        pack(&mcui::notice_frame(title, &[line]))
    }

    /// The model's own notice for a feature that is not built yet.
    pub fn unavailable(title: &str) -> Vec<u8> {
        pack(&mcui::unavailable_frame(title))
    }

    /// The error notice has no model: the title and the line are the app's, drawn by the model's
    /// Notice.
    pub fn error(status: u8) -> Vec<u8> {
        notice("Error", &format!("Status {status:02X}"))
    }

    /// The model's program About, which F3 opens on the My proofs row.
    pub fn about(built: &Built) -> Vec<u8> {
        let mut ui = ui(built, &[]);
        let rows = built.stages.len().max(usize::from(built.library.is_some())) + 1;
        for _ in 0..rows {
            ui.press(Key::Down);
        }
        ui.press(Key::F3);
        assert_eq!(
            ui.state(),
            State::About,
            "the model opened the program's About"
        );
        frame(&ui)
    }
}
