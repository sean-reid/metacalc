//! F3, the key with no label, in the Candidates and Hyps views, settled and while the list fills: nothing is drawn, the
//! frame, the scan's block, the variables, the saved log and the screen stack are as they were, and the next key is read.
//! Each body runs on the stub OS and, ignored, on the reference OS.

use crate::shellrig::*;
use crate::theorem_rig::Walker;
use crate::try_cursor::key_while_filling;
use crate::try_interrupt::{block, built, number, until_rows};
use crate::try_pending::{follow_scan, live_frame};
use crate::try_screen::*;
use crate::try_use::{appvar, log_name, same_log};
use crate::try_views::nothing_changes;
use mcui::Key;

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}

/// The list of the Candidates or Hyps view of a two row theorem, settled or with the scan still filling it.
fn on_view(real: bool, n: usize, hyps: bool, filling: bool, what: &str) -> (Walker, (u8, bool)) {
    let mut w = opened(built(), real, n);
    let mut now = (0u8, false);
    assert!(w.key(F4, Key::F4));
    if filling {
        until_rows(&mut w, &mut now, 3);
        if hyps {
            key_while_filling(&mut w, &mut now, F2, Key::F2);
        }
    } else {
        follow_scan(&mut w.list, what);
        if hyps {
            assert!(w.key(F2, Key::F2));
        }
    }
    assert_eq!(live_frame(&mut w)[6], u8::from(hyps), "{what}: the view");
    (w, now)
}

/// The blits one press of `scan` makes while the list fills. The scan draws too, so the count is compared with a press that
/// does nothing.
fn blits_of_a_press(real: bool, n: usize, hyps: bool, scan: u8, key: Key, what: &str) -> u16 {
    let (mut w, mut now) = on_view(real, n, hyps, true, what);
    let blits = w.list.run.blits();
    let (drew, ..) = key_while_filling(&mut w, &mut now, scan, key);
    assert!(!drew, "{what}: the model draws nothing");
    w.list.run.blits() - blits
}

fn the_third_key_does_nothing(real: bool) {
    let n = number("two");
    for hyps in [false, true] {
        for filling in [false, true] {
            let what = format!("hyps {hyps}, filling {filling}");
            let (mut w, mut now) = on_view(real, n, hyps, filling, &what);
            let (depth, log) = (w.list.run.depth(), appvar(&mut w, &log_name(n)));
            let scan = block(&mut w);
            let frame = live_frame(&mut w);
            if filling {
                let idle = blits_of_a_press(real, n, hyps, LETTER, Key::Letter('a'), &what);
                let blits = w.list.run.blits();
                let (drew, ..) = key_while_filling(&mut w, &mut now, F3, Key::F3);
                assert!(!drew, "{what}: the model draws nothing");
                assert_eq!(
                    w.list.run.blits() - blits,
                    idle,
                    "{what}: nothing is drawn that a letter does not draw"
                );
                assert_eq!(block(&mut w).done, 0, "{what}: the scan goes on");
            } else {
                nothing_changes(&mut w, F3, &what);
                assert_eq!(block(&mut w), scan, "{what}: the scan's block");
            }
            assert_eq!(live_frame(&mut w), frame, "{what}: the frame");
            assert_eq!(w.list.run.top_kind(), KIND_TRY, "{what}: the screen");
            assert_eq!(w.list.run.depth(), depth, "{what}: the stack");
            assert_eq!(appvar(&mut w, &log_name(n)), log, "{what}: the saved log");
            same_log(&mut w, n, &what);
            if filling {
                key_while_filling(&mut w, &mut now, F2, Key::F2);
            } else {
                assert!(w.key(F2, Key::F2), "{what}: the next key");
            }
            let view = live_frame(&mut w)[6];
            assert_eq!(view, u8::from(!hyps), "{what}: F2 switches the view");
        }
    }
}

twin!(zoom_stub, zoom_real, the_third_key_does_nothing);
