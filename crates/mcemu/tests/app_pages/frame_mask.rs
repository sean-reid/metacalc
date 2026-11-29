//! The mask check on the path every key-driven walk takes: the machine stopped at the blit stub with
//! the frame drawn, `ui_dirty` made another mask, and the check run. A frame that sends the wrong rows
//! fails with the mask named, whatever kind of screen it is on.

use crate::built::with_library;
use crate::checkrig::WAIT;
use crate::frame_rig::{Found, Mask};
use crate::list_rig::Lister;
use crate::sections_rig::*;
use crate::shellrig::*;
use crate::theorem_frames::find;
use crate::theorem_rig::{Walker, lib_of, tap};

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
    let list = &mut walker.list;
    at_blit(list, LEFT, 0xFF, None, None).expect("the theorem's own frame passes");
    let text = said(at_blit(&mut theorem().list, LEFT, 0xFF, Some(0x07), None));
    assert!(text.contains("ui_sent is 07, not FF"), "{text}");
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
