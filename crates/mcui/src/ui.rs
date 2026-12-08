use crate::canvas::{Call, Canvas};
use crate::data::{Installed, Lib, LoadError, Stage, Statuses};
use crate::edit::{DAMAGED, Editor, Start};
use crate::key::Key;
use crate::proofs::{Listed, Proofs, RestoreError, SavedProof};
use crate::screens::{Ctx, Idle, NOT_DELETED, Nav, Notice, Screen, State};
use crate::status::Status;
use mcglyph::Bitmap;

/// What one call of [`Ui::step_check`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStep {
    /// No checking screen is open.
    Idle,
    /// An assertion passed.
    Checked,
    /// An assertion failed.
    Failed,
    /// Nothing was left to check.
    Finished,
}

/// The most screens open at once. A screen opened on a full stack pushes out the oldest one
/// above the two at the bottom, so Clear walks back through the newest screens and then reaches
/// the screen that was open second, the theorem list of a library.
pub const MAX_DEPTH: usize = 8;

pub struct Ui {
    libs: Vec<Lib>,
    proofs: Proofs,
    stack: Vec<Screen>,
    busy: bool,
    slow: bool,
    /// The frame a key that started a proof screen's open left on the screen, shown until the open is slow.
    held: Option<Bitmap>,
}

impl Ui {
    /// Installs `libraries`, each with its row of `statuses`, and starts on the libraries screen.
    pub fn new(libraries: Vec<Installed>, statuses: Statuses) -> Result<Ui, LoadError> {
        let stages = vec![Vec::new(); libraries.len()];
        Ui::with_stages(libraries, stages, statuses)
    }

    /// Installs `libraries` like [`Ui::new`], each shown as the stages in the same place of
    /// `stages`; a library given none is one stage.
    pub fn with_stages(
        libraries: Vec<Installed>,
        stages: Vec<Vec<Stage>>,
        statuses: Statuses,
    ) -> Result<Ui, LoadError> {
        if libraries.len() != stages.len() {
            return Err(LoadError::Stages(format!(
                "{} libraries and {} stage tables",
                libraries.len(),
                stages.len()
            )));
        }
        if libraries.len() != statuses.libraries.len() {
            return Err(LoadError::Statuses(format!(
                "{} libraries and {} status tables",
                libraries.len(),
                statuses.libraries.len()
            )));
        }
        let libs = libraries
            .into_iter()
            .zip(statuses.libraries)
            .zip(stages)
            .map(|((installed, status), stages)| Lib::with_stages(installed, status, stages))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Ui {
            libs,
            proofs: Proofs::new(),
            stack: vec![Screen::libraries()],
            busy: false,
            slow: false,
            held: None,
        })
    }

    pub fn press(&mut self, key: Key) {
        let before = self
            .stack
            .last()
            .is_some_and(Screen::starts_open)
            .then(|| self.frame());
        let ctx = Ctx {
            libs: &self.libs,
            proofs: &self.proofs,
            busy: self.busy,
        };
        let top = self.stack.last_mut().expect("a screen is always open");
        let nav = top.press(&ctx, key);
        match nav {
            Nav::Stay => {}
            Nav::Push(screen) => self.push(*screen),
            Nav::Over(below, screen) => {
                if let Screen::Proving(proving) = &*below {
                    self.proofs.store(proving.saved());
                }
                self.push(*below);
                self.push(*screen);
            }
            Nav::Delete(seen) => {
                if self.proofs.remove_confirmed(&seen) {
                    let ctx = Ctx {
                        libs: &self.libs,
                        proofs: &self.proofs,
                        busy: self.busy,
                    };
                    if let Some(top) = self.stack.last_mut() {
                        top.uncovered(&ctx);
                    }
                } else {
                    self.push(Notice::screen("Delete", &[NOT_DELETED]));
                }
            }
            Nav::Pop => {
                if self.stack.len() > 1 {
                    self.stack.pop();
                    if let Some(below) = self.stack.last_mut() {
                        below.uncovered(&ctx);
                    }
                }
            }
            Nav::Jump(assertion) => {
                if self.stack.len() > 1 {
                    self.stack.pop();
                    if let Some(below) = self.stack.last_mut() {
                        below.uncovered(&ctx);
                        below.land(assertion);
                    }
                }
            }
        }
        if let Some(Screen::Proving(proving)) = self.stack.last() {
            self.proofs.store(proving.saved());
        }
        if !self.stack.last().is_some_and(Screen::open_pending) {
            self.held = None;
        } else if before.is_some() {
            self.held = before;
        }
    }

    fn push(&mut self, screen: Screen) {
        if self.stack.len() == MAX_DEPTH {
            self.stack.remove(2);
        }
        self.stack.push(screen);
    }

    /// Presses `key`, then does the screen's pending work, so the frame is what the user sees
    /// once no key is waiting.
    pub fn press_settled(&mut self, key: Key) {
        self.press(key);
        self.idle();
    }

    /// The step taken when no key is waiting: the open screen does its pending work, and the
    /// answer is whether the frame changed. A theorem list fills its preview row, a proof screen
    /// builds its view or is replaced by the notice that says why it cannot; every other screen
    /// has nothing pending.
    pub fn idle(&mut self) -> bool {
        let ctx = Ctx {
            libs: &self.libs,
            proofs: &self.proofs,
            busy: self.busy,
        };
        let top = self.stack.last_mut().expect("a screen is always open");
        match top.idle(&ctx) {
            Idle::Nothing => false,
            Idle::Redrawn => true,
            Idle::Replace(screen) => {
                *top = *screen;
                true
            }
        }
    }

    /// Whether a pending screen shows that its work is taking long, as the calculator does when
    /// its estimate passes the line.
    #[doc(hidden)]
    pub fn set_busy(&mut self, busy: bool) {
        self.busy = busy;
    }

    /// Whether a pending proof screen has shown its pending frame, which the calculator does once its open
    /// has run past the slow line. Until then the screen shows what a key that started the open left up.
    #[doc(hidden)]
    pub fn set_slow(&mut self, slow: bool) {
        self.slow = slow;
    }

    /// How many previews the open list has computed; none for another screen.
    #[doc(hidden)]
    pub fn previews_computed(&self) -> usize {
        match self.stack.last() {
            Some(Screen::List(list)) => list.computed(),
            _ => 0,
        }
    }

    /// The proofs in progress, each as the saved form of its editing session. The form is
    /// current after every key.
    pub fn saved_proofs(&self) -> impl Iterator<Item = &SavedProof> {
        self.proofs.iter()
    }

    /// Puts `bytes` under `number` as a variable, archived or not, with no check and no limit of
    /// 16, replacing the variable of that number.
    #[doc(hidden)]
    pub fn plant_proof(&mut self, number: u16, bytes: Vec<u8>, archived: bool) {
        self.proofs.plant(number, bytes, archived);
    }

    /// Deletes the variable of `number`.
    #[doc(hidden)]
    pub fn remove_proof(&mut self, number: u16) {
        self.proofs.remove(number);
    }

    /// The variables held, in the order held: number, bytes, archived.
    #[doc(hidden)]
    pub fn variables(&self) -> Vec<(u16, &[u8], bool)> {
        self.proofs
            .vars()
            .map(|v| (v.number(), v.bytes(), v.archived()))
            .collect()
    }

    /// The variables in the order My proofs lists them.
    #[doc(hidden)]
    pub fn listing(&self) -> Vec<Listed> {
        self.proofs.listing(&self.libs)
    }

    /// Whether the proving screen runs without candidates and Apply, as the calculator's
    /// does for now. Set it before opening a proof.
    pub fn set_listless(&mut self, on: bool) {
        self.proofs.set_listless(on);
    }

    /// Whether the proving screen searches and draws the candidates and Apply acts. Set it before
    /// opening a proof.
    #[doc(hidden)]
    pub fn set_search(&mut self, on: bool) {
        self.proofs.set_search(on);
    }

    /// Whether a step that leaves no goal open runs the finish. Set it before opening a proof.
    #[doc(hidden)]
    pub fn set_finish(&mut self, on: bool) {
        self.proofs.set_finish(on);
    }

    /// Whether the Tree key is built. Set it before opening a proof.
    #[doc(hidden)]
    pub fn set_tree(&mut self, on: bool) {
        self.proofs.set_tree(on);
    }

    /// Whether every landing of a proving screen starts with its list still filling, nothing found
    /// and no busy mark in the title. Set it before opening a proof.
    #[doc(hidden)]
    pub fn set_lagging(&mut self, on: bool) {
        self.proofs.set_lagging(on);
    }

    /// Whether the title shows the busy mark on the proving screen on top while its list is filling;
    /// without it the title shows the open count, as the calculator's does before the scan's first
    /// slice.
    #[doc(hidden)]
    pub fn set_filling_mark(&mut self, on: bool) {
        if let Some(Screen::Proving(screen)) = self.stack.last_mut() {
            screen.set_filling_mark(on);
        }
    }

    /// Draws the candidate list of the proving screen on top as one that is still filling: the
    /// first `rows` of it and the busy mark in the title, and the cursor and Apply act inside them.
    /// `None` is the whole list.
    #[doc(hidden)]
    pub fn set_filling(&mut self, rows: Option<usize>) {
        if let Some(Screen::Proving(screen)) = self.stack.last_mut() {
            screen.set_filling(rows);
        }
    }

    /// Every candidate of the goal on the proving screen on top: label, goals it would leave and the
    /// mark's glyph. Empty for a goal that is a bare unknown and for any other screen.
    #[doc(hidden)]
    pub fn candidates(&self) -> Vec<(String, usize, Option<char>)> {
        match self.stack.last() {
            Some(Screen::Proving(screen)) => screen.candidate_rows(),
            _ => Vec::new(),
        }
    }

    /// The outline the proving screen on top holds, a row for each goal: its depth and standing. Empty for any other screen
    /// and until the Tree view has been opened.
    #[doc(hidden)]
    pub fn tree_rows(&self) -> Vec<(usize, crate::Standing)> {
        match self.stack.last() {
            Some(Screen::Proving(screen)) => screen.tree_rows(),
            _ => Vec::new(),
        }
    }

    /// For each row of the outline `tree_rows` gives: whether the goal is drawn as the ellipsis alone, and whether its term
    /// holds an unknown.
    #[doc(hidden)]
    pub fn tree_shapes(&self) -> Vec<(bool, bool)> {
        match self.stack.last() {
            Some(Screen::Proving(screen)) => screen.tree_shapes(),
            _ => Vec::new(),
        }
    }

    /// Hands back a proof saved earlier; the proving screen of its theorem opens on it. The
    /// status table's count of proofs is taken to include it already.
    pub fn restore_proof(&mut self, proof: SavedProof) -> Result<(), RestoreError> {
        let lib = self
            .libs
            .get(proof.library)
            .ok_or(RestoreError::NoSuchLibrary)?;
        let theorem = proof.theorem().ok_or(RestoreError::Unreadable(DAMAGED))?;
        if theorem >= lib.len() {
            return Err(RestoreError::NoSuchTheorem);
        }
        Editor::start(lib, theorem, Start::Saved(&proof), self.proofs.model())
            .map_err(RestoreError::Unreadable)?;
        self.proofs.restore(proof)
    }

    /// Checks the next unchecked assertion of the stage on the open checking screen, and
    /// records the outcome in the status table every screen reads.
    pub fn step_check(&mut self) -> CheckStep {
        let Some(Screen::Checking(screen)) = self.stack.last() else {
            return CheckStep::Idle;
        };
        let lib = &mut self.libs[screen.library()];
        let Some(i) = lib.next_unchecked_in(screen.stage()) else {
            return CheckStep::Finished;
        };
        if lib.verify(i) {
            lib.set_status(i, Status::Checked);
            CheckStep::Checked
        } else {
            lib.set_status(i, Status::Failed);
            CheckStep::Failed
        }
    }

    /// Puts the open checking screen in its reading phase, as it opens on a library with no status
    /// table: the checksum is read, a chunk for each [`Ui::read_chunk`], before any assertion is
    /// checked. False when no checking screen is open.
    pub fn begin_reading(&mut self) -> bool {
        let Some(Screen::Checking(screen)) = self.stack.last_mut() else {
            return false;
        };
        screen.begin_reading();
        true
    }

    /// Reads one more chunk on a checking screen in its reading phase, which goes on to the
    /// assertions after the last chunk. False when no checking screen is open or it is not
    /// reading.
    pub fn read_chunk(&mut self) -> bool {
        let ctx = Ctx {
            libs: &self.libs,
            proofs: &self.proofs,
            busy: self.busy,
        };
        match self.stack.last_mut() {
            Some(Screen::Checking(screen)) => screen.read_chunk(&ctx),
            _ => false,
        }
    }

    /// The screen as 96 by 64 pixels.
    pub fn frame(&self) -> Bitmap {
        match &self.held {
            Some(held) if !self.slow && self.stack.last().is_some_and(Screen::open_pending) => {
                held.clone()
            }
            _ => self.draw(Canvas::default()).into_bitmap(),
        }
    }

    /// The screen and the canvas calls that drew it; for the Z80 replay tests.
    #[doc(hidden)]
    pub fn frame_calls(&self) -> (Bitmap, Vec<Call>) {
        self.draw(Canvas::recording()).into_parts()
    }

    fn draw(&self, mut canvas: Canvas) -> Canvas {
        let ctx = Ctx {
            libs: &self.libs,
            proofs: &self.proofs,
            busy: self.busy,
        };
        self.stack
            .last()
            .expect("a screen is always open")
            .draw(&ctx, &mut canvas);
        canvas
    }

    /// Where the open screen stands.
    pub fn state(&self) -> State {
        let ctx = Ctx {
            libs: &self.libs,
            proofs: &self.proofs,
            busy: self.busy,
        };
        self.stack
            .last()
            .expect("a screen is always open")
            .state(&ctx)
    }

    /// The tokens of the goal on the proving screen, typecode first.
    #[doc(hidden)]
    pub fn goal_tokens(&self) -> Option<Vec<String>> {
        self.stack.last()?.goal_tokens()
    }

    /// The bytes of the goal on the proving screen as the engine writes its term.
    #[doc(hidden)]
    pub fn goal_term_bytes(&self) -> Option<usize> {
        self.stack.last()?.goal_term_bytes()
    }

    /// Whether the goal on the proving screen is drawn with a node folded.
    #[doc(hidden)]
    pub fn goal_folded(&self) -> Option<bool> {
        self.stack.last()?.goal_folded()
    }

    /// How many screens are open, the libraries screen included.
    pub fn depth(&self) -> usize {
        self.stack.len()
    }
}
