//! The mask check on the path every key-driven walk takes: the machine stopped at the blit stub with
//! the frame drawn, `ui_dirty` made another mask, and the check run. A frame that sends the wrong rows
//! fails with the mask named, whatever kind of screen it is on.

use crate::app::Built;
use crate::built::with_library;
use crate::checkrig::WAIT;
use crate::frame_rig::{Found, Mask};
use crate::list_rig::Lister;
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_rig::{Walker, lib_of, tap};
use mcui::{Key, State};

/// What the draw of the key left in ui_dirty at the blit stub.
fn drawn_mask(list: &mut Lister) -> u8 {
    let at = list.run.shell.app.label("ui_dirty");
    list.run.shell.app.peek(at, 1)[0]
}

/// Taps `scan`, runs to the blit it draws, asserts the draw left `due` in ui_dirty, makes it `dirty`
/// when given, and runs the check at the stub with `rule` as the mask the screen's rule gives.
fn at_blit(
    list: &mut Lister,
    scan: u8,
    due: u8,
    dirty: Option<u8>,
    rule: Option<Mask>,
) -> Result<(), Found> {
    tap(list, scan);
    list.run.run_to("far_ui_blit", WAIT);
    assert_eq!(drawn_mask(list), due, "the draw's own mask");
    if let Some(dirty) = dirty {
        let at = list.run.shell.app.label("ui_dirty");
        list.run.shell.app.poke(at, &[dirty]);
    }
    if let Some(rule) = rule {
        list.run.shell.expect_mask(rule);
    }
    list.run.shell.try_check_at_blit("a key's frame")
}

fn said(found: Result<(), Found>) -> String {
    found.expect_err("the wrong mask is found").0
}

/// A theorem screen with a cursor that can move left: on the conclusion of an assertion with six or more
/// hypotheses.
fn theorem() -> Walker {
    let built = with_library();
    let (n, _) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    Walker::at(built, None, 0, n)
}

#[test]
fn a_list_frame_or_a_theorem_frame_that_sends_a_mask_other_than_ffh_fails_at_the_blit_check() {
    let mut walker = Walker::on_list(rich(), None, 5);
    let list = &mut walker.list;
    at_blit(list, DOWN, 0xFF, None, None).expect("the list's own frame passes");
    let mut walker = Walker::on_list(rich(), None, 5);
    let list = &mut walker.list;
    let text = said(at_blit(list, DOWN, 0xFF, Some(0x7F), None));
    assert!(text.contains("ui_sent is 7F, not FF"), "{text}");

    let mut walker = theorem();
    let due = left_mask(&mut walker);
    assert_eq!(due, 0x30, "window rows 4 and 5");
    let list = &mut walker.list;
    at_blit(list, LEFT, due, None, Some(Mask::Exact(due))).expect("the theorem's own frame passes");
    let mut walker = theorem();
    let text = said(at_blit(
        &mut walker.list,
        LEFT,
        due,
        Some(0x07),
        Some(Mask::Exact(due)),
    ));
    assert!(text.contains("ui_sent is 07, the rule gives 30"), "{text}");

    let (built, n) = theorem_in_the_list();
    let mut walker = Walker::on_list(built, None, 0);
    walker.goto(n);
    at_blit(&mut walker.list, ENTER, 0xFF, None, None).expect("the first frame is a full one");
    let mut walker = Walker::on_list(built, None, 0);
    walker.goto(n);
    let text = said(at_blit(&mut walker.list, ENTER, 0xFF, Some(0x07), None));
    assert!(text.contains("ui_sent is 07, not FF"), "{text}");
}

fn theorem_in_the_list() -> (&'static Built, usize) {
    let built = with_library();
    let (n, _) = find(&lib_of(built), |f| f.hyps >= 6 && f.rows > 6 && !f.large);
    (built, n)
}

/// The rows the LEFT of `theorem()` sends, from the model: the cursor is on node 0 of the conclusion, the
/// key (which the model takes here) goes to node 0 of the statement before it, the scroll and the folds are kept, and the two statements'
/// first rows are window rows that the markers are on.
fn left_mask(walker: &mut Walker) -> u8 {
    let State::Theorem {
        statement,
        node,
        scroll,
        folded,
        ..
    } = walker.list.ui.state()
    else {
        panic!("the model is on a theorem")
    };
    assert_eq!(
        (node, statement > 0),
        (0, true),
        "node 0 of a later statement"
    );
    let (starts, _) = walker.mirror().starts();
    walker.list.ui.press(Key::Left);
    let State::Theorem {
        statement: s1,
        node: n1,
        scroll: c1,
        folded: f1,
        ..
    } = walker.list.ui.state()
    else {
        panic!("the model is on a theorem")
    };
    assert_eq!(
        (s1, n1, c1, f1),
        (statement - 1, 0, scroll, folded),
        "LEFT is a cursor only move"
    );
    let rows = [starts[statement], starts[s1]].map(|r| {
        assert!(
            (scroll..scroll + 6).contains(&r),
            "a first row in the window"
        );
        1 << (1 + r - scroll)
    });
    rows[0] | rows[1]
}

/// A sections screen with the cursor on title `cursor` and the first title at 0.
fn sections_at(cursor: usize) -> Walker {
    let mut walker = Walker::on_list(rich(), None, 5);
    walker.list.open_sections();
    walker.list.goto_title(cursor);
    assert_eq!(walker.list.sections().top, 0, "the view starts at title 0");
    walker
}

#[test]
fn a_sections_frame_with_the_wrong_rows_or_a_full_mask_where_a_partial_one_is_due_fails_at_the_check()
 {
    let in_view = mask_of(DOWN, (2, 0), (3, 0));
    assert_eq!(in_view, Mask::Exact(0x19), "DOWN from view row 2");
    let scrolled = mask_of(DOWN, (5, 0), (6, 1));
    assert_eq!(scrolled, Mask::Exact(0x7F), "DOWN from the bottom row");
    for (cursor, due, rule, wrongs) in [
        (2, 0x19, in_view, [(0x0F, "0F"), (0xFF, "FF")]),
        (5, 0x7F, scrolled, [(0x3F, "3F"), (0xFF, "FF")]),
    ] {
        let mut walker = sections_at(cursor);
        at_blit(&mut walker.list, DOWN, due, None, Some(rule))
            .unwrap_or_else(|f| panic!("the right mask passes: {}", f.0));
        for (dirty, name) in wrongs {
            let mut walker = sections_at(cursor);
            let text = said(at_blit(
                &mut walker.list,
                DOWN,
                due,
                Some(dirty),
                Some(rule),
            ));
            assert!(
                text.contains(&format!("ui_sent is {name}, the rule gives {due:02X}")),
                "{text}"
            );
        }
    }
}

/// Pokes ui_dirty to `dirty` at the blit stub the machine is stopped at and runs the check there.
fn poked_check(run: &mut crate::checkrig::Run, dirty: Option<u8>) -> Result<(), Found> {
    if let Some(dirty) = dirty {
        let at = run.shell.app.label("ui_dirty");
        run.shell.app.poke(at, &[dirty]);
    }
    run.shell.try_check_at_blit("a checking frame")
}

#[test]
fn the_checking_screens_key_frame_is_held_to_ffh_and_a_declared_idle_frame_only_to_not_0() {
    let mut run = crate::checkrig::Run::boot(crate::checking_frames::proofs(), None);
    run.m().press_key(F2);
    run.run_to("far_ui_blit", WAIT);
    let at = run.shell.app.label("ui_dirty");
    assert_eq!(
        run.shell.app.peek(at, 1)[0],
        0xFF,
        "the push draws every row"
    );
    assert_eq!(
        run.shell.top_kind(),
        KIND_CHECKING,
        "the frame is the checking screen's"
    );
    poked_check(&mut run, None).expect("the key frame as drawn passes");
    let text = said(poked_check(&mut run, Some(0x07)));
    assert!(text.contains("ui_sent is 07, not FF"), "{text}");

    run.m().resume(1);
    run.run_to("app_arm", WAIT);
    run.run_to("far_ui_blit", WAIT);
    run.shell.expect_idle_frame();
    poked_check(&mut run, None).expect("a declared idle frame as drawn passes");
    run.shell.expect_idle_frame();
    poked_check(&mut run, Some(0xC0)).expect("a declared idle frame with rows 6 and 7 passes");
    run.shell.expect_idle_frame();
    run.shell.expect_idle_frame();
    let text = said(poked_check(&mut run, Some(0x40)));
    assert!(
        text.contains("differs from the frame in text row 7"),
        "{text}"
    );
    run.shell.expect_idle_frame();
    let text = said(poked_check(&mut run, Some(0x00)));
    assert!(text.contains("no row"), "{text}");
    let text = said(poked_check(&mut run, Some(0x07)));
    assert!(
        text.contains("ui_sent is 07, not FF"),
        "an undeclared idle frame is held to FFh: {text}"
    );
}
