//! Try's marks where the status table is not simply in RAM: this library's table archived, deleted before Try opens or
//! while it is open, and written by a check run from the Libraries screen. Each body runs on the stub OS and, ignored,
//! on the reference OS, where the archive is made through the memory menu's keys as a user makes it.

use crate::checkrig::{expected_values, host_verdicts, status_of};
use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_aply::{built, number};
use crate::try_marks_rig::*;
use crate::try_marks_table::{CROSS, Case, ROWS, THEOREMS_UNCHECKED, judge};
use crate::try_open::os_run;
use mcui::{Key, Status};

const KEY_2ND: u8 = 0x36;
const KEY_ADD: u8 = 0x0A;
const KEY_ALPHA: u8 = 0x30;
const KEY_ENTER: u8 = 0x09;
const KEY_MODE: u8 = 0x37;

/// Where the table is when Try opens.
#[derive(Clone, Copy, Debug)]
pub enum Kept {
    Ram,
    Archived,
    Deleted,
}

#[derive(Debug, PartialEq)]
pub enum Where {
    Absent,
    Ram,
    Archive,
}

/// Where the OS has MCSTAT.
pub fn where_is(w: &mut Walker) -> Where {
    let f = os_run(w, &["ts_os_find"], VAR, [0x1234, 0x1234, 0]);
    match (f.af & 1, f.bc >> 8) {
        (1, _) => Where::Absent,
        (_, 0) => Where::Ram,
        _ => Where::Archive,
    }
}

fn delete(w: &mut Walker) {
    let f = os_run(w, &["ts_os_find"], VAR, [0x1234, 0x1234, 0]);
    assert_eq!(f.af & 1, 0, "the table is there to delete");
    os_run(w, &["ts_os_delete"], VAR, [f.bc, f.de, f.hl]);
}

fn tap(w: &mut Walker, key: u8, down_us: u32, up_us: u32) {
    let run = &mut w.list.run;
    run.m().press_key(key);
    run.step_us(down_us);
    run.m().release_key(key);
    run.step_us(up_us);
}

/// The app left with CLEAR, the table moved to the archive by the memory menu's keys, the app started again from the
/// APPS menu and waiting at its Libraries screen.
fn archive_through_the_menu(w: &mut Walker) {
    tap(w, crate::shellrig::CLEAR, 150_000, 1_500_000);
    assert_ne!(
        w.list.run.m().in_port(0x06),
        crate::realos::BASE,
        "the app is gone"
    );
    for key in [
        KEY_2ND,
        KEY_ADD,
        crate::realos::KEY_2,
        KEY_ALPHA,
        crate::realos::KEY_APPS,
    ] {
        tap(w, key, 150_000, 600_000);
    }
    tap(w, KEY_ENTER, 150_000, 2_500_000);
    tap(w, KEY_2ND, 150_000, 600_000);
    tap(w, KEY_MODE, 150_000, 1_500_000);
    tap(w, crate::realos::KEY_APPS, 150_000, 600_000);
    let run = &mut w.list.run;
    let blits = run.blits();
    run.m().press_key(crate::realos::KEY_2);
    run.step_us(20_000);
    run.m().release_key(crate::realos::KEY_2);
    let mut waited = 0;
    while run.blits() == blits {
        run.step_us(500);
        waited += 500;
        assert!(waited < 3_000_000, "the app's first frame");
    }
    run.step_us(300_000);
    w.list.log.clear();
    w.list.ui = crate::shellrig::model::ui(built(), &w.list.status);
}

fn archive(real: bool, w: &mut Walker) {
    if real {
        archive_through_the_menu(w);
    } else {
        w.list.run.shell.at_rest();
        w.list.run.m().archive_var(VAR);
    }
}

/// `rig` with the table where `kept` says, asserted before the theorem screen opens.
pub fn rig_kept(real: bool, table: Option<&[u8]>, status: &[Status], kept: Kept) -> Walker {
    let mut w = rig_after(real, table, status, &|w| match kept {
        Kept::Ram => {}
        Kept::Archived => archive(real, w),
        Kept::Deleted => delete(w),
    });
    let want = match (kept, table) {
        (Kept::Archived, Some(_)) => Where::Archive,
        (Kept::Ram, Some(_)) => Where::Ram,
        _ => Where::Absent,
    };
    assert_eq!(where_is(&mut w), want, "{kept:?}: where the table is");
    w
}

/// This library's table, every row checked or with `tid` failed, archived before Try opens: the OS holds it where Try
/// does not read it, so the rows are unchecked, Aply refuses `tid` as unchecked and the saved proof opens.
fn archived(real: bool, failed: &[&str]) {
    let status = statuses(&[], failed);
    judge(
        real,
        &Case {
            name: if failed.is_empty() {
                "archived, all checked"
            } else {
                "archived, tid failed"
            },
            table: Some(own_of(&status)),
            status: Vec::new(),
            row: "tid",
            refusal: Some(UNCHECKED),
            marked: &THEOREMS_UNCHECKED,
            replay: OPENED,
            kept: Kept::Archived,
        },
    );
}

fn archived_all_checked(real: bool) {
    archived(real, &[]);
}

fn archived_tid_failed(real: bool) {
    archived(real, &["tid"]);
}

/// This library's table with `tid` failed, deleted before Try opens.
fn deleted_before(real: bool) {
    let status = statuses(&[], &["tid"]);
    judge(
        real,
        &Case {
            name: "deleted before Try, tid failed",
            table: Some(own_of(&status)),
            status: Vec::new(),
            row: "tid",
            refusal: Some(UNCHECKED),
            marked: &THEOREMS_UNCHECKED,
            replay: OPENED,
            kept: Kept::Deleted,
        },
    );
}

/// This library's table, deleted after Try has drawn its rows and before Aply: the rows are the model's with the table
/// and with none, and Aply refuses `tid` as unchecked.
fn deleted_while_open(real: bool) {
    let status = statuses(&[], &[]);
    let t = own_of(&status);
    let mut w = rig_kept(real, Some(&t), &status, Kept::Ram);
    open_try(&mut w);
    let (marks, rows) = marked(&w);
    assert_eq!((marks, rows), (vec![("tnv".to_string(), CROSS)], ROWS));
    assert_eq!(
        rows_that_differ(&mut w),
        Vec::<String>::new(),
        "with the table"
    );
    delete(&mut w);
    assert_eq!(where_is(&mut w), Where::Absent, "the table is deleted");
    w.list.ui = model_after(&[], &w.list.log);
    let (marks, rows) = marked(&w);
    assert_eq!(
        marks.len(),
        THEOREMS_UNCHECKED.len(),
        "the model marks every theorem"
    );
    assert_eq!(rows, ROWS);
    w.tap(DOWN);
    w.list.ui.press(Key::Down);
    w.tap(UP);
    w.list.ui.press(Key::Up);
    w.list.run.run(300_000);
    let mut faults: Vec<String> = rows_that_differ(&mut w)
        .into_iter()
        .map(|l| format!("the redrawn row `{l}` is not the model's"))
        .collect();
    faults.extend(aply_faults(&mut w, "tid", Some(UNCHECKED)));
    println!("deleted while open: {faults:?}");
    assert!(faults.is_empty(), "deleted while open: {faults:?}");
}

/// The Libraries screen, a check run on the fixture's library from F2 to its end, and Try on `tsym`: the rows are the
/// model's with the verdicts the check wrote, only `tnv`, which the kernel rejects, is marked, and Aply applies `tid`.
fn after_a_check(real: bool) -> Walker {
    let mut list = if real {
        Lister::on_rom_of(built(), 0)
    } else {
        Lister::at_stage(built(), None, 0)
    };
    let n = lib_len();
    assert_eq!(list.run.values(), None, "no table before the check");
    let timing = crate::checking_real::run_stage(&mut list.run, n);
    let want = expected_values(
        built(),
        &host_verdicts(built().library.as_ref().unwrap()),
        n,
    );
    assert_eq!(timing.values, want, "the check wrote the host's verdicts");
    assert!(
        timing.values.contains(&1) && timing.values.contains(&2),
        "both verdicts"
    );
    list.status = status_of(&timing.values);
    list.ui = crate::shellrig::model::ui(built(), &list.status);
    list.tap(CLEAR);
    let libraries = list.run.next_blit();
    crate::ui_support::same_frame("Libraries after the check", &libraries, &list.shown());
    list.run.run(500_000);
    assert!(list.key(ENTER, Key::Enter), "the list opens");
    assert_eq!(list.run.top_kind(), KIND_LIST);
    list.settle();
    let mut w = Walker::new(list, 0, built());
    if real {
        w.gap = 600_000;
    }
    w.mirrored = false;
    model_on(&mut w.list.ui);
    w.goto(number("tsym"));
    w.open();
    w
}

fn checked_then_try(real: bool) {
    let mut w = after_a_check(real);
    open_try(&mut w);
    let (marks, rows) = marked(&w);
    println!("after a check: the model marks {marks:?} of {rows} rows");
    assert_eq!((marks, rows), (vec![("tnv".to_string(), CROSS)], ROWS));
    let mut faults: Vec<String> = rows_that_differ(&mut w)
        .into_iter()
        .map(|l| format!("the row `{l}` is not the model's"))
        .collect();
    faults.extend(aply_faults(&mut w, "tid", None));
    let mut fresh = after_a_check(real);
    faults.extend(replay_faults(&mut fresh, "tid", OPENED));
    assert!(faults.is_empty(), "after a check: {faults:?}");
}

/// After the check run the table holds `tnv` as failed, and the saved proof that applies it is refused.
fn checked_then_failed_replay(real: bool) {
    let mut w = after_a_check(real);
    let held = w.list.run.values().expect("the check wrote the table");
    assert_eq!(held[number("tnv")], 2, "the check wrote tnv as failed");
    let faults = replay_faults(&mut w, "tnv", REFUSED);
    assert!(faults.is_empty(), "after a check: {faults:?}");
}

crate::try_aply::both! {
    archived_stub, archived_real, archived_all_checked;
    archived_failed_stub, archived_failed_real, archived_tid_failed;
    deleted_before_stub, deleted_before_real, deleted_before;
    deleted_open_stub, deleted_open_real, deleted_while_open;
    checked_stub, checked_real, checked_then_try;
    checked_failed_stub, checked_failed_real, checked_then_failed_replay;
}
