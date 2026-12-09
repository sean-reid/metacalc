//! Keys in a pending finish do nothing but CLEAR. Each key is run to the return of its routine, try_key_far, and the frame,
//! the blit count, the whole workspace and the saved log are what they were when the key reached scr_key. Each body runs on
//! the stub OS and, ignored, on the reference OS.

use crate::handled::{Handled, run_counting};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_finish::FINISHING;
use crate::try_pending::*;
use crate::try_refused::{Step, before_the_last_in, label_in};
use crate::try_scan_cost::through_call;
use crate::try_slow::{built, idle_call, log_of, start_finish};
use crate::try_use::{appvar_in, ram_pages};
use mcui::Key;

pub const KEYS: [(u8, Key); 10] = [
    (ENTER, Key::Enter),
    (F1, Key::F1),
    (F2, Key::F2),
    (F3, Key::F3),
    (F4, Key::F4),
    (F5, Key::F5),
    (UP, Key::Up),
    (DOWN, Key::Down),
    (LEFT, Key::Left),
    (RIGHT, Key::Right),
];

/// What a key must leave alone.
#[derive(Debug, PartialEq)]
struct Held {
    frame: Vec<u8>,
    blits: u16,
    work: Vec<u8>,
    log: Vec<u8>,
}

fn held(w: &mut Walker, n: usize) -> Held {
    let list = &mut w.list;
    Held {
        frame: live_frame_of(list),
        blits: list.run.blits(),
        work: appvar_in(list, "MCWORK").expect("the workspace").1,
        log: appvar_in(list, &crate::try_use::log_name(n))
            .expect("the log")
            .1,
    }
}

/// Taps every key of `KEYS` while the finish of theorem `n` is pending, each run to the return of try_key_far. Returns how
/// many it pressed before the finish ended.
#[track_caller]
pub fn keys_change_nothing(w: &mut Walker, n: usize, name: &str) -> usize {
    let mut pressed = 0;
    for &(scan, key) in &KEYS {
        if live_frame_of(&mut w.list)[PHASE] != FINISHING {
            break;
        }
        let list = &mut w.list;
        let scans = list.run.scr_keys();
        let entered = tap_counting(list, scan);
        assert_eq!(list.run.scr_keys(), scans + 1, "{key:?} reached scr_key");
        let before = held(w, n);
        assert_eq!(
            before.frame[PHASE], FINISHING,
            "{name}: {key:?} met the pending frame"
        );
        let list = &mut w.list;
        let far = list.run.shell.app.label("try_key_far");
        let mut handled: Handled = entered.handled;
        assert!(
            run_counting(list.run.m(), far, 20_000_000, &mut handled),
            "{name}: {key:?} reached try_key_far"
        );
        let sp = list.run.m().regs().sp;
        let back = ram_pages(list.run.m(), sp, 2);
        assert!(
            through_call(
                list.run.m(),
                u16::from_le_bytes([back[0], back[1]]),
                &mut handled
            ),
            "{name}: {key:?}: try_key_far returned"
        );
        assert_eq!(held(w, n), before, "{name}: {key:?} changes nothing");
        pressed += 1;
    }
    println!("{name}: {pressed} keys pressed while the finish ran");
    pressed
}

fn only_clear_acts_while_the_slow_finish_runs(real: bool, step: Step) {
    let (mut w, n) = before_the_last_in(built(), real, step);
    let label = label_in(built(), n);
    let want = start_finish(&mut w, &label);
    idle_call(&mut w);
    let held_log = log_of(&mut w, n);
    assert_eq!(held_log[11], 0xFF, "the header says unfinished");
    let pressed = keys_change_nothing(&mut w, n, &format!("{step:?}"));
    assert!(
        pressed >= 5,
        "{step:?}: the finish outlasted only {pressed} keys"
    );
    assert_eq!(log_of(&mut w, n)[..16], held_log[..16], "the header");
    crate::try_finish::to_settled(&mut w.list, &want, &label, &format!("{step:?}"));
    crate::try_use::same_log(&mut w, n, "the finish ended");
    assert!(w.key(CLEAR, Key::Clear));
}

#[test]
fn keys_apply_stub() {
    only_clear_acts_while_the_slow_finish_runs(false, Step::Apply);
}

#[test]
fn keys_use_stub() {
    only_clear_acts_while_the_slow_finish_runs(false, Step::Use);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn keys_apply_real() {
    only_clear_acts_while_the_slow_finish_runs(true, Step::Apply);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn keys_use_real() {
    only_clear_acts_while_the_slow_finish_runs(true, Step::Use);
}
