//! One module per screen. A screen owns its position and reads the libraries it is shown.

mod about;
mod checking;
mod dist;
mod libraries;
mod list;
mod my_proofs;
pub(crate) use my_proofs::NOT_DELETED;
mod notice;
mod proof;
mod proving;
mod sections;
mod theorem;

use crate::canvas::Canvas;
use crate::data::Lib;
use crate::key::Key;
use crate::proofs::{Confirmed, Proofs};

pub use list::Kind;
pub(crate) use notice::Notice;
pub use proof::{goal_layout, subgoal_layouts};

/// The frame of a notice with a title and lines, for tests that compare another implementation's
/// notice with the model's.
#[doc(hidden)]
pub fn notice_frame(title: &str, lines: &[&str]) -> mcglyph::Bitmap {
    frame_of(notice::Notice::screen(title, lines))
}

/// The frame of the notice for a feature that is not built yet, as `Notice::unavailable` has it.
#[doc(hidden)]
pub fn unavailable_frame(title: &str) -> mcglyph::Bitmap {
    frame_of(notice::Notice::unavailable(title))
}

fn frame_of(screen: Screen) -> mcglyph::Bitmap {
    let proofs = Proofs::new();
    let ctx = Ctx {
        libs: &[],
        proofs: &proofs,
        busy: false,
    };
    let mut canvas = Canvas::default();
    screen.draw(&ctx, &mut canvas);
    canvas.into_bitmap()
}

/// Everything a screen reads and none changes.
pub struct Ctx<'a> {
    pub libs: &'a [Lib],
    pub proofs: &'a Proofs,
    /// A pending screen shows that its work is taking long.
    pub busy: bool,
}

/// What a screen's idle step did.
pub enum Idle {
    Nothing,
    /// The frame changed.
    Redrawn,
    /// The screen is replaced by another.
    Replace(Box<Screen>),
}

impl Ctx<'_> {
    /// The library and stage of each row of the libraries screen above My proofs.
    pub(crate) fn stage_rows(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.libs
            .iter()
            .enumerate()
            .flat_map(|(l, lib)| (0..lib.stages().len()).map(move |s| (l, s)))
    }
}

pub enum Nav {
    Stay,
    Push(Box<Screen>),
    /// Pushes the first screen and the second over it.
    Over(Box<Screen>, Box<Screen>),
    Pop,
    /// Pops the screen and moves the list under it to the assertion.
    Jump(usize),
    /// Deletes the variable the confirmation saw, if it is still as it was.
    Delete(Confirmed),
}

impl Nav {
    pub(crate) fn push(screen: Screen) -> Nav {
        Nav::Push(Box::new(screen))
    }
}

pub enum Screen {
    Libraries(libraries::Libraries),
    List(list::List),
    Theorem(theorem::Theorem),
    Dist(dist::Dist),
    Proof(proof::Proof),
    Notice(notice::Notice),
    About(about::About),
    Checking(checking::Checking),
    Proving(Box<proving::Proving>),
    Sections(sections::Sections),
    MyProofs(my_proofs::MyProofs),
}

/// What the proving screen lists under the goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Candidates,
    Hyps,
    Tree,
}

/// Where a screen stands, for tests and scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Libraries {
        cursor: usize,
        top: usize,
    },
    List {
        library: usize,
        stage: usize,
        label: Option<String>,
        cursor: usize,
        top: usize,
        find: String,
        kind: Kind,
        len: usize,
        /// The preview row is blank until the list is idle.
        pending: bool,
    },
    Theorem {
        library: usize,
        label: String,
        statement: usize,
        node: usize,
        scroll: usize,
        folded: usize,
        /// Whether the subexpression under the cursor is folded.
        hidden: bool,
    },
    Dist {
        label: String,
        top: usize,
    },
    Proof {
        label: String,
        path: Vec<usize>,
        /// The node's place in reading order, from 1.
        place: u64,
        selected: usize,
        on_goal: bool,
        /// The first row shown, counting from the goal.
        scroll: usize,
        /// The view is not built: the title alone is drawn until idle.
        pending: bool,
    },
    Proving {
        label: String,
        open: usize,
        /// The goal on screen, none once nothing is open.
        goal: Option<u32>,
        /// Nothing is open and the session exports a proof: the point where the kernel check and
        /// saving hook in.
        finished: bool,
        view: View,
        /// The highlighted row of the open list.
        selected: usize,
        /// The label of the highlighted candidate while candidates are listed.
        candidate: Option<String>,
        /// The goals the highlighted candidate would leave.
        new_goals: Option<usize>,
        /// The mark beside the highlighted candidate, none when it may be applied.
        mark: Option<char>,
        /// Steps in force.
        steps: usize,
        /// Steps replayed to open the screen.
        replayed: usize,
        /// Steps replayed by every Undo since; no other key replays any.
        undone: usize,
    },
    Sections {
        library: usize,
        title: Option<String>,
        cursor: usize,
        top: usize,
        len: usize,
    },
    MyProofs {
        cursor: usize,
        top: usize,
        /// The rows listed, at most 32.
        rows: usize,
        /// The variables held.
        count: usize,
        /// The variable under the cursor.
        name: Option<String>,
        /// The delete confirmation is up.
        confirming: bool,
    },
    Notice {
        title: String,
    },
    About,
    /// The info of a stage of a library.
    StageAbout {
        library: usize,
        stage: usize,
    },
    Checking {
        library: usize,
        stage: usize,
        /// Assertions settled either way.
        done: usize,
        total: usize,
        failed: usize,
        finished: bool,
        /// The chunks read and the chunks in the library, while the checksum is being read.
        reading: Option<(usize, usize)>,
    },
}

impl Screen {
    pub fn libraries() -> Screen {
        Screen::Libraries(libraries::Libraries::default())
    }

    /// Moves a list to `assertion` after the screen above it closed.
    pub(crate) fn land(&mut self, assertion: usize) {
        if let Screen::List(list) = self {
            list.land(assertion);
        }
    }

    /// Does the screen's pending work.
    pub(crate) fn idle(&mut self, ctx: &Ctx) -> Idle {
        match self {
            Screen::List(list) => {
                if list.idle(ctx) {
                    Idle::Redrawn
                } else {
                    Idle::Nothing
                }
            }
            Screen::Proof(proof) => proof.idle(ctx),
            _ => Idle::Nothing,
        }
    }

    /// Rebuilds what a screen derives from its position, when the screen above it closed. A list
    /// needs none: Checking, the only screen that changes marks, opens from Libraries, never over
    /// a list.
    /// Whether a key here can start a proof screen's open: the theorem screen's Why, or a settled proof screen's
    /// ENTER, RIGHT, LEFT and F2.
    pub(crate) fn starts_open(&self) -> bool {
        match self {
            Screen::Theorem(_) => true,
            Screen::Proof(proof) => !proof.is_pending(),
            _ => false,
        }
    }

    /// Whether this is a proof screen whose open has not finished.
    pub(crate) fn open_pending(&self) -> bool {
        matches!(self, Screen::Proof(proof) if proof.is_pending())
    }

    pub(crate) fn uncovered(&mut self, ctx: &Ctx) {
        match self {
            Screen::Theorem(theorem) => theorem.refit(ctx),
            Screen::MyProofs(mine) => mine.rebuild(ctx),
            _ => {}
        }
    }

    pub fn press(&mut self, ctx: &Ctx, key: Key) -> Nav {
        match self {
            Screen::Libraries(s) => s.press(ctx, key),
            Screen::List(s) => s.press(ctx, key),
            Screen::Theorem(s) => s.press(ctx, key),
            Screen::Dist(s) => s.press(ctx, key),
            Screen::Proof(s) => s.press(ctx, key),
            Screen::Notice(s) => s.press(key),
            Screen::About(s) => s.press(key),
            Screen::Checking(s) => s.press(key),
            Screen::Proving(s) => s.press(ctx, key),
            Screen::Sections(s) => s.press(ctx, key),
            Screen::MyProofs(s) => s.press(ctx, key),
        }
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas) {
        match self {
            Screen::Libraries(s) => s.draw(ctx, canvas),
            Screen::List(s) => s.draw(ctx, canvas),
            Screen::Theorem(s) => s.draw(ctx, canvas),
            Screen::Dist(s) => s.draw(ctx, canvas),
            Screen::Proof(s) => s.draw(ctx, canvas),
            Screen::Notice(s) => s.draw(canvas),
            Screen::About(s) => s.draw(ctx, canvas),
            Screen::Checking(s) => s.draw(ctx, canvas),
            Screen::Proving(s) => s.draw(ctx, canvas),
            Screen::Sections(s) => s.draw(ctx, canvas),
            Screen::MyProofs(s) => s.draw(ctx, canvas),
        }
    }

    /// The tokens of the goal the proving screen shows, none on any other screen or with no goal.
    pub fn goal_tokens(&self) -> Option<Vec<String>> {
        match self {
            Screen::Proving(s) => s.goal_tokens(),
            _ => None,
        }
    }

    /// The bytes of the goal the proving screen shows as the engine writes its term.
    pub fn goal_term_bytes(&self) -> Option<usize> {
        match self {
            Screen::Proving(s) => s.goal_term_bytes(),
            _ => None,
        }
    }

    /// Whether the proving screen's goal is drawn with a node folded.
    pub fn goal_folded(&self) -> Option<bool> {
        match self {
            Screen::Proving(s) => s.goal_folded(),
            _ => None,
        }
    }

    pub fn state(&self, ctx: &Ctx) -> State {
        match self {
            Screen::Libraries(s) => s.state(),
            Screen::List(s) => s.state(ctx),
            Screen::Theorem(s) => s.state(ctx),
            Screen::Dist(s) => s.state(ctx),
            Screen::Proof(s) => s.state(ctx),
            Screen::Notice(s) => s.state(),
            Screen::About(s) => s.state(),
            Screen::Checking(s) => s.state(ctx),
            Screen::Proving(s) => s.state(ctx),
            Screen::Sections(s) => s.state(ctx),
            Screen::MyProofs(s) => s.state(),
        }
    }
}

/// The first row of a window of `rows` that shows `cursor`, moving `top` as little as possible.
pub(crate) fn reveal(top: usize, cursor: usize, rows: usize) -> usize {
    if cursor < top {
        cursor
    } else if cursor >= top + rows {
        cursor + 1 - rows
    } else {
        top
    }
}

/// Moves `cursor` by an arrow key within `len` entries, never past either end.
pub(crate) fn step(cursor: usize, len: usize, key: Key, page: usize) -> usize {
    let last = len.saturating_sub(1);
    match key {
        Key::Up => cursor.saturating_sub(1),
        Key::Down => (cursor + 1).min(last),
        Key::Left => cursor.saturating_sub(page),
        Key::Right => (cursor + page).min(last),
        _ => cursor,
    }
}

#[cfg(test)]
mod tests {
    use super::{checking, libraries, list, my_proofs, notice, proof, proving, sections, theorem};
    use crate::canvas::{key_text_width, soft_key_room};

    #[test]
    fn every_key_label_the_screens_use_fits_its_key() {
        let mut sets = vec![
            libraries::KEYS,
            list::KEYS,
            theorem::KEYS,
            proof::KEYS,
            checking::KEYS,
            checking::DONE,
            notice::KEYS,
            proving::KEYS,
            proving::HYPS_KEYS,
            sections::KEYS,
            my_proofs::KEYS,
            my_proofs::CONFIRM_KEYS,
        ];
        sets.push([proving::GO, "", "", proving::KEYS[3], proving::KEYS[4]]);
        for set in sets {
            for (i, label) in set.iter().enumerate() {
                assert!(
                    key_text_width(label) <= soft_key_room(i),
                    "{label} on key {i}"
                );
            }
        }
    }
}
