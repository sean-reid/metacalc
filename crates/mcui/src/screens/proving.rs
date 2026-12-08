use super::{Ctx, Nav, Screen, State, View, notice::Notice, reveal, step};
use crate::canvas::{
    CONTENT_ROWS, Canvas, GUTTER, MARGIN, STATEMENT_WIDTH, TEXT_WIDTH, text_width,
};
use crate::caps::drawable;
use crate::edit::{Editor, Hyp, Node, Picks, Snap, Standing, Start, TOO_MANY_UNKNOWNS};
use crate::fold::{Folds, Layout, fitted, layout};
use crate::key::Key;
use crate::proofs::{Model, SavedProof};
use crate::status::Mark;
use mcedit::GoalId;

/// The word on the first key of the outline when the highlighted goal can be jumped to.
pub(crate) const GO: &str = "Go";

/// The words on the five keys.
pub(crate) const KEYS: [&str; 5] = ["Aply", "Hyp", "", "Undo", "Tree"];
pub(crate) const HYPS_KEYS: [&str; 5] = ["Use", "Hyp", "", "Undo", "Tree"];

/// The notice for a proof that would be the 17th kept.
const FULL: &str = "Sixteen proofs are kept, delete one to start another";

/// Rows the current goal may take before it is folded.
const GOAL_ROWS: usize = 2;
/// Rows the finished proof's statement may take.
const STATEMENT_ROWS: usize = 4;
/// Pixels an outline row steps in for each level of the tree.
const INDENT: usize = 3;
const MAX_DEPTH: usize = 8;

/// `expr` fitted to `rows` lines of `width` pixels, or an ellipsis alone when the calculator would not hold it: its
/// statement is past the caps or its term past the engine's room.
fn drawn(expr: &crate::expr::Expr, bytes: usize, width: usize, rows: usize) -> Layout {
    if drawable(expr, bytes) {
        fitted(expr, width, rows)
    } else {
        layout(expr, &Folds::none(expr), width).clipped(width, 0)
    }
}

#[derive(Default, Clone, Copy)]
struct Cursor {
    at: usize,
    top: usize,
}

impl Cursor {
    fn go(&mut self, len: usize, key: Key, rows: usize) {
        self.at = step(self.at, len, key, rows);
        self.top = reveal(self.top, self.at, rows);
    }

    fn to(at: usize, rows: usize) -> Cursor {
        Cursor {
            at,
            top: reveal(0, at, rows),
        }
    }
}

/// A theorem being proved backwards: the goal on screen, the hypotheses, the candidates for the
/// goal, and the whole goal tree as an outline.
pub struct Proving {
    library: usize,
    theorem: usize,
    editor: Editor,
    snap: Snap,
    hyp_list: Vec<Hyp>,
    /// The outline, built while the tree is on screen.
    tree_list: Vec<Node>,
    view: View,
    goal: Layout,
    statement: Layout,
    hyps: Vec<Layout>,
    picks: Cursor,
    hyp: Cursor,
    tree: Cursor,
    saved: SavedProof,
    model: Model,
    /// The candidate list is still filling: how many rows are found, and whether the title shows
    /// the busy mark.
    filling: Option<(usize, bool)>,
}

fn number(n: usize) -> String {
    format!("{n}.")
}

impl Proving {
    /// Opens the proof of theorem `index` from its saved form or the bare statement; a notice
    /// says why when it cannot, as it does for an archived variable.
    /// A proof that opens without its last group has the notice for it pushed over it.
    pub fn open(ctx: &Ctx, library: usize, index: usize) -> Nav {
        let name = u16::try_from(index).ok();
        let held = name.and_then(|n| ctx.proofs.find(n));
        let from = match held {
            None => Start::New,
            Some(var) if var.archived() => Start::Archived,
            Some(var) => Start::Saved(var.saved()),
        };
        let lib = &ctx.libs[library];
        let (mut editor, screen, cut) = match Editor::start(lib, index, from, ctx.proofs.model()) {
            Ok(started) => started,
            Err(why) => return Nav::push(Notice::screen("Prove", &[why])),
        };
        if !name.is_some_and(|n| ctx.proofs.admits(n)) {
            return Nav::push(Notice::screen("Prove", &[FULL]));
        }
        let snap = editor.snap(screen, None);
        let hyp_list = editor.hyps();
        let indent = text_width(&number(hyp_list.len())) + 2;
        let hyps = hyp_list
            .iter()
            .map(|h| drawn(&h.expr, h.bytes, TEXT_WIDTH - indent, 1))
            .collect();
        let statement = fitted(
            &lib.statement(index).conclusion,
            STATEMENT_WIDTH,
            STATEMENT_ROWS,
        );
        let saved = SavedProof {
            library,
            bytes: editor.save(snap.goal),
        };
        let mut proving = Proving {
            library,
            theorem: index,
            editor,
            snap,
            hyp_list,
            tree_list: Vec::new(),
            view: View::Candidates,
            goal: Layout::empty(),
            statement,
            hyps,
            picks: Cursor::default(),
            hyp: Cursor::default(),
            tree: Cursor::default(),
            saved,
            model: ctx.proofs.model(),
            filling: ctx.proofs.model().lagging.then_some((0, false)),
        };
        proving.refresh();
        let proving = Screen::Proving(Box::new(proving));
        match cut {
            Some(title) => Nav::Over(
                Box::new(proving),
                Box::new(Notice::screen(title, &[TOO_MANY_UNKNOWNS])),
            ),
            None => Nav::push(proving),
        }
    }

    /// The tokens of the goal on screen, typecode first.
    pub fn goal_tokens(&self) -> Option<Vec<String>> {
        let expr = self.snap.goal_expr.as_ref()?;
        Some(expr.tokens().into_iter().map(String::from).collect())
    }

    /// The bytes of the goal on screen as the engine writes its term.
    pub fn goal_term_bytes(&self) -> Option<usize> {
        self.snap.goal_bytes
    }

    /// Whether the goal on screen is drawn with a node folded.
    pub fn goal_folded(&self) -> Option<bool> {
        let expr = self.snap.goal_expr.as_ref()?;
        Some(
            drawable(expr, self.snap.goal_bytes?)
                && crate::fold::fit_one(expr, STATEMENT_WIDTH, GOAL_ROWS).count() > 0,
        )
    }

    /// The saved form of what is on screen.
    pub fn saved(&self) -> &SavedProof {
        &self.saved
    }

    /// Lays out the goal on screen.
    fn refresh(&mut self) {
        self.goal = match (&self.snap.goal_expr, self.snap.goal_bytes) {
            (Some(expr), Some(bytes)) => drawn(expr, bytes, STATEMENT_WIDTH, GOAL_ROWS),
            _ => Layout::empty(),
        };
    }

    fn goal_rows(&self) -> usize {
        self.goal.rows().max(1)
    }

    /// Rows under the hypotheses line, where candidates or hypotheses are listed.
    fn list_rows(&self) -> usize {
        CONTENT_ROWS - self.goal_rows() - 1
    }

    fn at_tree_row(&self) -> usize {
        self.tree_list
            .iter()
            .position(|n| Some(n.goal) == self.snap.goal)
            .unwrap_or(0)
    }

    fn open_tree(&mut self) {
        self.tree_list = self.editor.tree();
        self.tree = Cursor::to(self.at_tree_row(), CONTENT_ROWS);
    }

    /// Runs `step`, which names the goal to show or the one to move on from, and shows what the
    /// session now holds; a refusal shows why instead and leaves everything as it was.
    fn run(
        &mut self,
        title: &'static str,
        step: impl FnOnce(&mut Editor) -> Result<(Option<GoalId>, Option<GoalId>), &'static str>,
    ) -> Nav {
        let (goal, after) = match step(&mut self.editor) {
            Ok(moved) => moved,
            Err(why) => {
                if why == TOO_MANY_UNKNOWNS {
                    self.land(self.snap.goal, None);
                }
                return Nav::push(Notice::screen(title, &[why]));
            }
        };
        self.land(goal, after);
        Nav::Stay
    }

    /// Shows what the session holds on the Candidates view, as Undo leaves it: the cursors at the top and the list filling.
    fn land(&mut self, goal: Option<GoalId>, after: Option<GoalId>) {
        self.snap = self.editor.snap(goal, after);
        self.filling = self.model.lagging.then_some((0, false));
        self.saved.bytes = self.editor.save(self.snap.goal);
        self.picks = Cursor::default();
        self.hyp = Cursor::default();
        if self.view == View::Hyps {
            self.view = View::Candidates;
        }
        self.refresh();
        if self.view == View::Tree {
            self.open_tree();
        }
    }

    fn apply(&mut self) -> Nav {
        let Some(goal) = self.snap.goal else {
            return Nav::Stay;
        };
        let pick = match &self.snap.picks {
            Picks::Hidden => return Nav::push(Notice::unavailable("Apply")),
            Picks::Unknown => return Nav::push(Notice::screen("Apply", &["Not known yet"])),
            Picks::Unscanned => None,
            Picks::List(list) => list
                .get(self.picks.at)
                .filter(|_| self.picks.at < self.held(list))
                .map(|p| p.assertion),
        };
        let Some(assertion) = pick else {
            return Nav::push(Notice::screen("Apply", &["No candidate"]));
        };
        self.run("Apply", |editor| {
            editor.apply(goal, assertion)?;
            Ok((None, Some(goal)))
        })
    }

    fn close(&mut self) -> Nav {
        let (Some(goal), Some(hyp)) = (self.snap.goal, self.hyp_list.get(self.hyp.at)) else {
            return Nav::Stay;
        };
        let id = hyp.id;
        self.run("Use", |editor| {
            editor.close(goal, id)?;
            Ok((None, Some(goal)))
        })
    }

    fn undo(&mut self) -> Nav {
        self.run("Undo", |editor| Ok((editor.undo()?, None)))
    }

    fn jump(&mut self) -> Nav {
        let Some(node) = self
            .tree_list
            .get(self.tree.at)
            .filter(|n| n.standing == Standing::Open)
        else {
            return Nav::Stay;
        };
        let goal = node.goal;
        let nav = self.run("Tree", |_| Ok((Some(goal), None)));
        self.view = View::Candidates;
        nav
    }

    /// How many candidates the screen holds: all of them, or the first rows found while the
    /// list is filling.
    fn held(&self, list: &[crate::edit::Pick]) -> usize {
        self.filling.map_or(list.len(), |(n, _)| n.min(list.len()))
    }

    /// Every candidate of the goal on screen as label, goals it would leave and mark, whatever has
    /// been found so far.
    pub(crate) fn candidate_rows(&self) -> Vec<(String, usize, Option<char>)> {
        match &self.snap.picks {
            Picks::List(list) => list
                .iter()
                .map(|p| (p.label.clone(), p.new_goals, p.mark.map(Mark::glyph)))
                .collect(),
            Picks::Unknown | Picks::Hidden | Picks::Unscanned => Vec::new(),
        }
    }

    /// The tree as the screen holds it: each goal's depth and standing, empty before the view has been opened.
    pub(crate) fn tree_rows(&self) -> Vec<(usize, Standing)> {
        self.tree_list
            .iter()
            .map(|n| (n.depth, n.standing))
            .collect()
    }

    /// For each goal of the outline: whether it is drawn as the ellipsis alone, and whether its term holds an unknown.
    pub(crate) fn tree_shapes(&self) -> Vec<(bool, bool)> {
        self.tree_list
            .iter()
            .map(|n| {
                let unknown = n
                    .expr
                    .tokens()
                    .iter()
                    .any(|t| t.len() > 1 && t.starts_with('?'));
                (!drawable(&n.expr, n.bytes), unknown)
            })
            .collect()
    }

    pub(crate) fn set_filling(&mut self, rows: Option<usize>) {
        let mark = self.filling.is_none_or(|(_, mark)| mark);
        self.filling = rows.map(|n| (n, mark));
    }

    pub(crate) fn set_filling_mark(&mut self, on: bool) {
        if let Some((n, _)) = self.filling {
            self.filling = Some((n, on));
        }
    }

    pub fn press(&mut self, _ctx: &Ctx, key: Key) -> Nav {
        if key == Key::Clear {
            return match self.view {
                View::Candidates => Nav::Pop,
                _ => {
                    self.view = View::Candidates;
                    Nav::Stay
                }
            };
        }
        match (self.view, key) {
            (View::Tree, Key::Up | Key::Down | Key::Left | Key::Right) => {
                self.tree.go(self.tree_list.len(), key, CONTENT_ROWS);
            }
            (View::Tree, Key::Enter | Key::F1) => return self.jump(),
            (View::Tree, Key::F2) => {}
            (View::Hyps, Key::Up | Key::Down | Key::Left | Key::Right) => {
                let rows = self.list_rows();
                self.hyp.go(self.hyp_list.len(), key, rows);
            }
            (View::Hyps, Key::Enter | Key::F1) => return self.close(),
            (View::Candidates, Key::Up | Key::Down | Key::Left | Key::Right) => {
                let rows = self.list_rows();
                let len = match &self.snap.picks {
                    Picks::List(list) => self.held(list),
                    Picks::Unknown | Picks::Hidden | Picks::Unscanned => 0,
                };
                self.picks.go(len, key, rows);
            }
            (View::Candidates, Key::Enter | Key::F1) => return self.apply(),
            (_, Key::F2) if self.snap.goal.is_none() => {}
            (_, Key::F2) => {
                self.view = if self.view == View::Hyps {
                    View::Candidates
                } else {
                    View::Hyps
                };
            }
            (_, Key::F4) => return self.undo(),
            (View::Tree, Key::F5) => self.view = View::Candidates,
            (_, Key::F5) if !self.model.tree => return Nav::push(Notice::unavailable("Tree")),
            (_, Key::F5) => {
                self.view = View::Tree;
                self.open_tree();
            }
            _ => {}
        }
        Nav::Stay
    }

    fn draw_finished(&self, canvas: &mut Canvas) {
        let window = 1..1 + CONTENT_ROWS as isize;
        if self.snap.finished {
            canvas.text_centered(1, "Proof finished");
            canvas.layout(&self.statement, GUTTER, 2, window);
        } else {
            canvas.text_centered(1, "No open goals");
            canvas.text_centered(2, "Not valid yet");
        }
    }

    fn draw_tree(&self, canvas: &mut Canvas) {
        let mark = text_width("?").max(text_width(&mcglyph::CHECK.to_string())) + 2;
        for row in 0..CONTENT_ROWS.min(self.tree_list.len().saturating_sub(self.tree.top)) {
            let at = self.tree.top + row;
            let node = &self.tree_list[at];
            let indent = MARGIN + INDENT * node.depth.min(MAX_DEPTH);
            let glyph = match node.standing {
                Standing::Open => Some('?'),
                Standing::Done => Some(mcglyph::CHECK),
                Standing::Partial => None,
            };
            if let Some(glyph) = glyph {
                canvas.text(indent, 1 + row, &glyph.to_string());
            }
            let width = TEXT_WIDTH - (indent - MARGIN) - mark;
            let line = drawn(&node.expr, node.bytes, width, 1);
            let at_row = 1 + row as isize;
            canvas.layout(&line, indent + mark, at_row, at_row..at_row + 1);
            if at == self.tree.at {
                canvas.invert_row(1 + row);
            }
        }
    }

    fn draw_lists(&self, canvas: &mut Canvas) {
        let goal_rows = self.goal_rows();
        let window = 1..1 + CONTENT_ROWS as isize;
        canvas.layout(&self.goal, GUTTER, 1, window);
        let hyps_row = 1 + goal_rows;
        canvas.text(MARGIN, hyps_row, &format!("hyps: {}", self.hyp_list.len()));
        let rows = self.list_rows();
        match self.view {
            View::Hyps => {
                let indent = text_width(&number(self.hyp_list.len())) + 2;
                if self.hyp_list.is_empty() {
                    canvas.text_centered(hyps_row + 1 + rows / 2, "none");
                }
                let shown = rows.min(self.hyps.len().saturating_sub(self.hyp.top));
                for row in 0..shown {
                    let at = self.hyp.top + row;
                    let y = hyps_row + 1 + row;
                    canvas.text(MARGIN, y, &number(at + 1));
                    let (line, y) = (&self.hyps[at], y as isize);
                    canvas.layout(line, MARGIN + indent, y, y..y + 1);
                    if at == self.hyp.at {
                        canvas.invert_row(y as usize);
                    }
                }
            }
            _ => match &self.snap.picks {
                Picks::Hidden | Picks::Unscanned => {}
                Picks::Unknown => canvas.text_centered(hyps_row + 1 + rows / 2, "not known yet"),
                Picks::List(list) if self.held(list) == 0 => {
                    if self.filling.is_none() {
                        canvas.text_centered(hyps_row + 1 + rows / 2, "no candidates");
                    }
                }
                Picks::List(list) => {
                    let shown = rows.min(self.held(list).saturating_sub(self.picks.top));
                    for row in 0..shown {
                        let at = self.picks.top + row;
                        let pick = &list[at];
                        let goals = match pick.mark {
                            Some(mark) => format!("{} +{}", mark.glyph(), pick.new_goals),
                            None => format!("+{}", pick.new_goals),
                        };
                        canvas.list_row(
                            hyps_row + 1 + row,
                            &pick.label,
                            &goals,
                            at == self.picks.at,
                        );
                    }
                }
            },
        }
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas) {
        let lib = &ctx.libs[self.library];
        let right = if self.filling.is_some_and(|(_, mark)| mark) {
            mcglyph::ELLIPSIS.to_string()
        } else {
            format!("{} open", self.snap.open)
        };
        canvas.title(lib.label(self.theorem), &right);
        match (self.view, self.snap.goal) {
            (View::Tree, _) => self.draw_tree(canvas),
            (_, None) => self.draw_finished(canvas),
            _ => self.draw_lists(canvas),
        }
        let [_, _, _, undo, tree] = KEYS;
        let go = match self.tree_list.get(self.tree.at) {
            Some(node) if node.standing == Standing::Open => GO,
            _ => "",
        };
        canvas.soft_keys(match (self.view, self.snap.goal) {
            (View::Tree, _) => [go, "", "", undo, tree],
            (_, None) => ["", "", "", undo, tree],
            (View::Hyps, _) => HYPS_KEYS,
            _ => KEYS,
        });
    }

    pub fn state(&self, ctx: &Ctx) -> State {
        let highlighted = match (&self.snap.picks, self.view) {
            (Picks::List(list), View::Candidates) if self.picks.at < self.held(list) => {
                list.get(self.picks.at)
            }
            _ => None,
        };
        State::Proving {
            label: ctx.libs[self.library].label(self.theorem).to_string(),
            open: self.snap.open,
            goal: self.snap.goal,
            finished: self.snap.finished,
            view: self.view,
            selected: match self.view {
                View::Candidates => self.picks.at,
                View::Hyps => self.hyp.at,
                View::Tree => self.tree.at,
            },
            candidate: highlighted.map(|p| p.label.clone()),
            new_goals: highlighted.map(|p| p.new_goals),
            mark: highlighted.and_then(|p| p.mark).map(Mark::glyph),
            steps: self.editor.steps(),
            replayed: self.editor.replayed(),
            undone: self.editor.undone(),
        }
    }
}
