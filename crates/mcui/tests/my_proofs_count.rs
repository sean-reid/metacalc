//! The count stops at 255: the title of the list, the Libraries row, and the limit of 16 for a new proof.

mod support;

use mcui::Key::*;
use mcui::canvas::Call;
use mcui::{State, Ui};
use support::kit::{notice, says};
use support::mine::theorems;
use support::{open, press, ui_over};

const FULL: &str = "Sixteen proofs are kept, delete one to start another";

/// A library of 3 theorems with `n` variables named for proofs held, none of them a proof.
fn holding(n: usize) -> Ui {
    let mut ui = ui_over(theorems(3), &[], &[]);
    for i in 0..n {
        ui.plant_proof(0xf000 + i as u16, vec![0], false);
    }
    ui
}

fn libraries_row(ui: &Ui) -> String {
    ui.frame_calls()
        .1
        .into_iter()
        .find_map(|call| match call {
            Call::ListRow { left, right, .. } if left == "My proofs" => Some(right),
            _ => None,
        })
        .expect("the My proofs row is drawn")
}

#[test]
fn the_count_stops_at_255_in_the_title_the_libraries_row_and_the_refusal_to_start_another() {
    for (held, shown) in [(15, 15), (16, 16), (255, 255), (256, 255), (257, 255)] {
        let mut ui = holding(held);
        assert_eq!(ui.variables().len(), held, "{held}: planted");
        assert_eq!(libraries_row(&ui), shown.to_string(), "{held}: Libraries");
        press(&mut ui, &[Down, Enter]);
        match ui.state() {
            State::MyProofs { rows, count, .. } => {
                assert_eq!((rows, count), (held.min(32), shown), "{held}: the list");
            }
            other => panic!("{held}: not My proofs: {other:?}"),
        }
        let frame = ui.frame();
        let title = format!("{shown}/16");
        assert!(support::title_is(&frame, "My proofs", &title), "{held}");
        while ui.depth() > 1 {
            ui.press_settled(Clear);
        }
        press(&mut ui, &[Up]);
        open(&mut ui, "tp1");
        ui.press_settled(F4);
        if held >= 16 {
            assert_eq!(notice(&ui), "Prove", "{held}");
            assert!(says(&ui.frame(), FULL), "{held}: sixteen proofs");
        } else {
            assert!(
                !matches!(ui.state(), State::Notice { .. }),
                "{held}: begins"
            );
        }
    }
}
