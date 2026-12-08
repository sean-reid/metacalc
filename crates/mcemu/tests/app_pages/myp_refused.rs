//! A proof listed on My proofs whose last step's finish the engine refuses: Open shows the notice over Try as the model does,
//! CLEAR closes it, CLEAR again leads back to the list with the cut proof's row and the cursor on the same proof. The saved
//! proofs are the fixture of try_refused.rs, 21 variables of wff, whose last step passes 400 assigns. Each body runs on the stub
//! OS and, ignored, on the reference OS.

use crate::myp_open::{KIND_MYPROOFS, Var, back, on_proofs_in};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_refused::{
    Step, built, closed_and_back, label_of, number_in, the_notice_is, to_notice,
};
use crate::try_use::{appvar, log_name, model_bytes, same_log, saved};
use mcui::{Key, Listed, State};

const KEYS: [(u8, Key); 2] = [(ENTER, Key::Enter), (F1, Key::F1)];

fn header() -> Vec<u8> {
    let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    h
}

/// The saved proof of `theorem` made of `steps`, each a goal and a label, with `goal` in its header.
fn proof(theorem: &str, goal: u8, steps: &[(u8, &str)]) -> Var {
    let n = number_in(built(), theorem);
    let words: Vec<(u8, u16)> = steps
        .iter()
        .map(|&(g, label)| {
            let word = if label == "tc.1" {
                0x4000
            } else {
                number_in(built(), label) as u16
            };
            (0x80 | g, word)
        })
        .collect();
    Var(n, saved(&header(), n, goal, &words), false)
}

fn row_of(w: &Walker, n: usize) -> Listed {
    w.list
        .ui
        .listing()
        .into_iter()
        .find(|r| usize::from(r.number) == n)
        .expect("the model lists the proof")
}

/// The number of the proof under the model's cursor.
fn under_cursor(w: &Walker) -> usize {
    match w.list.ui.state() {
        State::MyProofs { cursor, .. } => usize::from(w.list.ui.listing()[cursor].number),
        other => panic!("not on My proofs: {other:?}"),
    }
}

fn a_listed_proof_whose_finish_is_refused_opens_without_its_last_group(real: bool) {
    for step in [Step::Apply, Step::Use] {
        for goal in [0xFF, 0xFE] {
            for (scan, key) in KEYS {
                let what = format!("{step:?}, goal {goal:02X}, {scan:02X}");
                let n = number_in(built(), step.theorem());
                let full = step.steps().len();
                let refused = proof(step.theorem(), goal, &step.steps());
                let other = match step {
                    Step::Apply => proof("tl", 0xFF, &[(0, "ru")]),
                    Step::Use => proof("tn", 0xFF, &[(0, "ax")]),
                };
                let mut w = on_proofs_in(built(), real, &[refused, other.clone()]);
                let at = w
                    .list
                    .ui
                    .listing()
                    .iter()
                    .position(|r| usize::from(r.number) == n)
                    .expect("the refused proof is listed");
                for _ in 0..at {
                    assert!(w.key(DOWN, Key::Down), "{what}: down");
                }
                assert_eq!(
                    at,
                    usize::from(matches!(step, Step::Use)),
                    "{what}: the refused row is first for Apply and second for Use"
                );
                assert_eq!(under_cursor(&w), n, "{what}: the cursor is on it");
                let row = row_of(&w, n);
                assert_eq!(row.steps, Some(full), "{what}: the list counts every step");
                println!("{what}: the row before: done {}, {full} steps", row.done);

                w.list.run.run(w.gap);
                w.list.run.shell.forget_model();
                w.list.ui.press(key);
                w.list.log.push(key);
                let want = w.list.shown();
                w.tap(scan);
                let phases = to_notice(&mut w.list, &want, &label_of(n), &what, true);
                println!("{what}: frames before the notice {phases:?}");
                assert_eq!(w.list.run.top_kind(), KIND_NOTICE, "{what}: a notice");
                assert_eq!(w.list.run.depth(), w.list.ui.depth(), "{what}: depth");
                the_notice_is(
                    &mut w,
                    step.title(),
                    22 + u8::from(matches!(step, Step::Apply)),
                );
                same_log(&mut w, n, &format!("{what}: under the notice"));
                let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
                assert_eq!(
                    usize::from(log[12]),
                    full - 1,
                    "{what}: the last group is cut"
                );
                let cut_goal = log[11];

                closed_and_back(&mut w, cut_goal, &what, true, false, true, &label_of(n));
                same_log(&mut w, n, &format!("{what}: the notice closed"));
                let kept = model_bytes(&w).expect("the model keeps the cut proof");
                assert_eq!(usize::from(kept[12]), full - 1, "{what}: the model's cut");

                back(&mut w, &what);
                assert_eq!(w.list.run.top_kind(), KIND_MYPROOFS, "{what}: the list");
                let row = row_of(&w, n);
                assert_eq!(
                    (row.steps, row.done),
                    (Some(full - 1), false),
                    "{what}: the row follows the cut log"
                );
                assert_eq!(under_cursor(&w), n, "{what}: the cursor stays");
                let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
                assert_eq!(&log[..kept.len()], &kept[..], "{what}: the log in the list");
                let (_, held) = appvar(&mut w, &log_name(other.0)).expect("the other proof");
                assert_eq!(held, other.1, "{what}: the other proof is untouched");
            }
        }
    }
}

#[test]
fn myp_refused_open() {
    a_listed_proof_whose_finish_is_refused_opens_without_its_last_group(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_refused_open() {
    a_listed_proof_whose_finish_is_refused_opens_without_its_last_group(true);
}
