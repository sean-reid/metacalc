//! A replay that fails after an Undo: the log has no saved length (it is cut and kept), so the failure closes the session
//! and leaves the log at the length its own header counts, with the notice the model has for a damaged proof. A log the
//! model writes cannot do this, since its steps replayed once already; the test breaks a step of the log in memory after
//! the open has settled. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::PHASE;
use crate::try_screen::*;
use crate::try_use::*;
use crate::ui_support::same_frame;

/// The OS holds a name last character first.
fn named(v: &(u8, Vec<u8>, Vec<u8>), name: &str) -> bool {
    v.1.iter().rev().eq(name.as_bytes())
}

fn without(vars: &Vars, names: &[&str]) -> Vec<(u8, Vec<u8>, Vec<u8>)> {
    vars.0
        .iter()
        .filter(|v| !names.iter().any(|n| named(v, n)))
        .cloned()
        .collect()
}

fn a_replay_that_fails_after_undo_closes_the_session_and_keeps_what_the_header_counts(real: bool) {
    let ax_mp = number("ax-mp") as u16;
    let (mut w, n, bytes) = kept(real, "two", 1, &[(0x80, ax_mp), (0x82, 0x4001)]);
    try_settled(&mut w, "the open");
    let name = log_name(n);
    let (log, _) = appvar(&mut w, &name).expect("the log");
    w.list
        .run
        .shell
        .app
        .poke(log + 2 + 16 + 1, &0x4005u16.to_le_bytes());
    let before = variables(&mut w);
    assert!(
        before.0.iter().any(|v| named(v, "MCWORK")),
        "the session is open"
    );
    w.tap(F4);
    let want = model::notice("Prove", "the saved proof is damaged");
    let mut frames = Vec::new();
    for _ in 0..200 {
        let frame = crate::try_pending::next_try_blit(&mut w.list);
        let done = frame == want;
        frames.push(frame);
        if done {
            break;
        }
    }
    assert!(frames.len() > 1, "the pending frame comes first");
    same_frame("the damaged notice", frames.last().unwrap(), &want);
    w.list.run.run(300_000);
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    assert_eq!(w.frame()[PHASE], 4, "the screen's own notice");
    let after = variables(&mut w);
    assert!(
        after.0.iter().all(|v| !named(v, "MCWORK")),
        "the workspace is gone"
    );
    assert_eq!(
        without(&after, &[&name]),
        without(&before, &["MCWORK", &name]),
        "nothing else changed"
    );
    let (_, kept) = appvar(&mut w, &name).expect("the log is kept");
    assert_eq!(kept.len(), 16 + 3, "the header counts one step");
    assert_eq!(kept[12..14], [1, 0], "the step the Undo left");
    assert_eq!(
        kept[..11],
        bytes[..11],
        "the magic, the checksum and the theorem"
    );
    assert_eq!(
        kept[16..19],
        [0x80, 0x05, 0x40],
        "the broken step as it was"
    );
    w.tap(CLEAR);
    w.list.run.run(600_000);
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "CLEAR goes back");
    assert_eq!(variables(&mut w), after, "and changes nothing");
}

#[test]
fn undo_bad_stub() {
    a_replay_that_fails_after_undo_closes_the_session_and_keeps_what_the_header_counts(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn undo_bad_real() {
    a_replay_that_fails_after_undo_closes_the_session_and_keeps_what_the_header_counts(true);
}
