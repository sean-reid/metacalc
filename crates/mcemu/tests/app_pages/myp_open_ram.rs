//! Open with too little free RAM for Try, and Open on a proof a session left behind: the memory test fills RAM to a byte
//! either side of what a saved proof needs, and the leftover test starts a second app over the log and workspace a first one
//! left open. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::Built;
use crate::myp_open::*;
use crate::myp_open_return::place;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::{chain, header, plant};
use crate::try_pending::next_try_blit;
use crate::try_screen::{same_vars, variables};
use crate::try_use::{appvar, log_name, number, saved};
use crate::ui_support::same_frame;
use mcui::Key;

/// What ts_open needs free for a saved proof of 19 bytes: the workspace, an entry and the slack, and the log's growth to 304.
const NEEDS: usize = 8550 + (304 - 19);
/// An AppVar's entry and size word.
const OVERHEAD: usize = 15;

/// Makes a filler AppVar so that exactly `want` bytes are free.
fn leave_free(w: &mut Walker, want: usize) {
    let now = variables(w).1 as usize;
    assert!(now > want + OVERHEAD, "{now} bytes free, {want} wanted");
    plant(w, "FILLER", &vec![0xEE; now - want - OVERHEAD]);
    assert_eq!(variables(w).1 as usize, want, "the free RAM asked for");
}

/// The blits after the key until the frame is `want`, the model not having pressed anything.
#[track_caller]
fn until(w: &mut Walker, scan: u8, want: &[u8], what: &str) {
    w.list.run.run(w.gap);
    w.list.run.shell.forget_model();
    w.tap(scan);
    let mut last = Vec::new();
    for _ in 0..200 {
        last = next_try_blit(&mut w.list);
        if last == want {
            break;
        }
    }
    same_frame(what, &last, want);
    w.list.run.run(300_000);
}

fn one() -> Var {
    let n = number("k16");
    Var(n, saved(&header(), n, 1, &chain(1)), false)
}

fn with_too_little_memory_trys_notice_comes_and_the_list_again(real: bool) {
    for free in [NEEDS - 1, NEEDS] {
        let what = format!("{free} bytes free");
        let mut w = on_proofs(real, &[one()]);
        leave_free(&mut w, free);
        let (before, shown) = (variables(&mut w), w.list.shown());
        if free == NEEDS {
            open_settled(&mut w, ENTER, Key::Enter, &what);
            back(&mut w, &what);
            continue;
        }
        until(
            &mut w,
            ENTER,
            &model::notice("Prove", "Not enough memory"),
            &what,
        );
        assert_eq!(w.list.run.depth(), 3, "{what}: the notice over the list");
        until(&mut w, CLEAR, &shown, &what);
        assert_eq!(
            w.list.run.top_kind(),
            crate::myp_open::KIND_MYPROOFS,
            "{what}: the list"
        );
        same_vars(&what, &variables(&mut w), &before);
    }
}

/// The library of the leftover test: the Try tests' statements, a rule, first in the library, that leaves the goal as it is, and an axiom that proves any goal, so that a proof of 96
/// steps replays.
fn long_built() -> &'static Built {
    static BUILT: std::sync::OnceLock<&'static Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| {
        let mut src = String::from("${ idr.1 $e |- ph $. idr $a |- ph $. $}\nanyax $a |- ps $.\n");
        src += &crate::try_use::use_statements();
        crate::built::around("myp-leftover", &crate::fixture::custom(&src))
    })
}

fn long_number(label: &str) -> usize {
    let lib = lib_of(long_built());
    (0..lib.len())
        .find(|&i| lib.label(i) == label)
        .unwrap_or_else(|| panic!("the library has no {label}"))
}

/// A proof of `two` of `steps` steps: applications of `idr`, each making a goal, and for 96 the last closes the goal with
/// `anyax`, since the engine makes no more than 96 goals.
fn long_proof(steps: usize) -> Var {
    let n = long_number("two");
    let (idr, any) = (long_number("idr") as u16, long_number("anyax") as u16);
    let done = steps == 96;
    let list: Vec<(u8, u16)> = (0..steps)
        .map(|i| (0x80 | i as u8, if done && i == 95 { any } else { idr }))
        .collect();
    let mut head = lib_of(long_built()).crc().to_le_bytes().to_vec();
    head.splice(0..0, *b"MCTP\x01");
    let goal = if done { 0xFE } else { steps as u8 };
    Var(n, saved(&head, n, goal, &list), false)
}

/// The log and the workspace of a session that is open on `var`, as an app that is reset leaves them.
fn left_open(real: bool, var: &Var) -> (Vec<u8>, Vec<u8>) {
    let mut w = on_proofs_in(long_built(), real, std::slice::from_ref(var));
    open_settled_in(long_built(), &mut w, ENTER, Key::Enter, "the first app");
    let (_, log) = appvar(&mut w, &log_name(var.0)).expect("the log");
    let (_, work) = appvar(&mut w, "MCWORK").expect("the workspace");
    (log, work)
}

fn a_session_left_open_by_a_reset_lists_by_its_counted_steps_and_opens(real: bool) {
    let n = long_number("two");
    for steps in [1, 96] {
        let what = format!("{steps} steps");
        let var = long_proof(steps);
        let (log, work) = left_open(real, &var);
        assert_eq!(log.len(), 304, "{what}: the log as the open made it");
        assert_eq!(
            log[..var.1.len()],
            var.1[..],
            "{what}: its steps are the proof's"
        );
        let leftover = Var(n, log, false);
        let mut w = on_proofs_with(
            long_built(),
            real,
            std::slice::from_ref(&leftover),
            &[("MCWORK", work)],
        );
        let rows = w.list.ui.listing();
        assert_eq!(rows.len(), 1, "{what}");
        assert_eq!(rows[0].steps, Some(steps), "{what}: the counted steps");
        let held = variables(&mut w);
        assert!(
            held.0.iter().any(|v| v.1.iter().rev().eq(b"MCWORK")),
            "{what}: the workspace is there"
        );
        assert_eq!(place(&mut w).2, 1, "{what}: one row");
        open_settled_in(long_built(), &mut w, ENTER, Key::Enter, &what);
        back(&mut w, &what);
        let after = variables(&mut w);
        let log = after
            .0
            .iter()
            .find(|v| v.1.iter().rev().eq(log_name(n).as_bytes()))
            .expect("the log");
        assert_eq!(log.2.len(), 16 + 3 * steps, "{what}: cut to its steps");
        assert_eq!(log.2[..var.1.len()], var.1[..], "{what}: the proof");
        assert!(
            !after.0.iter().any(|v| v.1.iter().rev().eq(b"MCWORK")),
            "{what}: no workspace"
        );
    }
}

#[test]
fn myp_open_memory() {
    with_too_little_memory_trys_notice_comes_and_the_list_again(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_memory() {
    with_too_little_memory_trys_notice_comes_and_the_list_again(true);
}

#[test]
fn myp_open_leftover() {
    a_session_left_open_by_a_reset_lists_by_its_counted_steps_and_opens(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_leftover() {
    a_session_left_open_by_a_reset_lists_by_its_counted_steps_and_opens(true);
}
