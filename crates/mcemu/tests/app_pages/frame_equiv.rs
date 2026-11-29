//! The frame checks leave the machine as an unchecked walk has it: one scripted walk over the sections
//! screen, the list and the theorem screen, run with the forced full draw and without it, ends with the
//! same registers, clock, RAM, LCD memory, port reads and LCD port accesses.

use crate::frame_rig::{
    Counts, Mask, funnel_entries, mask_counts, reset_mask_counts, set_forced_draw, set_funnel,
};
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::Walker;
use mcui::Key;

/// Everything the harness can read of the machine at a point of the walk.
#[derive(PartialEq, Debug)]
struct Ended {
    regs: mcemu::Regs,
    clock: u32,
    ram: Vec<u8>,
    pages: [Vec<u8>; 2],
    lcd: Vec<bool>,
    /// Ports 0 to 7 and the timers' ports 30h to 38h as a read returns them.
    ports: Vec<u8>,
    keys_down: Vec<bool>,
    banks: Vec<(u8, u8)>,
    port_writes: Vec<mcemu::PortWrite>,
    lcd_trace: Vec<mcemu::LcdAccess>,
    blits: u16,
}

/// What the harness reads now, with the machine left where it stands.
fn read(shell: &mut Shell) -> Ended {
    let blits = u16::from_le_bytes(shell.app.peek(BLITS, 2).try_into().unwrap());
    let m = &mut shell.app.m;
    let lcd = m.lcd_ram();
    let ended = Ended {
        regs: m.regs(),
        clock: m.clock(),
        ram: m.read_ram(0x8000, 0x8000),
        pages: [m.ram_page(0).to_vec(), m.ram_page(1).to_vec()],
        lcd: (0..64).flat_map(|y| lcd.row(y).to_vec()).collect(),
        ports: (0..8).chain(0x30..0x39).map(|p| m.in_port(p)).collect(),
        keys_down: (0..64).map(|k| m.key_is_down(k)).collect(),
        banks: m.banks_written(),
        port_writes: m.take_port_writes(),
        lcd_trace: m.take_lcd_trace(),
        blits,
    };
    let (traced, writes) = (ended.lcd_trace.len(), ended.port_writes.len());
    assert!(
        traced < mcemu::Machine::lcd_trace_cap(),
        "{traced} LCD port accesses fill the record, which cuts a longer trace"
    );
    assert!(
        writes < mcemu::Machine::port_log_cap(),
        "{writes} port writes fill the record, which drops the writes after it"
    );
    ended
}

/// What a read of the logs gives after an earlier read took what they held: nothing.
fn drained(mut read: Ended) -> Vec<Ended> {
    assert!(!read.lcd_trace.is_empty(), "the read took a trace");
    read.port_writes.clear();
    read.lcd_trace.clear();
    vec![read]
}

/// What the harness reads once the frame under way is done and the CPU is outside any call.
fn capture(shell: &mut Shell) -> Ended {
    shell.finish_frame();
    shell.at_rest();
    read(shell)
}

/// The scripted walk, with the funnel of frame checks on or off and its forced full draw on or off,
/// captured at the start, after the sections screen opens, after seven DOWN, after two UP, and at the end.
fn walk(funnel: bool, forced: bool) -> (Vec<Ended>, Counts) {
    let _funnel = set_funnel(funnel);
    let _forced = set_forced_draw(forced);
    let mut walker = Walker::on_list(rich(), None, 5);
    walker.list.run.shell.app.m.trace_lcd(true);
    let mut points = vec![capture(&mut walker.list.run.shell)];
    walker.goto(30);
    let list = &mut walker.list;
    list.open_sections();
    points.push(capture(&mut list.run.shell));
    let keys = [
        (DOWN, Key::Down, 7),
        (UP, Key::Up, 2),
        (RIGHT, Key::Right, 1),
        (DOWN, Key::Down, 1),
        (LEFT, Key::Left, 1),
        (UP, Key::Up, 1),
    ];
    for (scan, key, times) in keys {
        for _ in 0..times {
            assert!(list.sections_key(scan, key), "the cursor moves");
        }
        if times > 1 {
            points.push(capture(&mut list.run.shell));
        }
    }
    list.leave(CLEAR, Key::Clear);
    walker.open();
    walker.press(DOWN, Key::Down);
    points.push(capture(&mut walker.list.run.shell));
    (points, walker.list.run.shell.counts())
}

fn same(a: &[Ended], b: &[Ended], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: points captured");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        let at = format!("{what}, point {i}");
        assert_eq!(x.blits, y.blits, "{at}: frames drawn");
        assert_eq!(x.regs, y.regs, "{at}: registers");
        assert_eq!(x.clock, y.clock, "{at}: clock");
        assert!(x.ram == y.ram, "{at}: RAM at 8000h to FFFFh");
        assert!(x.pages == y.pages, "{at}: RAM pages 0 and 1");
        assert!(x.lcd == y.lcd, "{at}: LCD memory");
        assert_eq!(
            x.ports, y.ports,
            "{at}: ports 0 to 7 and the timers' read back"
        );
        assert_eq!(x.keys_down, y.keys_down, "{at}: keys down");
        assert_eq!(x.banks, y.banks, "{at}: bank writes");
        assert!(x.port_writes == y.port_writes, "{at}: port write log");
        assert!(x.lcd_trace == y.lcd_trace, "{at}: the LCD's port accesses");
    }
}

#[test]
fn a_walk_with_the_frame_checks_ends_as_one_with_no_check_at_all() {
    reset_mask_counts();
    let before = funnel_entries();
    let (raw, none) = walk(false, false);
    assert_eq!(funnel_entries(), before, "the raw walk ran no frame check");
    assert_eq!(none, Counts::default(), "and counted nothing");
    let (checked, counts) = walk(true, true);
    let entered = funnel_entries() - before;
    let masks = mask_counts();
    println!("{entered} checks, {counts:?}");
    assert!(entered > 27, "{entered} frame checks ran");
    assert!(
        counts.bounded > 20,
        "{} frames of the walk have the model's rows to cover",
        counts.bounded
    );
    assert_eq!(
        counts.forced, counts.frames,
        "every frame had a forced draw"
    );
    assert!(
        masks.len() >= 3 && masks.contains_key(&0xFF) && masks.contains_key(&0x7F),
        "the walk drew full, scrolled and in view frames: {masks:02X?}"
    );
    assert!(raw.len() >= 5, "{} points", raw.len());
    let last = raw.last().unwrap();
    assert!(last.blits > 20, "{} frames drawn", last.blits);
    assert!(
        last.lcd_trace.len() > 1_000
            && raw.iter().map(|p| p.lcd_trace.len()).sum::<usize>() > 10_000,
        "the walk's LCD trace is long enough to mean something"
    );
    let writes: Vec<usize> = raw.iter().map(|p| p.port_writes.len()).collect();
    let traced: Vec<usize> = raw.iter().map(|p| p.lcd_trace.len()).collect();
    println!(
        "port writes by point {writes:?}, LCD accesses by point {traced:?}, clock {}",
        last.clock
    );
    assert!(
        writes.iter().sum::<usize>() > 0,
        "the port log holds writes: {writes:?}"
    );
    same(&raw, &checked, "no check against checked");
}

#[test]
fn a_walk_with_the_forced_full_draw_ends_as_one_without_it() {
    let ((with, forced), (without, unforced)) = (walk(true, true), walk(true, false));
    println!("forced draw on: {forced:?}, off: {unforced:?}");
    assert!(forced.frames > 0, "the walk drew frames");
    assert_eq!(
        forced.forced, forced.frames,
        "every frame of the walk had a forced draw"
    );
    assert_eq!(unforced.forced, 0, "no frame of the other walk had one");
    assert_eq!(
        unforced.frames, forced.frames,
        "the two walks drew the same number of frames"
    );
    same(&with, &without, "forced against not forced");
}

/// The shell on a sections screen after one move in view, reached with no frame check.
fn after_one_move() -> Walker {
    let _unchecked = set_funnel(false);
    let mut walker = Walker::on_list(rich(), None, 5);
    walker.list.run.shell.app.m.trace_lcd(true);
    walker.list.open_sections();
    assert!(walker.list.sections_key(DOWN, Key::Down));
    walker
}

#[test]
fn a_forced_draw_alone_leaves_the_machine_as_it_found_it() {
    let mut walker = after_one_move();
    let shell = &mut walker.list.run.shell;
    shell.at_rest();
    let before = drained(capture(shell));
    let clock = shell.app.m.clock();
    let frame = shell.blits();
    shell
        .try_forced_draw("one move", frame)
        .expect("the frame is the full draw's");
    let after = vec![capture(shell)];
    assert_eq!(after[0].clock, clock, "the clock did not move");
    same(&before, &after, "before and after a forced draw");
}

#[test]
fn a_frame_check_alone_leaves_the_machine_as_it_found_it() {
    let mut walker = after_one_move();
    let shell = &mut walker.list.run.shell;
    assert!(!shell.in_call(), "the CPU is outside any call");
    let before = drained(read(shell));
    shell.check_frame("one move", None, Mask::Exact(0x07));
    let after = vec![read(shell)];
    same(&before, &after, "before and after a frame check");
    shell.finish_frame();
    assert_ne!(
        read(shell).clock,
        before[0].clock,
        "a frame was under way, which the check ran on and put back"
    );
}

#[test]
fn a_stop_inside_the_arm_hook_counts_as_arming_so_a_power_down_cannot_poke_before_the_sentinel_is()
{
    let _unchecked = set_funnel(false);
    let mut walker = Walker::on_list(rich(), None, 5);
    let list = &mut walker.list;
    list.tap(DOWN);
    let hook = ARM_HOOK..ARM_HOOK + ARM_HOOK_LEN;
    let mut steps = 0;
    let shell = &mut list.run.shell;
    loop {
        assert_eq!(shell.app.m.run_app(1).stop, mcemu::Stop::Limit);
        steps += 1;
        assert!(
            steps < 2_000_000,
            "the key's frame never reached the arm hook"
        );
        if hook.contains(&shell.app.m.pc()) && shell.arms() == shell.blits() {
            break;
        }
    }
    let idle = shell.app.label("app_idle");
    let pc = shell.app.m.pc();
    assert!(
        hook.contains(&pc) && pc != idle,
        "stopped inside the hook at {pc:04X}"
    );
    shell.finish_frame();
    assert_eq!(shell.app.m.pc(), idle, "the frame under way was finished");
    let (sentinel, frame) = shell.sentinel();
    assert_eq!(
        shell.peek(sentinel, 1)[0],
        !shell.peek(frame, 1)[0],
        "the sentinel is armed"
    );
}

/// The check of a frame of the screen on top with its usual mask, after `ui_sent` is made `sent`.
fn found_after_poking_sent(walker: &mut Walker, sent: u8) -> Option<String> {
    let shell = &mut walker.list.run.shell;
    shell.finish_frame();
    let at = shell.app.label("ui_sent");
    shell.app.poke(at, &[sent]);
    shell
        .try_check_frame("a frame", None, Mask::Full)
        .err()
        .map(|found| found.0)
}

#[test]
fn a_frame_of_the_list_or_the_theorem_screen_that_sent_fewer_than_all_eight_rows_fails_the_check() {
    let mut walker = Walker::on_list(rich(), None, 5);
    assert_eq!(found_after_poking_sent(&mut walker, 0xFF), None, "the list");
    let said = found_after_poking_sent(&mut walker, 0x7F).expect("a partial frame on the list");
    assert!(said.contains("ui_sent is 7F, not FF"), "{said}");
    walker.goto(30);
    walker.open();
    assert_eq!(
        found_after_poking_sent(&mut walker, 0xFF),
        None,
        "the theorem"
    );
    let said = found_after_poking_sent(&mut walker, 0x07).expect("a partial frame on the theorem");
    assert!(said.contains("ui_sent is 07, not FF"), "{said}");
}
