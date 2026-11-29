use mcemu::{Machine, STUB_ROM, Stop};

const CODE: u16 = 0x9000;
const COUNTER: u16 = 0xA200;

/// `di`, then forever: wait for the LCD controller, `inc (COUNTER)`, send it as data, `ld (COUNTER+1),a`.
fn program() -> Vec<u8> {
    let [c0, c1] = COUNTER.to_le_bytes();
    vec![
        0xF3, // di
        0xDB, 0x10, // wait: in a,(10h)
        0x17, // rla
        0x38, 0xFB, // jr c,wait
        0x21, c0, c1,   // ld hl,COUNTER
        0x34, // inc (hl)
        0x7E, // ld a,(hl)
        0xD3, 0x11, // out (11h),a
        0x23, // inc hl
        0x77, // ld (hl),a
        0x18, 0xF0, // jr wait
    ]
}

struct State {
    regs: mcemu::Regs,
    clock: u32,
    ram: Vec<u8>,
    lcd: Vec<bool>,
    shown: Vec<bool>,
}

fn state(m: &mut Machine) -> State {
    let lcd = m.lcd_ram();
    let shown = m.lcd();
    State {
        regs: m.regs(),
        clock: m.clock(),
        ram: m.read_ram(0x8000, 0x8000),
        lcd: (0..64)
            .flat_map(|y| lcd.row(y).to_vec())
            .collect::<Vec<bool>>(),
        shown: (0..64)
            .flat_map(|y| shown.row(y).to_vec())
            .collect::<Vec<bool>>(),
    }
}

fn same(a: &State, b: &State, what: &str) {
    assert_eq!(a.regs, b.regs, "{what}: registers");
    assert_eq!(a.clock, b.clock, "{what}: clock");
    assert!(a.ram == b.ram, "{what}: RAM");
    assert!(a.lcd == b.lcd, "{what}: the LCD controller's memory");
    assert!(
        a.shown == b.shown,
        "{what}: the screen as the core shows it"
    );
}

#[test]
fn a_restored_machine_is_the_snapshot_and_runs_on_as_the_first_one_did() {
    let mut m = Machine::new(STUB_ROM).expect("stub ROM boots");
    m.out_port(0x10, 0x03);
    m.load_ram(CODE, &program());
    assert_eq!(m.run(CODE, 40_000).stop, Stop::Limit);
    let before = state(&mut m);
    assert!(
        before.ram[usize::from(COUNTER - 0x8000)] > 10,
        "the program ran"
    );
    assert!(before.lcd.iter().any(|&p| p), "the program drew");
    assert!(before.shown.iter().any(|&p| p), "the display is on");
    let snapshot = m.snapshot();

    assert_eq!(m.resume(60_000).stop, Stop::Limit);
    let ahead = state(&mut m);
    assert_ne!(ahead.clock, before.clock);
    assert!(ahead.ram != before.ram, "the program changed RAM");
    assert!(ahead.lcd != before.lcd, "the program changed the LCD");

    m.restore(&snapshot);
    same(&state(&mut m), &before, "restored");

    assert_eq!(m.resume(60_000).stop, Stop::Limit);
    same(&state(&mut m), &ahead, "run on from the restored machine");
}

#[test]
fn a_restore_cuts_the_lcd_trace_back_to_what_it_held_at_the_snapshot() {
    let traced = |snap: bool| {
        let mut m = Machine::new(STUB_ROM).expect("stub ROM boots");
        m.load_ram(CODE, &program());
        m.trace_lcd(true);
        assert_eq!(m.run(CODE, 20_000).stop, Stop::Limit);
        if snap {
            let snapshot = m.snapshot();
            assert_eq!(m.resume(20_000).stop, Stop::Limit);
            m.restore(&snapshot);
        }
        m.take_lcd_trace()
    };
    let (held, restored) = (traced(false), traced(true));
    assert!(held.len() > 20, "the trace held {} accesses", held.len());
    assert!(
        restored == held,
        "the restored trace holds the same accesses"
    );
}

/// `out (1),a` forever with A at 0FFh: every write is logged, with its clock.
fn port_program() -> Vec<u8> {
    vec![0xF3, 0x3E, 0xFF, 0xD3, 0x01, 0x18, 0xFC]
}

#[test]
fn a_restore_cuts_the_port_write_log_back_to_what_it_held_at_the_snapshot() {
    let logged = |snap: bool| {
        let mut m = Machine::new(STUB_ROM).expect("stub ROM boots");
        m.load_ram(CODE, &port_program());
        assert_eq!(m.run(CODE, 4_000).stop, Stop::Limit);
        if snap {
            let snapshot = m.snapshot();
            assert_eq!(m.resume(4_000).stop, Stop::Limit);
            m.restore(&snapshot);
        }
        m.take_port_writes()
    };
    let (held, restored) = (logged(false), logged(true));
    assert!(held.len() > 20, "the log held {} writes", held.len());
    assert!(restored == held, "the restored log holds the same writes");
}

#[test]
fn a_restore_puts_back_a_flash_write_and_the_bank_mapping() {
    let mut m = Machine::new(STUB_ROM).expect("stub ROM boots");
    let flash = m.read_flash(0, 0x100, 8);
    let bank = m.in_port(6);
    let snapshot = m.snapshot();

    let written: Vec<u8> = flash.iter().map(|b| !b).collect();
    m.load_flash(0, 0x100, &written);
    let other = bank ^ 0x01;
    m.out_port(6, other);
    assert_eq!(m.read_flash(0, 0x100, 8), written, "the flash write took");
    assert_eq!(m.in_port(6), other, "the bank mapping changed");

    m.restore(&snapshot);
    assert_eq!(m.read_flash(0, 0x100, 8), flash, "the flash is as it was");
    assert_eq!(m.in_port(6), bank, "the bank mapping is as it was");
}
