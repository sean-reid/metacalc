//! Every Try notice that notice_enter builds, drawn through the shell's own enter and draw over a notice frame the test sets
//! to the text's number, against the model's notice for the words the number must give: the refusals of the open, Apply, Use
//! and Undo, including the distinct variable rule, whose second line is longer than the buffer the first build gave it,
//! and the proof too large, whose line is as long as any. The numbers are stated here, so a renumbering of the table or of
//! the shift between the Use and the Apply ranges shows. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::realos::BASE;
use crate::shellrig::*;
use crate::try_screen::*;
use crate::try_views::{views_built, walked};
use crate::ui_support::same_frame;
use mcui::Key;

const DISTINCT: &str = "It breaks a distinct variable rule";
const BIG: &str = "Its proof is too large";

/// The text number, the title and the words of each notice, in the order of screen_try.inc's table. The numbers 11 to 14 are
/// the notices the screen draws itself, which another path builds: 11 and 13 (the library has changed, another theorem) are
/// pinned in try_open.rs by the open_refused tests, 12 (Sixteen proofs are kept) by its limit tests, and 14 (a theorem that
/// failed its check) by try_marks_rig.rs's REFUSED and try_refuse.rs, each against the model's notice.
const NOTICES: [(u8, &str, &str); 20] = [
    (0, "Prove", "an axiom has no proof"),
    (1, "Prove", "its statement is too large"),
    (2, "Prove", "it proves a syntax statement"),
    (3, "Prove", "Not enough memory"),
    (4, "Prove", "the saved proof is damaged"),
    (5, "Apply", "No candidate"),
    (6, "Undo", "Nothing to undo"),
    (7, "Use", "No match"),
    (8, "Use", DISTINCT),
    (9, "Use", BIG),
    (10, "Use", "Refused"),
    (15, "Apply", "No match"),
    (16, "Apply", DISTINCT),
    (17, "Apply", BIG),
    (18, "Apply", "Refused"),
    (19, "Apply", "Not known yet"),
    (20, "Apply", "It has not been checked"),
    (21, "Apply", "It failed its check"),
    (22, "Use", "Too many unknowns are left"),
    (23, "Apply", "Too many unknowns are left"),
];

fn every_notice_is_the_models(real: bool) {
    let built = views_built();
    let n = walked(built)[1].n;
    let mut w = opened(built, real, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(ENTER, Key::Enter), "the Apply notice is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    w.list.run.shell.at_rest();
    let frame = w.list.run.shell.app.label("SCR_STACK") + 16 * (w.list.run.depth() as u16 - 1);
    let mut drawn = Vec::new();
    for (text, title, line) in NOTICES {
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
        drawn.push(app.frame());
    }
    assert_eq!(drawn.len(), NOTICES.len());
    for (i, a) in drawn.iter().enumerate() {
        assert!(
            drawn[..i].iter().all(|b| b != a),
            "notice {} is drawn as an earlier one",
            NOTICES[i].0
        );
    }
}

#[test]
fn notices_text_stub() {
    every_notice_is_the_models(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn notices_text_real() {
    every_notice_is_the_models(true);
}
