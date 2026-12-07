//! The write watch of table_watch.rs against writes planted in its window on the stub OS: from RAM
//! as the OS would write, from the kernel's page outside the kernel's own code as the check job
//! would, and through another bank, which only the page compare sees.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::checkrig::*;
use crate::shellrig::*;
use crate::table_watch::*;

/// A routine that maps `page` into the bank of `port`, stores `value` at `addr` and maps `home`
/// back, then halts.
fn plant_code(port: u8, page: u8, home: u8, addr: u16, value: u8) -> Vec<u8> {
    let [lo, hi] = addr.to_le_bytes();
    vec![
        0xF3, 0x00, 0x00, 0x00, 0x3E, page, 0xD3, port, 0x3E, value, 0x32, lo, hi, 0x3E, home,
        0xD3, port, 0x76,
    ]
}
/// Where in `plant_code` the store is.
const PLANT_STORE: u16 = 10;

/// A fresh run of the stub, stopped where the window opens, with the routine `code` run there from
/// `at` and the machine's registers put back after it.
fn planted(code: impl FnOnce(u8) -> Vec<u8>, at: u16, from_flash: bool) -> Window {
    let mut run = Run::boot(proofs(), None);
    run.m().press_key(F2);
    run.run_to_on(KERNEL_PAGE, "ck_slow", WAIT);
    let kernel = kernel_range(&run);
    let mut watch = Watcher::start(run.m(), kernel);
    let saved = run.m().regs();
    let code = code(run.m().in_port(7));
    if from_flash {
        run.m()
            .load_flash(KERNEL_PAGE, usize::from(at - 0x4000), &code);
    } else {
        run.m().load_ram(at, &code);
    }
    let _ = run.m().run(at, 10_000);
    run.m().set_regs(&saved);
    let target = run.shell.app.label("kernel_verify");
    watch.until(run.m(), KERNEL_PAGE, target);
    watch.finish(run.m())
}

#[test]
fn the_watch_reports_a_write_planted_from_ram_in_the_window() {
    let code = plant_code(0x05, 0x03, 0x00, 0xC610, 0x55);
    let win = planted(|_| code, 0xA000, false);
    assert_eq!(
        win.foreign,
        [Hit {
            addr: 0xC610,
            value: 0x55,
            pc: 0xA000 + PLANT_STORE,
            by: Writer::Os
        }]
    );
    assert!(win.touched_relied_on());
}

#[test]
fn the_watch_reports_a_write_planted_from_the_kernels_page_outside_the_kernel() {
    let code = plant_code(0x05, 0x03, 0x00, 0xC610, 0x55);
    let run = Run::boot(proofs(), None);
    let at = run.shell.app.label("check_counts");
    assert!(
        usize::from(run.shell.app.label("check_chunks") - at) >= code.len(),
        "the unused routines have room for the plant"
    );
    drop(run);
    let win = planted(|_| code, at, true);
    assert_eq!(
        win.foreign,
        [Hit {
            addr: 0xC610,
            value: 0x55,
            pc: at + PLANT_STORE,
            by: Writer::Job
        }]
    );
}

#[test]
fn the_page_compare_reports_a_write_made_through_another_bank() {
    // The routine stands in flash, since it maps another page over bank B.
    let at = Run::boot(proofs(), None).shell.app.label("check_counts");
    let win = planted(|home| plant_code(0x07, 0x83, home, 0x8610, 0x55), at, true);
    assert_eq!(win.foreign, []);
    assert_eq!(win.unrecorded, [0xC610]);
}
