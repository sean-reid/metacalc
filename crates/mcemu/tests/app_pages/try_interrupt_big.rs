//! A goal past 192 bytes on the Try screen: the goal is the ellipsis row, the list area is blank on the calculator and in the
//! model, which makes no list for such a goal, and the Hyps view, Aply, Use, Undo and CLEAR work (try_goals.rs has the chain
//! that makes one). Each body runs on the stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_goals::*;
use crate::try_pending::{done_byte, live_frame, settled_phases_of};
use crate::ui_support::same_frame;
use mcui::Key;

/// The list area of a frame: the rows under the goal's rows and "hyps: N" to the keys.
fn list_area(frame: &[u8], rows: usize) -> &[u8] {
    &frame[12 * 8 * (2 + rows)..12 * 56]
}

/// `hy` has a hypothesis and a goal of 1 byte: 12 steps of `r9` and 4 of `r6` make 193, 3 of `r6` make 190.
fn the_list_of_a_goal_past_192_bytes_is_blank_and_every_key_works(real: bool) {
    let chain = steps(&[("r9", 12), ("r6", 4)]);
    let (mut w, s) = opened_with(real, "hy", &chain);
    assert_eq!((s.bytes, s.tlen), (193, 0), "{s:?}");
    assert_eq!(done_byte(&mut w.list), 2, "the goal is never scanned");
    w.list.ui.set_filling(None);
    let (got, want) = (w.list.run.frame(), w.list.shown());
    same_frame("the settled frame, nothing blanked", &got, &want);
    let rows = usize::from(live_frame(&mut w)[9]);
    assert!(
        list_area(&got, rows).iter().all(|&b| b == 0),
        "the calculator draws nothing in the list area"
    );
    assert!(
        list_area(&want, rows).iter().all(|&b| b == 0),
        "the model draws nothing there either"
    );
    assert!(w.list.ui.candidates().is_empty(), "the model holds no list");
    assert!(w.key(F2, Key::F2), "the Hyps view");
    assert_eq!(live_frame(&mut w)[6], 1);
    assert!(w.key(F2, Key::F2), "back to Candidates");
    assert!(w.key(ENTER, Key::Enter), "Aply has no row: its notice");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    assert!(w.key(CLEAR, Key::Clear));
    assert!(w.key(F2, Key::F2));
    assert!(w.key(ENTER, Key::Enter), "Use: the model's notice");
    assert_eq!(
        w.list.run.top_kind(),
        KIND_NOTICE,
        "Use on the hypothesis of a goal past 192 bytes shows the model's notice"
    );
    assert!(w.key(CLEAR, Key::Clear));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let after = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    let (frames, _) = settled_phases_of(&mut w, &after, "Undo", &|k| lib.label(k).to_string());
    assert!(!frames.is_empty());
    assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
}

#[test]
fn big_goal_stub() {
    the_list_of_a_goal_past_192_bytes_is_blank_and_every_key_works(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn big_goal_real() {
    the_list_of_a_goal_past_192_bytes_is_blank_and_every_key_works(true);
}
