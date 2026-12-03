//! The cross-page call (app/src/farcall.inc) on the page check app's five pages. The callees
//! are the check app's own routines, which record what they were called with in RAM and return
//! what the test put there, so what the routine delivers is compared with the test's values and
//! never with the routine's own.

use mcemu::{Machine, Regs, STUB_ROM, Stop, decode_app};

#[path = "farcall/interrupts.rs"]
mod interrupts;

const APP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pagecheck.8xk"));
const LABELS: &str = include_str!(concat!(env!("OUT_DIR"), "/pagecheck.lab"));

const BASE: u8 = 0x69;
const DRIVER: u16 = 0x9000;
const STACK: u16 = 0xA800;
const FILL: u8 = 0xEE;
const LIMIT: u32 = 20_000;
const KEY_CLEAR: u8 = 0x0F;
const KBD_SCAN_CODE: u16 = 0x843F;
/// The address the include is placed at and the pages' constants, written here and not read from
/// the app.
const FAR_CALL: u16 = 0x4083;
const K: [u8; 5] = [0x30, 0x11, 0x22, 0x44, 0x55];
/// The constants the nesting routines read after their inner call has returned.
const NEST_K: [u8; 5] = [!0x30, !0x11, !0x22, !0x44, !0x55];
/// The code pages, and the bytes of far code each carries.
const PAGES: usize = 5;
const FAR_CODE: usize = 93;
const HANDLER: u16 = 0x9200;
const MARK: u16 = 0x9400;

fn label(name: &str) -> u16 {
    LABELS
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(" = ")?;
            key.eq_ignore_ascii_case(name)
                .then(|| u16::from_str_radix(&value[1..], 16).unwrap())
        })
        .unwrap_or_else(|| panic!("no label {name}"))
}

fn entry(k: usize) -> u16 {
    label(&format!("far_page{k}"))
}

/// A launched machine with the check app installed, which has run `far_init` on its entry page
/// as the app's start does, and then stands on page `from` of it.
fn machine(from: usize) -> Machine {
    let mut m = launched(BASE);
    run_far_init(&mut m, BASE);
    m.out_port(0x06, BASE - from as u8);
    m
}

fn launched(base: u8) -> Machine {
    let mut m = Machine::new(STUB_ROM).expect("stub ROM boots");
    m.install_app(APP, base).expect("the app installs");
    m.launch(base).expect("the app launches");
    m
}

/// Runs `far_init` with port 6 at `page`, after clearing the table it fills.
fn run_far_init(m: &mut Machine, page: u8) {
    let [i0, i1] = label("far_init").to_le_bytes();
    m.load_ram(label("far_a"), &[0xEE; 7]);
    m.load_ram(DRIVER, &[0xCD, i0, i1, 0x76, 0x18, 0xFD]);
    m.out_port(0x06, page);
    m.set_regs(&regs(0, 0, 0, 0, 0));
    finish(m, DRIVER + 3, "far_init");
}

/// Writes `ld ix, target / call entry / halt / jr halt` at DRIVER and returns the address of the halt.
fn driver(m: &mut Machine, target: u16, entry: u16) -> u16 {
    let [t0, t1] = target.to_le_bytes();
    let [e0, e1] = entry.to_le_bytes();
    m.load_ram(
        DRIVER,
        &[0xDD, 0x21, t0, t1, 0xCD, e0, e1, 0x76, 0x18, 0xFD],
    );
    DRIVER + 7
}

fn regs(af: u16, bc: u16, de: u16, hl: u16, iff: u8) -> Regs {
    Regs {
        af,
        bc,
        de,
        hl,
        ix: 0x1111,
        iy: 0x89F0,
        sp: STACK,
        pc: DRIVER,
        af2: 0x2222,
        bc2: 0x3333,
        de2: 0x4444,
        hl2: 0x5555,
        i: 0xFF,
        iff1: iff,
        iff2: iff,
        im: 1,
    }
}

/// Runs to the HALT at `halt` and says where the CPU stopped.
fn finish(m: &mut Machine, halt: u16, what: &str) -> Regs {
    let run = m.resume(LIMIT);
    assert!(
        matches!(run.stop, Stop::Limit | Stop::Halted),
        "{what}: the run ended with {:?}",
        run.stop
    );
    let r = m.regs();
    assert!(
        (halt..=halt + 2).contains(&r.pc),
        "{what}: stopped at {:04X}, not at the halt {halt:04X}",
        r.pc
    );
    r
}

/// What the callee `snoop` is to see and return, laid out as the app's RAM holds it.
struct Case {
    af: u16,
    bc: u16,
    de: u16,
    hl: u16,
    reply: [u16; 4],
}

fn case(n: usize, f: u8) -> Case {
    let a = (0x35 + 0x2B * n) as u8;
    let w = |salt: u16| (0x1234 + salt.wrapping_mul(0x0111 + n as u16)).rotate_left(n as u32);
    Case {
        af: u16::from(a) << 8 | u16::from(f),
        bc: w(1),
        de: w(2),
        hl: w(3),
        reply: [
            u16::from(!a) << 8 | u16::from(!f),
            !w(1),
            w(2) ^ 0xA5A5,
            w(3) ^ 0x5A5A,
        ],
    }
}

fn words(m: &mut Machine, name: &str) -> [u16; 4] {
    let b = m.read_ram(label(name), 8);
    std::array::from_fn(|i| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]))
}

/// A call of `snoop` on page `k` from page `from` with the values of `c`.
struct Snoop {
    from: usize,
    k: usize,
    c: Case,
    iff: u8,
}

impl Snoop {
    fn msg(&self) -> String {
        format!(
            "from page {} to page {}, AF {:04X}, interrupts {}",
            self.from, self.k, self.c.af, self.iff
        )
    }

    fn setup(&self) -> (Machine, u16) {
        let mut m = machine(self.from);
        let halt = driver(&mut m, label("snoop"), entry(self.k));
        let reply: Vec<u8> = self.c.reply.iter().flat_map(|w| w.to_le_bytes()).collect();
        m.load_ram(label("pc_reply"), &reply);
        m.set_regs(&regs(self.c.af, self.c.bc, self.c.de, self.c.hl, self.iff));
        (m, halt)
    }

    /// Checks both directions, the page afterwards and what the routine promises to leave alone.
    /// A test that injected an interrupt cannot say what the handler did to the shadow registers
    /// or the interrupt flag.
    fn verify(&self, m: &mut Machine, r: &Regs, injected: bool) {
        let (c, msg) = (&self.c, self.msg());
        assert_eq!(words(m, "pc_seen"), [c.af, c.bc, c.de, c.hl], "seen, {msg}");
        assert_eq!([r.af, r.bc, r.de, r.hl], c.reply, "returned, {msg}");
        assert_eq!(
            m.read_ram(label("pc_seen_pg"), 1)[0],
            BASE - self.k as u8,
            "{msg}"
        );
        assert_eq!(
            m.in_port(0x06),
            BASE - self.from as u8,
            "the caller's page, {msg}"
        );
        assert_eq!(r.sp, STACK, "{msg}");
        assert_eq!(r.iy, 0x89F0, "{msg}");
        if !injected {
            assert_eq!(
                (r.iff1, r.iff2),
                (self.iff, self.iff),
                "the interrupt state, {msg}"
            );
        }
        if !injected && self.iff == 0 {
            assert_eq!(
                (r.af2, r.bc2, r.de2, r.hl2),
                (0x2222, 0x3333, 0x4444, 0x5555),
                "the shadow registers, {msg}"
            );
        }
    }
}

/// A call of `p1_nest`, of `p3_nest`, which calls `p1_nest` from page 3, or of `p4_nest`, which
/// calls `p3_nest` from page 4, entered from page `from` through the entry for page `via`, with B
/// and C.
struct Nest {
    from: usize,
    via: usize,
    b: u8,
    c: u8,
}

impl Nest {
    fn msg(&self) -> String {
        format!(
            "from page {} through page {}, B {:02X}, C {:02X}",
            self.from, self.via, self.b, self.c
        )
    }

    fn setup(&self) -> (Machine, u16) {
        let mut m = machine(self.from);
        let halt = driver(
            &mut m,
            label(&format!("p{}_nest", self.via)),
            entry(self.via),
        );
        let bc = u16::from(self.b) << 8 | u16::from(self.c);
        m.set_regs(&regs(0x00D7, bc, 0x7777, 0x8888, 0));
        (m, halt)
    }

    fn verify(&self, m: &mut Machine, r: &Regs) {
        let leaf = |k: u8| k.wrapping_add(self.b).wrapping_add(self.c);
        let msg = self.msg();
        assert_eq!(r.de >> 8, u16::from(leaf(K[1])), "page 1's leaf, {msg}");
        assert_eq!(
            r.hl,
            u16::from(leaf(K[2])) << 8 | u16::from(leaf(K[0])),
            "pages 2 and 0, {msg}"
        );
        assert_eq!(r.bc, u16::from(self.b) << 8 | u16::from(self.c), "{msg}");
        assert_eq!(
            r.af >> 8,
            u16::from(NEST_K[1]),
            "page 1's constant, read after its inner call returned, {msg}"
        );
        assert_eq!(
            r.de & 0xFF,
            u16::from(NEST_K[2]),
            "page 2's constant, read after its inner call returned, {msg}"
        );
        if self.via >= 3 {
            let seen = m.read_ram(label("pc_p3"), 2);
            assert_eq!(seen[0], leaf(K[3]), "page 3's leaf, {msg}");
            assert_eq!(
                seen[1], NEST_K[3],
                "page 3's constant, read after its inner call returned, {msg}"
            );
        }
        if self.via == 4 {
            let seen = m.read_ram(label("pc_p4"), 2);
            assert_eq!(seen[0], leaf(K[4]), "page 4's leaf, {msg}");
            assert_eq!(
                seen[1], NEST_K[4],
                "page 4's constant, read after its inner call returned, {msg}"
            );
        }
        assert_eq!(m.in_port(0x06), BASE - self.from as u8, "{msg}");
        assert_eq!(r.sp, STACK, "{msg}");
    }
}

#[test]
fn the_routine_has_the_same_bytes_at_the_same_address_on_every_page() {
    let pages = decode_app(APP).unwrap();
    assert_eq!(pages.len(), PAGES);
    assert_eq!(label("far_call"), FAR_CALL);
    assert_eq!(label("far_jump"), FAR_CALL);
    let (from, to) = (
        usize::from(FAR_CALL - 0x4000),
        usize::from(label("far_end") - 0x4000),
    );
    println!("the routine is {} bytes at {FAR_CALL:04X}", to - from);
    assert_eq!(to - from, FAR_CODE, "the routine's bytes");
    for (k, page) in pages.iter().enumerate() {
        assert_eq!(pages[0][from..to], page[from..to], "page {k}");
        assert_eq!(
            page[from..from + 2],
            [0xDD, 0xE9],
            "jp (ix) opens the routine on page {k}"
        );
    }
}

/// Each far_pageN stores A in far_a, reads port 6, pushes it and loads the page's number from far_pg + N, and then
/// reaches the port write at far_cross: `ld (far_a), a`, `in a, (6)`, `push af`, `ld a, (far_pg + N)`, and a `jr
/// far_cross` or, for far_page2, the fall into it. far_cross starts with `out (6), a`.
#[test]
fn each_far_page_entry_loads_its_own_page_number_and_goes_to_the_port_write() {
    let pages = decode_app(APP).unwrap();
    let page = &pages[0];
    let at = |name: &str| usize::from(label(name) - 0x4000);
    let [a0, a1] = label("far_a").to_le_bytes();
    let cross = label("far_cross");
    assert_eq!(
        page[at("far_cross")..at("far_cross") + 2],
        [0xD3, 0x06],
        "out (6), a opens far_cross"
    );
    for n in 0..PAGES {
        let [p0, p1] = (label("far_pg") + n as u16).to_le_bytes();
        let from = at(&format!("far_page{n}"));
        assert_eq!(
            page[from..from + 9],
            [0x32, a0, a1, 0xDB, 0x06, 0xF5, 0x3A, p0, p1],
            "far_page{n} loads far_pg + {n} after pushing the port's page"
        );
        let next = label(&format!("far_page{n}")) + 9;
        if n == 2 {
            assert_eq!(next, cross, "far_page2 falls into far_cross");
        } else {
            let jump = page[from + 9..from + 11].to_vec();
            let to = i32::from(next) + 2 + i32::from(jump[1] as i8);
            assert_eq!(
                (jump[0], to),
                (0x18, i32::from(cross)),
                "far_page{n} jumps to far_cross"
            );
        }
    }
}

#[test]
fn registers_and_every_flag_survive_in_both_directions_from_any_page_to_any_page() {
    for from in 0..PAGES {
        for k in 0..PAGES {
            for f in 0..=255u8 {
                let iff = (usize::from(f) + from + k) as u8 % 2;
                let call = Snoop {
                    from,
                    k,
                    c: case(usize::from(f) % 8, f),
                    iff,
                };
                let (mut m, halt) = call.setup();
                let r = finish(&mut m, halt, &call.msg());
                call.verify(&mut m, &r, false);
            }
        }
    }
}

#[test]
fn a_call_nests_three_four_and_five_deep_and_returns_through_every_page() {
    for from in 0..PAGES {
        for via in [1, 3, 4] {
            for (b, c) in [(3u8, 4u8), (0xFE, 0x05), (0x80, 0x80)] {
                let call = Nest { from, via, b, c };
                let (mut m, halt) = call.setup();
                let r = finish(&mut m, halt, &call.msg());
                call.verify(&mut m, &r);
            }
        }
    }
}

#[test]
fn a_call_to_each_page_from_each_page_runs_that_pages_own_routine() {
    const SEED_A: u8 = 0xA5;
    for from in 0..PAGES {
        for (k, page_k) in K.into_iter().enumerate() {
            let (b, c) = (0x07u8, 0x10 + from as u8);
            let want = page_k + b + c;
            assert_ne!(want, SEED_A, "a bare return would not be told apart");
            let mut m = machine(from);
            let halt = driver(&mut m, label("leaf"), entry(k));
            let bc = u16::from(b) << 8 | u16::from(c);
            m.set_regs(&regs(u16::from(SEED_A) << 8 | 0x54, bc, 0, 0, 0));
            let r = finish(&mut m, halt, &format!("from page {from} to page {k}"));
            assert_eq!(
                r.af >> 8,
                u16::from(want),
                "page {k}'s leaf, called from page {from}"
            );
            assert_eq!(m.in_port(0x06), BASE - from as u8, "from page {from}");
        }
    }
}

#[test]
fn a_callee_that_maps_another_code_page_itself_still_brings_the_caller_back() {
    for from in 0..PAGES {
        for k in 0..PAGES {
            for to in (0..PAGES).filter(|&to| to != from && to != k) {
                let mut m = machine(from);
                let halt = driver(&mut m, label("hop"), entry(k));
                m.load_ram(label("pc_hop"), &[BASE - to as u8]);
                m.set_regs(&regs(0x5AD7, 0x5678, 0x9ABC, 0xDEF0, 0));
                let msg = format!("from page {from}, callee on {k} maps page {to}");
                let r = finish(&mut m, halt, &msg);
                assert_eq!(
                    m.read_ram(label("pc_seen_pg"), 1)[0],
                    BASE - to as u8,
                    "the page the callee saw after its own write, {msg}"
                );
                assert_eq!(m.in_port(0x06), BASE - from as u8, "{msg}");
                assert_eq!(
                    [r.af, r.bc, r.de, r.hl, r.sp],
                    [0x5AD7, 0x5678, 0x9ABC, 0xDEF0, STACK],
                    "{msg}"
                );
            }
        }
    }
}

#[test]
fn far_init_stores_the_page_it_was_entered_on_and_the_four_below_it() {
    for page in [BASE, 0x50, 0x2C] {
        let mut m = launched(page);
        run_far_init(&mut m, page);
        assert_eq!(
            m.read_ram(label("far_pg"), 5),
            [page, page - 1, page - 2, page - 3, page - 4],
            "entered on page {page:02X}"
        );
        assert_eq!(
            m.read_ram(label("far_a"), 1),
            [0xEE],
            "far_a is not far_init's"
        );
        assert_eq!(
            m.read_ram(label("far_pg") + 5, 1),
            [0xEE],
            "the byte after far_pg is not far_init's"
        );
    }
}

#[test]
fn a_crossing_uses_four_bytes_of_stack_below_the_return_address_through_every_entry() {
    for k in 0..PAGES {
        let mut m = machine(0);
        let halt = driver(&mut m, label("leaf"), entry(k));
        m.load_ram(STACK - 64, &[FILL; 64]);
        m.set_regs(&regs(0, 0x0102, 0, 0, 0));
        finish(&mut m, halt, "stack");
        let below = m.read_ram(STACK - 64, 64);
        let lowest = below
            .iter()
            .position(|&b| b != FILL)
            .expect("the stack was used");
        let used = 64 - lowest;
        println!("far_page{k}: stack used {used} bytes including the 2 of the caller's own call");
        assert_eq!(used, 2 + 4, "far_page{k}");
    }
}

#[test]
fn open_crossings_use_four_bytes_each_and_the_calls_that_opened_them() {
    for (deep, via) in [(4, 3), (5, 4)] {
        let mut m = machine(0);
        let halt = driver(&mut m, label(&format!("p{via}_nest")), entry(via));
        m.load_ram(STACK - 64, &[FILL; 64]);
        m.set_regs(&regs(0, 0x0102, 0, 0, 0));
        finish(&mut m, halt, "nested");
        let below = m.read_ram(STACK - 64, 64);
        let lowest = below
            .iter()
            .position(|&b| b != FILL)
            .expect("the stack was used");
        let used = 64 - lowest;
        println!("stack used {deep} deep: {used} bytes");
        assert_eq!(used, deep * (2 + 4), "{deep} crossings open");
    }
}

#[test]
fn a_crossing_leaves_every_byte_of_bank_c_alone() {
    let pattern: Vec<u8> = (0..0x4000usize)
        .map(|i| (i * 7 + (i >> 8) * 13 + 0x3D) as u8)
        .collect();
    for from in 0..PAGES {
        for k in 0..PAGES {
            let mut m = machine(from);
            let halt = driver(&mut m, label("snoop"), entry(k));
            m.load_ram(0xC000, &pattern);
            let call = Snoop {
                from,
                k,
                c: case(k + 1, 0xD7),
                iff: 0,
            };
            m.load_ram(label("pc_reply"), &[0x11; 8]);
            m.set_regs(&regs(0x5AD7, 0x0102, 0x0304, 0x0506, 0));
            finish(&mut m, halt, &call.msg());
            let after = m.read_ram(0xC000, 0x4000);
            let at = after.iter().zip(&pattern).position(|(a, b)| a != b);
            assert!(
                at.is_none(),
                "bank C changed at {:04X}, from page {from} to {k}",
                0xC000 + at.unwrap_or(0)
            );
        }
    }
}

/// The T-states of a run of the driver on a launched machine, with the OS's wait-state ports
/// as `launch` sets them or cleared.
fn tstates(target: u16, entry: Option<u16>, from: usize, waits: bool) -> u32 {
    let mut m = machine(from);
    if !waits {
        for port in [0x29, 0x2A, 0x2E] {
            m.out_port(port, 0);
        }
    }
    let [t0, t1] = target.to_le_bytes();
    let call = match entry {
        Some(entry) => {
            let [e0, e1] = entry.to_le_bytes();
            vec![0xDD, 0x21, t0, t1, 0xCD, e0, e1, 0x76]
        }
        None => vec![0xCD, t0, t1, 0x76],
    };
    m.load_ram(DRIVER, &call);
    m.out_port(0x06, BASE);
    m.load_ram(STACK - 2, &[0, 0]);
    let run = m.run(DRIVER, LIMIT);
    assert_eq!(run.stop, Stop::Halted);
    run.tstates
}

/// The T-states a crossing costs over a plain call, `ld ix` included, per entry: counted by hand
/// without wait states, and measured with the OS's wait-state ports. The window is the figure
/// and the 2 T-states a different instruction mix could add.
const WITHOUT_WAITS: [u32; 5] = [198, 198, 186, 198, 198];
const WITH_WAITS: [u32; 5] = [224, 224, 211, 224, 224];
const WINDOW: u32 = 2;

#[test]
fn each_entry_costs_its_counted_figure_over_a_plain_call() {
    for (waits, want) in [(false, WITHOUT_WAITS), (true, WITH_WAITS)] {
        let plain = tstates(label("leaf"), None, 0, waits);
        for (k, want) in want.into_iter().enumerate() {
            let far = tstates(label("leaf"), Some(entry(k)), 0, waits);
            let extra = far - plain;
            println!(
                "far_page{k}, {} wait states: {far} T-states, {extra} over a plain call of {plain}",
                if waits { "with" } else { "without" }
            );
            assert!(
                (want..=want + WINDOW).contains(&extra),
                "far_page{k}: {extra} T-states over a plain call, wanted {want} to {}",
                want + WINDOW
            );
        }
    }
}
