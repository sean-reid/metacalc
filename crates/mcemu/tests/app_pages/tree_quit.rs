//! The Tree view left by 2nd+QUIT and by 2nd+OFF, with the rows all drawn, some still to draw, or the list filling under the
//! view. The keys go through the OS's own key wait; 2nd leaves the work waiting, as in tree_wake.rs. QUIT runs on the stub OS
//! and, ignored, on the reference OS; the stub OS has no 2nd+OFF, so that runs on the reference OS only.

use crate::frame_rig::set_forced_draw;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_arrows::open_partway;
use crate::tree_keys::scanning_tree;
use crate::tree_rig::*;
use crate::tree_wake::{asleep, pending};
use crate::try_tree::both;
use crate::try_tree_go::seven_rows;
use crate::try_use::{appvar, log_name, model_bytes, same_log};
use mcemu::Machine;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leave {
    Quit,
    Off,
}

const STATES: [&str; 3] = ["settled", "rows waiting", "list filling"];

/// The Tree view of `state` for the app and the model, and the number of the theorem it belongs to.
fn view_up(real: bool, state: &str, what: &str) -> (Walker, usize) {
    match state {
        "list filling" => {
            let (w, n, _) = scanning_tree(real, 1);
            (w, n)
        }
        _ => {
            let (mut w, n) = seven_rows(real);
            if state == "settled" {
                open_tree(&mut w, what);
            } else {
                open_partway(&mut w, what, 2);
            }
            (w, n)
        }
    }
}

/// 2nd, which leaves the work where it is, and then the key that leaves: MODE for QUIT, ON for OFF. With `work` the rows or the
/// scan are still pending when the second key goes in. After 2nd+OFF the calculator is asleep and ON wakes it to the home
/// screen.
#[track_caller]
pub fn leave_keys(w: &mut Walker, real: bool, how: Leave, work: bool, what: &str) {
    let run = &mut w.list.run;
    if real {
        run.press_us(SECOND, 150_000);
        run.step_us(1_500_000);
    } else {
        run.m().press_key(SECOND);
        run.run(200_000);
        run.m().release_key(SECOND);
        run.run(300_000);
    }
    let (bits, scanning) = pending(w);
    let waits = bits != 0 || scanning.is_some_and(|s| !s.1);
    assert_eq!(waits, work, "{what}: work pending behind 2nd");
    let run = &mut w.list.run;
    match (how, real) {
        (Leave::Quit, true) => {
            run.press_us(MODE, 150_000);
            run.step_us(1_500_000);
        }
        (Leave::Quit, false) => {
            run.m().press_key(MODE);
            assert_eq!(
                run.m().run_app(3_000_000).stop,
                mcemu::Stop::Exited,
                "{what}: the app left"
            );
        }
        (Leave::Off, true) => {
            run.m().press_key(Machine::KEY_ON);
            run.step_us(300_000);
            run.m().release_key(Machine::KEY_ON);
            run.step_us(2_000_000);
            assert!(asleep(w), "{what}: 2nd+OFF powered down");
            let run = &mut w.list.run;
            run.press_us(Machine::KEY_ON, 150_000);
            run.step_us(3_000_000);
            assert!(!asleep(w), "{what}: ON woke the OS");
        }
        (Leave::Off, false) => unreachable!("the stub OS has no 2nd+OFF"),
    }
}

/// 2nd+QUIT or 2nd+OFF with the Tree view up: the workspace is gone and the log is cut to the model's saved proof.
fn leaving_with_the_view_up(real: bool, how: Leave) {
    let _plain = set_forced_draw(false);
    for state in STATES {
        let what = format!("{how:?}, {state}");
        let (mut w, n) = view_up(real, state, &what);
        same_log(&mut w, n, &what);
        let want = model_bytes(&w).expect("the model keeps the proof");
        assert!(
            appvar(&mut w, "MCWORK").is_some(),
            "{what}: the workspace is there"
        );
        leave_keys(&mut w, real, how, state != "settled", &what);
        assert!(
            appvar(&mut w, "MCWORK").is_none(),
            "{what}: the workspace is gone"
        );
        let (_, log) = appvar(&mut w, &log_name(n)).expect("the log stays");
        assert_eq!(
            log, want,
            "{what}: the log is cut to the model's saved proof"
        );
    }
}

fn quit(real: bool) {
    leaving_with_the_view_up(real, Leave::Quit);
}

fn off(real: bool) {
    leaving_with_the_view_up(real, Leave::Off);
}

both!(quit_stub, quit_real, quit);

#[test]
#[ignore = "needs the reference ROM image"]
fn off_real() {
    off(true);
}
