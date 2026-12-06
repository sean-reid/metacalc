//! The host model driven by a parsed script: the frame it draws for each shot, which a run of the
//! app on the stub OS has to equal.

use crate::built::Built;
use crate::pic::{HEIGHT, WIDTH};
use crate::realos::{calculator_model, libraries_ui};
use mcemu::drive::{
    CLEAR, DOWN, ENTER, F1, F2, F3, F4, F5, LEFT, LETTER, ONE, RIGHT, UP,
};
use mcemu::script::{Line, Step};
use mcui::{CheckStep, Key, State, Ui};

/// The scancodes of the keys that carry a letter the sample types, and the alpha key.
const SQUARE: u8 = 0x2D;
const ALPHA: u8 = 0x30;

/// The model's key for `scan`: the app's key wait gives a key that carries a letter plain and the
/// list lowercases it, and after ALPHA the 1 key gives its digit.
fn model_key(name: &str, scan: u8, alpha: bool) -> Key {
    match (scan, alpha) {
        (F1, _) => Key::F1,
        (F2, _) => Key::F2,
        (F3, _) => Key::F3,
        (F4, _) => Key::F4,
        (F5, _) => Key::F5,
        (ENTER, _) => Key::Enter,
        (CLEAR, _) => Key::Clear,
        (DOWN, _) => Key::Down,
        (UP, _) => Key::Up,
        (LEFT, _) => Key::Left,
        (RIGHT, _) => Key::Right,
        (LETTER, false) => Key::Letter('a'),
        (SQUARE, false) => Key::Letter('i'),
        (ONE, true) => Key::Letter('1'),
        _ => panic!("the model has no key for {name} (alpha {alpha})"),
    }
}

pub struct Model {
    pub ui: Ui,
    alpha: bool,
    checked: bool,
}

/// A frame as lit pixels, row by row.
pub fn lit(ui: &Ui) -> Vec<bool> {
    let bitmap = ui.frame();
    (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .map(|(x, y)| bitmap.get(x, y))
        .collect()
}

impl Model {
    /// The model on the Libraries screen of `built`, with the proving screen as the calculator draws it
    /// and marks on the rows, as the rigs have it once a status table is planted.
    pub fn new(built: &Built) -> Model {
        let mut ui = libraries_ui(built.shown().as_ref());
        calculator_model(&mut ui);
        ui.set_marks(true);
        Model {
            ui,
            alpha: false,
            checked: false,
        }
    }

    pub fn press(&mut self, name: &str, scan: u8) {
        if scan == ALPHA {
            self.alpha = true;
            return;
        }
        self.ui.press(model_key(name, scan, self.alpha));
        self.alpha = false;
    }

    /// The model once nothing is pending: a checking screen has run its whole stage, a Try screen has
    /// found every candidate and every other screen has done the work its idle step does.
    pub fn settle(&mut self) {
        if !matches!(self.ui.state(), State::Checking { .. }) {
            self.checked = false;
        } else if !self.checked {
            self.checked = true;
            assert!(self.ui.begin_reading(), "the model began reading");
            while self.ui.read_chunk() {}
            let mut steps = 0;
            while matches!(
                self.ui.step_check(),
                CheckStep::Checked | CheckStep::Failed
            ) {
                steps += 1;
            }
            assert!(steps > 0, "the stage had assertions to check");
        }
        while self.ui.idle() {}
        self.ui.set_filling(None);
    }

    /// The frame of a Try screen that has built its view and drawn the first `rows` candidates, the
    /// title showing the busy mark; the screen is as it was after.
    pub fn filling(&mut self, rows: usize) -> Vec<bool> {
        while self.ui.idle() {}
        self.ui.set_filling(Some(rows));
        self.ui.set_filling_mark(true);
        let frame = lit(&self.ui);
        self.ui.set_filling(None);
        frame
    }
}

/// The frame of every shot of `lines`, by name, in order, with the model pressing what the script
/// presses. A shot taken after some idle steps is the model's Try screen with `filling` candidates
/// drawn.
pub fn frames(built: &Built, lines: &[Line], filling: usize) -> Vec<(String, Vec<bool>)> {
    let mut model = Model::new(built);
    let mut shots = Vec::new();
    for line in lines {
        match &line.step {
            Step::Limit(_) => {}
            Step::Key(key, n) => {
                for _ in 0..*n {
                    model.settle();
                    model.press(key.name, key.scan);
                }
            }
            Step::Shot { name, after } => {
                let frame = match after {
                    None => {
                        model.settle();
                        lit(&model.ui)
                    }
                    Some(_) => model.filling(filling),
                };
                shots.push((name.clone(), frame));
            }
        }
    }
    shots
}
