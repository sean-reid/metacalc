//! The two Try notices no fixture reaches by keys, drawn through the shell's own enter and draw over a notice frame the
//! test sets to the text's number, against the model's notice for the same words: the distinct variable rule, whose
//! second line is longer than the buffer the first build gave it, and the proof too large, whose line is as long as
//! any. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::try_screen::*;
use crate::try_views::{views_built, walked};
use crate::ui_support::same_frame;
use mcui::Key;

const TYT_DISTINCT: u8 = 10;
const TYT_BIG: u8 = 11;

fn the_distinct_and_too_large_notices_are_the_models(real: bool) {
    let built = views_built();
    let n = walked(built)[1].n;
    let mut w = opened(built, real, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(ENTER, Key::Enter), "the Apply notice is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    w.list.run.shell.at_rest();
    let frame = w.list.run.shell.app.label("SCR_STACK") + 16 * (w.list.run.depth() as u16 - 1);
    for (text, title, line) in [
        (TYT_DISTINCT, "Use", "It breaks a distinct variable rule"),
        (TYT_BIG, "Use", "Its proof is too large"),
    ] {
        let want = model::notice(title, line);
        let app = &mut w.list.run.shell.app;
        app.poke(frame + 2, &[text]);
        let enter = app.label("notice_enter");
        let hl = In {
            hl: frame,
            ..In::default()
        };
        assert_eq!(app.call(BASE, enter, hl).status(), 0);
        let draw = app.label("scr_draw");
        app.call(BASE, draw, In::default());
        same_frame(line, &app.frame(), &want);
    }
}

#[test]
fn notices_text_stub() {
    the_distinct_and_too_large_notices_are_the_models(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn notices_text_real() {
    the_distinct_and_too_large_notices_are_the_models(true);
}
