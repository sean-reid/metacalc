//! Coming back to the My proofs list from a proof opened on it: the cursor and the first row of a list of 9, and the list when
//! the proof was undone to nothing and Try closed it. Each body runs on the stub OS and, ignored, on the reference OS; the
//! frames are the model's and the positions are stated.

use crate::myp_open::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::{chain, header};
use crate::try_pending::{live_frame, undo_settled};
use crate::try_screen::{same_vars, variables};
use crate::try_use::{log_name, number, saved};
use mcui::{Key, State};

/// A proof of `label` with one real step.
fn row(label: &str) -> Var {
    let n = number(label);
    Var(n, saved(&header(), n, 1, &chain(1)), false)
}

fn rows(from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|i| format!("k{i}")).collect()
}

/// The model's cursor, first row, rows listed, count and the name under the cursor, with the app's cursor and first row
/// read from the frame and asserted equal.
#[track_caller]
pub fn place(w: &mut Walker) -> (usize, usize, usize, usize, String) {
    let State::MyProofs {
        cursor,
        top,
        rows,
        count,
        name,
        ..
    } = w.list.ui.state()
    else {
        panic!("not on My proofs: {:?}", w.list.ui.state())
    };
    let live = live_frame(w);
    assert_eq!(
        live[0],
        crate::myp_open::KIND_MYPROOFS,
        "the list is the top screen"
    );
    assert_eq!(
        (usize::from(live[1]), usize::from(live[2])),
        (cursor, top),
        "the app's cursor and first row"
    );
    (cursor, top, rows, count, name.expect("a row"))
}

fn name_of(label: &str) -> String {
    format!("MP{:04X}", number(label))
}

fn the_cursor_and_the_first_row_come_back_after_open_and_clear(real: bool) {
    let labels = rows(8, 16);
    let vars: Vec<Var> = labels.iter().map(|l| row(l)).collect();
    let mut w = on_proofs(real, &vars);
    for _ in 0..8 {
        assert!(w.key(DOWN, Key::Down), "a move");
    }
    let before = place(&mut w);
    assert_eq!(
        before,
        (8, 3, 9, 9, name_of("k16")),
        "the last of 9 rows, the window at the end"
    );
    let vars_before = variables(&mut w);
    open_settled(&mut w, ENTER, Key::Enter, "the last row");
    back(&mut w, "CLEAR");
    assert_eq!(place(&mut w), before, "the same cursor and first row");
    same_vars("after the return", &variables(&mut w), &vars_before);
}

fn undone_to_nothing_and_closed_the_row_is_gone_and_the_cursor_follows_the_models_rule(real: bool) {
    let cases = [
        (0, (0, 0), "first"),
        (4, (4, 0), "middle"),
        (8, (7, 2), "last"),
    ];
    for (at, (cursor, top), what) in cases {
        let mut labels = rows(8, 16);
        let vars: Vec<Var> = labels.iter().map(|l| row(l)).collect();
        let mut w = on_proofs(real, &vars);
        for _ in 0..at {
            assert!(w.key(DOWN, Key::Down), "{what}: a move");
        }
        let gone = labels.remove(at);
        assert_eq!(place(&mut w).4, name_of(&gone), "{what}: the cursor's row");
        let before = variables(&mut w);
        assert!(
            before
                .0
                .iter()
                .any(|v| v.1.iter().rev().eq(log_name(number(&gone)).as_bytes())),
            "{what}: the proof is held"
        );
        open_settled(&mut w, ENTER, Key::Enter, what);
        undo_settled(&mut w, what);
        back(&mut w, what);
        let want = (cursor, top, 8, 8, name_of(&labels[cursor]));
        assert_eq!(place(&mut w), want, "{what}: the list after");
        let after = variables(&mut w);
        assert_eq!(
            after.0.len() + 1,
            before.0.len(),
            "{what}: one variable less"
        );
        let held: Vec<Vec<u8>> = after.0.iter().map(|v| v.1.clone()).collect();
        assert!(
            !held
                .iter()
                .any(|n| n.iter().rev().eq(log_name(number(&gone)).as_bytes())),
            "{what}: the log is gone"
        );
        assert!(
            !held.iter().any(|n| n.iter().rev().eq(b"MCWORK")),
            "{what}: the workspace is gone"
        );
    }
}

#[test]
fn myp_open_return() {
    the_cursor_and_the_first_row_come_back_after_open_and_clear(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_return() {
    the_cursor_and_the_first_row_come_back_after_open_and_clear(true);
}

#[test]
fn myp_open_undone_to_nothing() {
    undone_to_nothing_and_closed_the_row_is_gone_and_the_cursor_follows_the_models_rule(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_open_undone_to_nothing() {
    undone_to_nothing_and_closed_the_row_is_gone_and_the_cursor_follows_the_models_rule(true);
}
