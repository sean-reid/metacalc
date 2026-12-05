//! An assertion of 33 essential hypotheses on the Try screen. The model lists it and applies it, leaving 33 goals. The scan
//! asks the engine about each assertion that fits and lists the ones it answers, and the engine refuses more than 32
//! (EG_LIBRARY), so the list the calculator holds has no row for it and the area says "No candidate" where the model lists
//! it; Aply then answers that notice and changes nothing. No assertion of the shipped libraries has more than 32
//! (try_limits.rs).

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_aply::snap;
use crate::try_pending::{drain_scan, live_frame, next_try_blit};
use crate::try_proofs_run::app_rows;
use crate::try_screen::*;
use crate::ui_support::same_frame;
use mcui::{Key, State};
use std::sync::OnceLock;

fn statements() -> String {
    let mut src = String::from("${ ");
    for i in 0..33 {
        src += &format!("m33.{i} $e |- ( ph -> ps ) $.\n");
    }
    src + "m33 $a |- ( ph -> ps ) $. $}\nt33 $p |- ( ch -> ch ) $= wch $.\n"
}

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-over32", &crate::fixture::custom(&statements())))
}

fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

fn settled(real: bool) -> (Walker, usize) {
    let n = number("t33");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    drain_scan(&mut w.list, "the scan ends");
    let rows = w.list.ui.candidates();
    assert_eq!(
        rows,
        vec![("m33".to_string(), 33, None)],
        "the model lists it"
    );
    let lib = lib_of(built());
    assert_eq!(
        app_rows(&mut w, &lib),
        Vec::new(),
        "the engine's list has no row for it"
    );
    (w, n)
}

fn open_goals(w: &Walker) -> usize {
    match w.list.ui.state() {
        State::Proving { open, .. } => open,
        other => panic!("the model is on {other:?}"),
    }
}

fn the_model_applies_it_and_the_screen_has_no_row(real: bool) {
    let (mut w, n) = settled(real);
    assert_eq!(open_goals(&w), 1);
    let was = snap(&mut w, n);
    let frame = live_frame(&mut w);
    w.tap(ENTER);
    let drawn = next_try_blit(&mut w.list);
    w.list.run.run(2_000);
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    same_frame(
        "33 hypotheses",
        &drawn,
        &model::notice("Apply", "No candidate"),
    );
    w.tap(CLEAR);
    next_try_blit(&mut w.list);
    w.list.run.run(2_000);
    assert_eq!(w.list.run.top_kind(), KIND_TRY, "CLEAR draws the screen");
    let now = snap(&mut w, n);
    assert_eq!(now.session, was.session, "the session");
    assert_eq!(now.log, was.log, "the log");
    assert_eq!(live_frame(&mut w), frame, "the frame");
    w.list.ui.set_filling(None);
    w.list.ui.press(Key::Enter);
    assert_eq!(open_goals(&w), 33, "the model leaves 33 goals");
}

#[test]
fn over_32_stub() {
    the_model_applies_it_and_the_screen_has_no_row(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn over_32_real() {
    the_model_applies_it_and_the_screen_has_no_row(true);
}
