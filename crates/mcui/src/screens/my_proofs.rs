use super::notice::{Notice, body};
use super::{Ctx, Nav, Screen, State, proving::Proving, reveal, step};
use crate::canvas::{CONTENT_ROWS, Canvas};
use crate::edit::{ARCHIVED, DAMAGED, LIBRARY_CHANGED};
use crate::key::Key;
use crate::proofs::{Confirmed, Listed, MAX_COUNTED, MAX_KEPT, VarState};

/// The labels of the five keys.
pub(crate) const KEYS: [&str; 5] = ["Open", "", "", "", "Del"];
/// The labels of the five keys while the confirmation is up.
pub(crate) const CONFIRM_KEYS: [&str; 5] = ["Yes", "", "", "", "No"];

/// What the delete notice says when the variable is not the one that was asked about.
pub(crate) const NOT_DELETED: &str = "Not deleted, it has changed";

/// What the notices say of a variable that is not a saved proof.
pub(crate) const NOT_A_PROOF: &str = "Not a proof, use the memory menu";

/// Rows the list holds at most; the title still counts every variable, up to `MAX_COUNTED`.
const LISTED: usize = 32;

/// The saved proofs the calculator holds, one row each, and the question before one is deleted.
pub struct MyProofs {
    cursor: usize,
    top: usize,
    rows: Vec<Listed>,
    count: usize,
    name: Option<u16>,
    confirm: Option<Confirmed>,
}

fn name_of(number: u16) -> String {
    format!("MP{number:04X}")
}

fn left(ctx: &Ctx, row: &Listed) -> String {
    match row.state {
        VarState::Sound(lib) => ctx.libs[lib].label(usize::from(row.number)).to_string(),
        _ => name_of(row.number),
    }
}

fn right(row: &Listed) -> String {
    let text = match row.state {
        VarState::Sound(_) if row.done => "done".to_string(),
        VarState::Sound(_) => match row.steps.unwrap_or(0) {
            1 => "1 step".to_string(),
            n => format!("{n} steps"),
        },
        VarState::Changed => "changed".to_string(),
        VarState::Damaged => "damaged".to_string(),
        VarState::Foreign => "not a proof".to_string(),
    };
    if row.archived {
        format!("* {text}")
    } else {
        text
    }
}

impl MyProofs {
    pub fn open(ctx: &Ctx) -> Screen {
        let mut screen = MyProofs {
            cursor: 0,
            top: 0,
            rows: Vec::new(),
            count: 0,
            name: None,
            confirm: None,
        };
        screen.rebuild(ctx);
        Screen::MyProofs(screen)
    }

    /// Lists the variables again, the cursor on the row of the same name, or where it was when
    /// that variable is gone, and the first row shown moved as little as it can.
    pub(crate) fn rebuild(&mut self, ctx: &Ctx) {
        let mut rows = ctx.proofs.listing(ctx.libs);
        self.count = rows.len().min(MAX_COUNTED);
        rows.truncate(LISTED);
        self.rows = rows;
        let last = self.rows.len().saturating_sub(1);
        self.cursor = self
            .name
            .and_then(|n| self.rows.iter().position(|r| r.number == n))
            .unwrap_or(self.cursor.min(last));
        self.top = reveal(self.top, self.cursor, CONTENT_ROWS)
            .min(self.rows.len().saturating_sub(CONTENT_ROWS));
        self.name = self.rows.get(self.cursor).map(|r| r.number);
        self.confirm = None;
    }

    fn current(&self) -> Option<&Listed> {
        self.rows.get(self.cursor)
    }

    pub fn press(&mut self, ctx: &Ctx, key: Key) -> Nav {
        if self.confirm.is_some() {
            return self.answer(key);
        }
        match key {
            Key::Up | Key::Down | Key::Left | Key::Right if !self.rows.is_empty() => {
                self.cursor = step(self.cursor, self.rows.len(), key, CONTENT_ROWS);
                self.top = reveal(self.top, self.cursor, CONTENT_ROWS);
                self.name = self.current().map(|r| r.number);
                Nav::Stay
            }
            Key::Enter | Key::F1 => self.current().map_or(Nav::Stay, |r| open(ctx, r)),
            Key::F5 => {
                if let Some(row) = self.current().copied() {
                    return self.delete(ctx, &row);
                }
                Nav::Stay
            }
            Key::Clear => Nav::Pop,
            _ => Nav::Stay,
        }
    }

    fn delete(&mut self, ctx: &Ctx, row: &Listed) -> Nav {
        if row.archived {
            return Nav::push(Notice::screen("Delete", &[ARCHIVED]));
        }
        if row.state == VarState::Foreign {
            return Nav::push(Notice::screen("Delete", &[NOT_A_PROOF]));
        }
        self.confirm = ctx.proofs.find(row.number).and_then(Confirmed::of);
        if self.confirm.is_none() {
            return Nav::push(Notice::screen("Delete", &[NOT_DELETED]));
        }
        Nav::Stay
    }

    fn answer(&mut self, key: Key) -> Nav {
        match key {
            Key::F1 => self.confirm.take().map_or(Nav::Stay, Nav::Delete),
            Key::F5 | Key::Enter | Key::Clear => {
                self.confirm = None;
                Nav::Stay
            }
            _ => Nav::Stay,
        }
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas) {
        if self.confirm.is_some() {
            canvas.title("Delete", "");
            if let Some(row) = self.current() {
                body(
                    canvas,
                    &["Delete this proof?", &left(ctx, row), &right(row)],
                );
            }
            canvas.soft_keys(CONFIRM_KEYS);
            return;
        }
        canvas.title("My proofs", &format!("{}/{MAX_KEPT}", self.count));
        if self.rows.is_empty() {
            canvas.text_centered(3, "none");
            canvas.soft_keys([""; 5]);
            return;
        }
        for (i, row) in self
            .rows
            .iter()
            .skip(self.top)
            .take(CONTENT_ROWS)
            .enumerate()
        {
            let selected = self.top + i == self.cursor;
            canvas.list_row(1 + i, &left(ctx, row), &right(row), selected);
        }
        canvas.soft_keys(KEYS);
    }

    pub fn state(&self) -> State {
        State::MyProofs {
            cursor: self.cursor,
            top: self.top,
            rows: self.rows.len(),
            count: self.count,
            name: self.name.map(name_of),
            confirming: self.confirm.is_some(),
        }
    }
}

fn open(ctx: &Ctx, row: &Listed) -> Nav {
    let refusal = match row.state {
        _ if row.archived => ARCHIVED,
        VarState::Changed => LIBRARY_CHANGED,
        VarState::Damaged => DAMAGED,
        VarState::Foreign => NOT_A_PROOF,
        VarState::Sound(library) => {
            return Proving::open(ctx, library, usize::from(row.number));
        }
    };
    Nav::push(Notice::screen("Prove", &[refusal]))
}
