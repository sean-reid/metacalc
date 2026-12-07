//! The headline of a finished check: "All checked" when nothing failed and "Check finished" when
//! something did, on the app against the host model, whichever way the screen is reached.

use crate::app::*;
use crate::checking_entries::{host_values, table_of};
use crate::checking_frames::*;
use crate::checkrig::*;
use crate::shellrig::*;
use crate::table;
use mcui::canvas::Call;
use std::sync::OnceLock;

const PROOFS: &str = include_str!("../fm/proofs.mm");

/// The first line the model's checking screen draws.
fn headline(ui: &mcui::Ui) -> String {
    ui.frame_calls()
        .1
        .into_iter()
        .find_map(|call| match call {
            Call::TextCentered { row: 1, text } => Some(text),
            _ => None,
        })
        .expect("the screen has a headline")
}

/// The proofs library without its wrong theorem, as one stage.
fn clean() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let bad = "${\n  bad $p |- ( ph -> ph ) $= f.0 f.1 ax-1 $.\n$}\n";
        assert!(PROOFS.contains(bad));
        let library =
            crate::support::pack_all(&crate::support::parse(&PROOFS.replacen(bad, "", 1)));
        let count = usize::from(table::header_of(&library).1);
        staged("pages-checking-clean", &library, &[count])
    })
}

/// The failing library as two stages, the first ending just after the wrong theorem.
fn two() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let early = proofs_failing_early();
        let library = early.library.clone().unwrap();
        let verdicts = host_verdicts(&library);
        let first = verdicts.iter().position(|&ok| !ok).unwrap();
        staged(
            "pages-checking-headline",
            &library,
            &[first + 2, verdicts.len()],
        )
    })
}

/// A whole check that ends with a failure: the last frame is the model's, and the model says
/// "Check finished".
#[test]
fn a_check_that_ends_with_a_failure_says_check_finished() {
    let built = proofs_failing_early();
    let mut run = Run::boot(built, Some(&empty_table(built)));
    run.m().press_key(F2);
    let (last, values) = loop {
        let (frame, values) = run.next_frame();
        if let Some(values) = values
            && values.iter().all(|&v| v != 0)
        {
            break (frame, values);
        }
    };
    run.m().release_key(F2);
    assert!(values.contains(&2), "the library has a failure");
    let model = checking_model(built, &values, 0);
    assert_eq!(headline(&model), "Check finished");
    shows("the finished frame", &last, &model);
}

/// A check with no failure still ends on "All checked".
#[test]
fn a_check_that_ends_with_no_failure_says_all_checked() {
    let built = clean();
    let verdicts = host_verdicts(built.library.as_ref().unwrap());
    assert!(verdicts.iter().all(|&ok| ok));
    let values = expected_values(built, &verdicts, verdicts.len());
    let mut run = Run::boot(built, Some(&table_of(built, 0, &values)));
    run.m().press_key(F2);
    let (frame, _) = run.next_frame();
    run.m().release_key(F2);
    let model = checking_model(built, &values, 0);
    assert_eq!(headline(&model), "All checked");
    shows("the first frame", &frame, &model);
}

/// The screen opened on a table that already holds a failure and nothing to check.
#[test]
fn the_screen_opened_on_a_table_with_a_failure_says_check_finished() {
    let built = proofs_failing_early();
    let n = host_verdicts(built.library.as_ref().unwrap()).len();
    let values = host_values(built, n);
    assert!(values.contains(&2));
    let mut run = Run::boot(built, Some(&table_of(built, n as u16, &values)));
    run.m().press_key(F2);
    let (first, _) = run.next_frame();
    run.m().release_key(F2);
    let (finished, _) = run.next_frame();
    let model = checking_model(built, &values, 0);
    assert_eq!(headline(&model), "Check finished");
    shows("the first frame", &first, &model);
    shows("the finished frame", &finished, &model);
}

/// The second stage, whose range holds a failure the first stage found, ends on "Check finished"
/// whether it is opened on a table that is whole or run to its end.
#[test]
fn a_later_stage_counts_the_failure_of_an_earlier_one() {
    let built = two();
    let library = built.library.as_ref().unwrap();
    let verdicts = host_verdicts(library);
    let (first_end, n) = (built.stages[0].end, verdicts.len());
    let failing = verdicts.iter().position(|&ok| !ok).unwrap();
    assert!(failing < first_end && first_end < n);
    let part = expected_values(built, &verdicts, first_end);
    let whole = expected_values(built, &verdicts, n);
    let data = table_of(built, first_end as u16, &part);
    let mut run = Run::boot(built, Some(&data));
    run.tap(DOWN);
    run.next_blit();
    run.m().press_key(F2);
    let (last, values) = loop {
        let (frame, values) = run.next_frame();
        if let Some(values) = values
            && values.iter().all(|&v| v != 0)
        {
            break (frame, values);
        }
    };
    run.m().release_key(F2);
    assert_eq!(values, whole);
    let model = checking_model(built, &values, 1);
    assert_eq!(headline(&model), "Check finished");
    shows("the second stage, finished", &last, &model);
    let mut again = Run::boot(built, Some(&table_of(built, n as u16, &whole)));
    again.tap(DOWN);
    again.next_blit();
    again.m().press_key(F2);
    let (frame, _) = again.next_frame();
    again.m().release_key(F2);
    shows("the second stage, opened again", &frame, &model);
}
