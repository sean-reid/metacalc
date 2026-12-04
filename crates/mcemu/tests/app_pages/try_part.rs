//! What the blit of a move in the proving screen's Hyps or Candidates view must send, from the rules of the partial
//! draw (app/src/screen_try_part.inc): a move inside the page the old and the new cursor's rows, a move that
//! changes the first row shown the list's rows, 2 plus the goal's rows to 6.

use crate::frame_rig::Mask;
use crate::list_rig::Lister;
use crate::shellrig::*;
use mcui::{State, View};

/// The view's place in the app's frame before a key: the view (0 Candidates, 1 Hyps), the cursor, the first shown and
/// the goal's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub view: u8,
    pub at: usize,
    pub top: usize,
    pub rows: usize,
}

impl Place {
    /// Hypotheses the page shows.
    pub fn page(&self) -> usize {
        5 - self.rows
    }

    /// The text row of hypothesis `i` when `top` is the first shown.
    pub fn row_of(&self, i: usize, top: usize) -> usize {
        self.rows + 2 + i - top
    }

    /// The model's first shown after the cursor moves to `at`: the page scrolls just far enough.
    pub fn top_for(&self, at: usize) -> usize {
        if at < self.top {
            at
        } else if at >= self.top + self.page() {
            at + 1 - self.page()
        } else {
            self.top
        }
    }
}

/// The place from the frame of the top screen, when it is the settled proving screen with a goal on it.
pub fn place(list: &mut Lister) -> Option<Place> {
    let frame = list.run.frames().pop()?;
    (frame[0] == super::try_screen::KIND_TRY && frame[4] == 1 && frame[5] != 0xFF).then(|| {
        let from = if frame[6] == 1 { 7 } else { 12 };
        Place {
            view: frame[6],
            at: usize::from(frame[from]),
            top: usize::from(frame[from + 1]),
            rows: usize::from(frame[9]),
        }
    })
}

/// The rows of the list: from 2 plus the goal's rows to 6.
pub fn list_rows(rows: usize) -> u8 {
    (rows + 2..=6).fold(0, |m, r| m | 1 << r)
}

/// The mask the blit of the key must send, given where the app was and the model after the key. It is None
/// when the key is not an arrow in the Hyps view or moved nothing.
pub fn mask(before: Option<Place>, scan: u8, after: &State) -> Option<Mask> {
    let before = before?;
    if ![UP, DOWN, LEFT, RIGHT].contains(&scan) {
        return None;
    }
    let State::Proving { view, selected, .. } = after else {
        return None;
    };
    if *view != [View::Candidates, View::Hyps][usize::from(before.view)] {
        return None;
    }
    if *selected == before.at {
        return None;
    }
    let top = before.top_for(*selected);
    Some(Mask::Exact(if top == before.top {
        1 << before.row_of(before.at, top) | 1 << before.row_of(*selected, top)
    } else {
        list_rows(before.rows)
    }))
}

/// What a move does to the list, from the header's rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Move {
    /// The first shown stays: the two cursor rows change.
    Inside,
    /// The first shown moves by `rows`, fewer than a page: the rows shift and `rows` are drawn.
    Scroll { rows: usize, down: bool },
    /// The first shown moves by a page or more: the list is drawn again.
    List,
}

/// The move from `before` to the model's cursor `at`.
pub fn kind(before: &Place, at: usize) -> Move {
    let top = before.top_for(at);
    let rows = top.abs_diff(before.top);
    match rows {
        0 => Move::Inside,
        r if r >= before.page() => Move::List,
        rows => Move::Scroll {
            rows,
            down: top < before.top,
        },
    }
}

/// The scr_patch value the key stores for `kind` after `before`, from the header's rules.
pub fn patch(before: &Place, at: usize) -> u8 {
    let old = before.at - before.top;
    match kind(before, at) {
        Move::Inside => old as u8 + 1,
        Move::List => 5,
        Move::Scroll { rows, down } => {
            let now = if down {
                old + rows
            } else {
                old.wrapping_sub(rows)
            };
            let flip = if now < before.page() {
                now as u8 + 1
            } else {
                0
            };
            0x80 | u8::from(down) << 6 | (rows as u8) << 4 | flip
        }
    }
}
