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
}

const CASES: [Case; 8] = [
    Case {
        name: "no table",
        table: Table::None,
        scarce: false,
        end: End::Verify,
    },
    Case {
        name: "this library's table in RAM",
        table: Table::Own { archived: false },
        scarce: false,
        end: End::Verify,
    },
    Case {
        name: "this library's table archived",
        table: Table::Own { archived: true },
        scarce: false,
        end: End::Verify,
    },
    Case {
        name: "another library's table in RAM",
        table: Table::Other { archived: false },
        scarce: false,
        end: End::Verify,
    },
    Case {
        name: "another library's table archived",
        table: Table::Other { archived: true },
        scarce: false,
        end: End::Verify,
    },
    Case {
        name: "a table of the wrong size",
        table: Table::WrongSize,
        scarce: false,
        end: End::Verify,
    },
    Case {
        name: "too little free RAM",
        table: Table::None,
        scarce: true,
        end: End::Stop,
    },
    Case {
        name: "this library's table archived, too little free RAM",
        table: Table::Own { archived: true },
        scarce: true,
        end: End::Stop,
    },
];

fn booted() -> RealOs {
    let built = proofs();
    let mut os = RealOs::boot(&built.file);
    install_hooks(&mut os.m, built, Enter::Real);
    hook_kernel(&mut os.m, built);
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
            poke_appvar(&mut os, VAR, 2, &[0xA5]);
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

fn on_the_reference_os(case: &Case) -> Window {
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
    let win = observe(&mut run, case.end);
    println!("{}: {}", case.name, win.summary());
    for hit in win.foreign.iter().take(40) {
        println!("  {hit:?}");
    }
    win
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_no_branch_of_store_open_writes_the_kernels_ram_before_the_first_verify() {
    for case in &CASES {
        let win = on_the_reference_os(case);
        assert_eq!(win.foreign, [], "{}", case.name);
        assert_eq!(win.relied_on_changed, [], "{}", case.name);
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
    let mut watch = Watcher::start(run.m());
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
    run.m().press_key(SECOND);
    watch.run_for(run.m(), 150_000);
    run.m().release_key(SECOND);
    run.m().press_key(F2);
    watch.until(run.m(), KERNEL_PAGE, target);
    let win = watch.finish(run.m());
    println!("2nd chord, power down, wake: {}", win.summary());
    assert_eq!(win.foreign, []);
}
