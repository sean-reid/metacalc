//! The kernel's RAM across store_has and store_open on the reference OS 2.43, through the app
//! started from the APPS menu and run from its Libraries screen. Each case leaves the OS's
//! variables as its name says, by what the app itself made and the keys and the symbol table the
//! tests of the store use, then watches the spare page from the end of kernel_init to the first
//! kernel_verify. Ignored in the default run.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::checking_real::opened;
use crate::checkrig::*;
use crate::osvars::*;
use crate::realos::RealOs;
use crate::shellrig::*;
use crate::table::{self, VAR};
use crate::table_watch::*;

/// Free bytes the OS is left with in the cases that must refuse: below the 16 store_open asks
/// for beyond the table.
const SCARCE: u16 = 8;
const SETTLE_US: u32 = 1_500_000;

#[derive(Clone, Copy, Debug)]
enum Table {
    None,
    Own { archived: bool },
    Other { archived: bool },
    WrongSize,
}

struct Case {
    name: &'static str,
    table: Table,
    scarce: bool,
    end: End,
    expect: Expect,
}

fn cases() -> [Case; 8] {
    let ex = |bcalls, fate, stop| Expect { bcalls, fate, stop };
    [
        Case {
            name: "no table",
            table: Table::None,
            scarce: false,
            end: End::Verify,
            expect: ex([0, 0, 1], Some(ST_ABSENT), None),
        },
        Case {
            name: "this library's table in RAM, found by store_has, store_open not called",
            table: Table::Own { archived: false },
            scarce: false,
            end: End::Verify,
            expect: ex([0, 0, 0], None, None),
        },
        Case {
            name: "this library's table archived, moved back by store_open",
            table: Table::Own { archived: true },
            scarce: false,
            end: End::Verify,
            expect: ex([1, 0, 0], Some(WAS_ARCHIVED), None),
        },
        Case {
            name: "another library's table in RAM, replaced",
            table: Table::Other { archived: false },
            scarce: false,
            end: End::Verify,
            expect: ex([0, 1, 1], Some(ST_OTHER_LIBRARY), None),
        },
        Case {
            name: "another library's table archived, moved back and replaced",
            table: Table::Other { archived: true },
            scarce: false,
            end: End::Verify,
            expect: ex([1, 1, 1], Some(WAS_ARCHIVED | ST_OTHER_LIBRARY), None),
        },
        Case {
            name: "a table of the wrong size, archived, moved back and replaced",
            table: Table::WrongSize,
            scarce: false,
            end: End::Verify,
            expect: ex([1, 1, 1], Some(WAS_ARCHIVED | ST_BAD_SIZE), None),
        },
        Case {
            name: "too little free RAM, refused",
            table: Table::None,
            scarce: true,
            end: End::Stop,
            expect: ex([0, 0, 0], None, Some(ST_NO_RAM)),
        },
        Case {
            name: "this library's table archived, too little free RAM, refused",
            table: Table::Own { archived: true },
            scarce: true,
            end: End::Stop,
            expect: ex([0, 0, 0], None, Some(ST_ARCHIVED)),
        },
    ]
}

fn booted() -> RealOs {
    let built = proofs();
    let mut os = RealOs::boot(&built.file);
    install_hooks(&mut os.m, built, Enter::Real);
    hook_kernel(&mut os.m, built);
    hook_bcalls(&mut os.m, built);
    os
}

fn home(run: Run) -> RealOs {
    let mut run = run;
    run.press_us(SECOND, 150_000);
    run.step_us(SETTLE_US);
    run.press_us(MODE, 150_000);
    run.step_us(SETTLE_US);
    RealOs { m: run.shell.app.m }
}

/// The app run from a start with no table until `n` assertions are verified, left by 2nd+QUIT
/// with its table in RAM as the job wrote it, some assertions checked and some not.
fn partly_checked(n: usize) -> RealOs {
    let mut run = opened(booted(), proofs());
    run.m().press_key(F2);
    for _ in 0..n {
        run.run_to_on(KERNEL_PAGE, "kernel_verify", WAIT);
    }
    run.m().release_key(F2);
    let mut os = home(run);
    let (bytes, archived) = appvar_data(&mut os, VAR).expect("the job made its table");
    assert!(!archived);
    let marks = &bytes[10..];
    assert!(marks.iter().any(|&b| b != 0), "some assertion has a value");
    let count = usize::from(table::header_of(proofs().library.as_ref().unwrap()).1);
    let values: Vec<u8> = (0..count)
        .map(|i| (marks[i / 4] >> (2 * (i % 4))) & 3)
        .collect();
    assert!(values.contains(&0), "some assertion is left to check");
    os
}

fn archive(os: &mut RealOs) {
    toggle_archive_in_the_memory_menu(os);
    let e = find(os, APPVAR, VAR).expect("the table is there");
    assert_ne!(e.page, 0, "the table is archived");
}

/// The OS's variables as `case` says, at the home screen.
fn prepared(case: &Case) -> RealOs {
    let mut os = match case.table {
        Table::None => booted(),
        _ => partly_checked(3),
    };
    match case.table {
        Table::None | Table::Own { archived: false } => {}
        Table::Own { archived: true } => archive(&mut os),
        Table::Other { archived } => {
            let crc = appvar_data(&mut os, VAR).expect("the table").0[2];
            poke_appvar(&mut os, VAR, 2, &[crc ^ 1]);
            if archived {
                archive(&mut os);
            }
        }
        Table::WrongSize => {
            archive(&mut os);
            let e = find(&mut os, APPVAR, VAR).unwrap();
            let at = archived_size_at(&e, VAR);
            let size = os.m.read_flash(e.page, at, 2);
            let short = u16::from_le_bytes([size[0], size[1]]) - 4;
            os.m.load_flash(e.page, at, &short.to_le_bytes());
        }
    }
    os
}

fn on_the_reference_os(case: &Case) -> Observed {
    let built = proofs();
    let mut run = opened(prepared(case), built);
    if case.scarce {
        let mut os = RealOs { m: run.shell.app.m };
        let free = free_ram(&mut os);
        let fps = word(&mut os, FPS);
        poke(&mut os, FPS, &(fps + free - SCARCE).to_le_bytes());
        assert_eq!(free_ram(&mut os), SCARCE);
        run = Run::from_shell(Shell::over(App::on_real_os_in(os.m, built)), built);
    }
    let seen = observe(&mut run, case.end);
    println!("{}: {}", case.name, seen.win.summary());
    for hit in seen.win.foreign.iter().take(40) {
        println!("  {hit:?}");
    }
    case.expect.holds(&seen, case.name);
    if let End::Verify = case.end {
        run.run_to("far_ui_blit", WAIT);
        let mut os = RealOs { m: run.shell.app.m };
        let (bytes, archived) = appvar_data(&mut os, VAR).expect("the table is there");
        assert!(!archived, "{}: the table is in RAM", case.name);
        assert_eq!(
            bytes[..8],
            own_header()[..],
            "{}: the table's header",
            case.name
        );
    }
    seen
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_no_branch_of_store_open_writes_the_kernels_ram_before_the_first_verify() {
    for case in &cases() {
        let seen = on_the_reference_os(case);
        assert_eq!(seen.win.foreign, [], "{}", case.name);
        assert_eq!(seen.win.unrecorded, [], "{}", case.name);
        assert!(!seen.win.touched_relied_on(), "{}", case.name);
    }
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_an_on_that_pauses_the_job_and_its_resume_write_nothing_into_the_kernels_ram()
{
    let mut run = opened(booted(), proofs());
    let win = observe_on_pause(&mut run);
    println!("ON pause: {}", win.summary());
    assert_eq!(win.foreign, []);
    assert_eq!(win.unrecorded, []);
}

/// 2nd pressed and let go in the middle of a check, then the OS's own timer until it powers the
/// calculator down, ON, and the verifies after the wake.
#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_a_second_chord_held_to_the_power_down_and_the_wake_write_nothing_into_the_kernels_ram()
 {
    let mut run = opened(booted(), proofs());
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "kernel_verify", WAIT);
    let target = run.shell.app.label("kernel_verify");
    let kernel = kernel_range(&run);
    let inits = run.kernel_calls()[3];
    let mut watch = Watcher::start(run.m(), kernel);
    run.m().release_key(F2);
    run.m().press_key(SECOND);
    watch.run_for(run.m(), 150_000);
    run.m().release_key(SECOND);
    let mut seconds = 0;
    while run.m().in_port(3) & 0x10 == 0 {
        assert!(seconds < 900, "no power down in 900 s");
        watch.run_for(run.m(), 5_000_000);
        seconds += 5;
    }
    println!("powered down after {seconds} s");
    run.m().press_key(mcemu::Machine::KEY_ON);
    watch.run_for(run.m(), 150_000);
    run.m().release_key(mcemu::Machine::KEY_ON);
    watch.run_for(run.m(), 3_000_000);
    assert_eq!(run.m().in_port(3) & 0x10, 0, "the calculator woke");
    run.m().press_key(SECOND);
    watch.run_for(run.m(), 150_000);
    run.m().release_key(SECOND);
    run.m().press_key(F2);
    watch.until(run.m(), KERNEL_PAGE, target);
    assert!(
        run.kernel_calls()[3] > inits,
        "kernel_init was entered again before the next verify"
    );
    let win = watch.finish(run.m());
    println!("2nd chord, power down, wake: {}", win.summary());
    assert_eq!(win.foreign, []);
    assert_eq!(win.unrecorded, []);
}
