//! A proof finished by keys in Try and listed as done, through the shell: Libraries, the stage, the theorem, Try, the keys that
//! finish the proof, CLEAR back to Libraries, My proofs with the row's "done" and the counts, ENTER on the row opens Try on the
//! finished proof, CLEAR leaves the variable as it was, and Undo by one step makes the row show its steps again. Every frame is
//! the model's, driven by the same keys; the saved variable is the one Try wrote. Each body runs on the stub OS and, ignored, on
//! the reference OS.

use crate::myp_count::{libraries_count, title_count};
use crate::myp_open::{KIND_MYPROOFS, back, open_settled, ts_flag};
use crate::myp_open_return::place;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_screen::{opened, same_vars, variables};
use crate::try_use::{FRAME_GOAL, appvar, built, log_name, model_bytes, number, use_hyp};
use mcui::canvas::Call;
use mcui::{Key, State};

/// How the proof is finished.
#[derive(Clone, Copy, Debug)]
enum Finish {
    /// Two Uses close the two goals the apply left: nothing is left to bind.
    Closed,
    /// The last goal is closed by an apply that leaves an unknown, which the finish binds.
    Binds,
}

impl Finish {
    fn theorem(self) -> &'static str {
        match self {
            Finish::Closed => "two",
            Finish::Binds => "nv",
        }
    }

    /// The steps the keys make, and the count that Undo by one step leaves.
    fn steps(self) -> (usize, &'static str) {
        match self {
            Finish::Closed => (3, "2 steps"),
            Finish::Binds => (2, "1 step"),
        }
    }

    #[track_caller]
    fn by_keys(self, w: &mut Walker, n: usize) {
        match self {
            Finish::Closed => {
                crate::try_aply::aply(w, n, "ax-mp");
                assert_eq!(w.frame()[FRAME_GOAL], 2, "the goal the apply leaves first");
                use_hyp(w, 1, ENTER, Key::Enter);
                assert_eq!(w.frame()[FRAME_GOAL], 1, "the goal that is left");
                use_hyp(w, 0, ENTER, Key::Enter);
            }
            Finish::Binds => {
                crate::try_aply::aply(w, n, "rule");
                crate::try_aply::aply(w, n, "ax-id2");
            }
        }
    }
}

/// The text of each row the model draws on My proofs: the label and what stands right of it.
fn rows(w: &Walker) -> Vec<(String, String)> {
    w.list
        .ui
        .frame_calls()
        .1
        .iter()
        .filter_map(|c| match c {
            Call::ListRow { left, right, .. } => Some((left.clone(), right.clone())),
            _ => None,
        })
        .collect()
}

fn the_log(w: &mut Walker, n: usize) -> Vec<u8> {
    appvar(w, &log_name(n)).expect("the log").1
}

#[track_caller]
fn the_row(w: &mut Walker, label: &str, right: &str, what: &str) {
    assert_eq!(
        rows(w),
        [(label.to_string(), right.to_string())],
        "{what}: the row"
    );
    let State::MyProofs { rows, count, .. } = w.list.ui.state() else {
        panic!("{what}: not on My proofs")
    };
    assert_eq!((rows, count), (1, 1), "{what}: one proof listed");
}

fn a_proof_finished_by_keys_is_listed_as_done_and_opens_finished(real: bool) {
    for finish in [Finish::Closed, Finish::Binds] {
        let theorem = finish.theorem();
        let what = format!("{finish:?}");
        let n = number(theorem);
        let label = lib_of(built()).label(n).to_string();
        let mut w = opened(built(), real, n);
        assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}: the theorem");
        let start = variables(&mut w);
        assert!(w.key(F4, Key::F4), "{what}: Try draws");
        finish.by_keys(&mut w, n);
        assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "{what}: finished");
        let finished = w.list.run.frame();
        let live = the_log(&mut w, n);
        assert_eq!(live[11], 0xFE, "{what}: the header says finished");
        let (steps, undone) = finish.steps();
        assert_eq!(live[12] as usize, steps, "{what}: the steps in the header");

        assert!(w.key(CLEAR, Key::Clear), "{what}: the theorem");
        assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}: the theorem");
        let kept = the_log(&mut w, n);
        assert_eq!(kept.len(), 16 + 3 * steps, "{what}: cut to its steps");
        assert_eq!(kept[..], live[..kept.len()], "{what}: what Try wrote");
        assert!(w.key(CLEAR, Key::Clear), "{what}: the stage");
        assert_eq!(w.list.run.top_kind(), KIND_LIST, "{what}: the stage");
        assert!(w.key(CLEAR, Key::Clear), "{what}: Libraries");
        assert_eq!(w.list.run.top_kind(), KIND_LIBRARIES, "{what}: Libraries");
        assert_eq!(libraries_count(&mut w), "1", "{what}: Libraries' count");
        assert!(w.key(DOWN, Key::Down), "{what}: to My proofs");
        assert!(w.key(F1, Key::F1), "{what}: My proofs opens");
        assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS, "{what}: the list");
        assert_eq!(title_count(&mut w), "1/16", "{what}: the title");
        the_row(&mut w, &label, "done", &what);
        let listed = place(&mut w);
        assert_eq!(listed.2, 1, "{what}: one row");

        let held = the_log(&mut w, n);
        assert_eq!(held, kept, "{what}: the list left the log alone");
        assert_eq!(Some(held.clone()), model_bytes(&w), "{what}: the model's");
        let before = variables(&mut w);
        assert_eq!(before.0.len(), start.0.len() + 1, "{what}: one log more");
        assert_eq!(ts_flag(&mut w), 0, "{what}: no session in the list");

        open_settled(&mut w, ENTER, Key::Enter, &what);
        assert_eq!(ts_flag(&mut w), 0xA5, "{what}: the session is open");
        assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "{what}: opened finished");
        assert_eq!(w.list.run.frame(), finished, "{what}: the screen Try left");
        back(&mut w, &what);
        assert_eq!(ts_flag(&mut w), 0, "{what}: the session is closed");
        assert_eq!(place(&mut w), listed, "{what}: the cursor is on the proof");
        assert_eq!(
            the_log(&mut w, n),
            kept,
            "{what}: the variable, byte for byte"
        );
        same_vars(&what, &variables(&mut w), &before);
        the_row(&mut w, &label, "done", &what);

        open_settled(&mut w, ENTER, Key::Enter, &what);
        let drawn = crate::try_pending::undo_settled(&mut w, &what);
        assert!(drawn >= 1, "{what}: Undo drew");
        assert_ne!(w.frame()[FRAME_GOAL], 0xFF, "{what}: a goal is open again");
        back(&mut w, &what);
        assert_eq!(place(&mut w), listed, "{what}: the cursor after Undo");
        the_row(&mut w, &label, undone, &what);
        let after = the_log(&mut w, n);
        assert_eq!(after[12] as usize, steps - 1, "{what}: one step less");
        assert_ne!(after[11], 0xFE, "{what}: no longer finished");
        assert_eq!(Some(after), model_bytes(&w), "{what}: the model's log");
        assert_eq!(title_count(&mut w), "1/16", "{what}: the title after");
    }
}

#[test]
fn myp_finish_listed_done() {
    a_proof_finished_by_keys_is_listed_as_done_and_opens_finished(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_finish_listed_done() {
    a_proof_finished_by_keys_is_listed_as_done_and_opens_finished(true);
}
