//! The My proofs row with no library installed: ENTER and F1 stay, F2 and F3 open as they do with one.

mod support;

use mcui::Key::*;
use mcui::{State, Ui};
use support::{press, ui};

fn bare() -> Ui {
    Ui::new(Vec::new(), mcui::Statuses::default()).unwrap()
}

#[test]
fn enter_and_f1_on_the_my_proofs_row_leave_the_state_the_frame_and_the_depth() {
    for key in [Enter, F1] {
        let mut ui = bare();
        let (state, frame, depth) = (ui.state(), ui.frame(), ui.depth());
        assert_eq!(state, State::Libraries { cursor: 0, top: 0 });
        ui.press_settled(key);
        assert_eq!(ui.state(), state, "{key:?}");
        assert!(ui.frame() == frame, "{key:?} changed the frame");
        assert_eq!(ui.depth(), depth, "{key:?}");
        assert_eq!(depth, 1);
    }
}

#[test]
fn f2_and_f3_on_the_my_proofs_row_still_open_their_screens() {
    let mut ui = bare();
    ui.press_settled(F2);
    assert_eq!(ui.depth(), 2);
    assert_eq!(
        ui.state(),
        State::Notice {
            title: "Verify".into()
        }
    );
    ui.press_settled(Clear);
    assert_eq!(ui.depth(), 1);
    ui.press_settled(F3);
    assert_eq!(ui.depth(), 2);
    assert!(matches!(ui.state(), State::About));
}

#[test]
fn with_a_library_enter_and_f1_on_the_my_proofs_row_open_the_list() {
    for key in [Enter, F1] {
        let mut ui = ui();
        press(&mut ui, &[Down]);
        let depth = ui.depth();
        ui.press_settled(key);
        assert_eq!(ui.depth(), depth + 1, "{key:?}");
        assert!(matches!(ui.state(), State::MyProofs { .. }), "{key:?}");
    }
}
