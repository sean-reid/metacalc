use super::{Ctx, Idle, Nav, Screen, State, notice::Notice, reveal, step, theorem::Theorem};
use crate::canvas::{
    CONTENT_ROWS, Canvas, GUTTER, MARGIN, STATEMENT_WIDTH, TEXT_WIDTH, text_width,
};
use crate::caps::{statement_within, subgoals_within};
use crate::data::{By, Goals, Lib};
use crate::expr::Expr;
use crate::fold::{Folds, Layout, fit_one, fitted, layout};
use crate::key::Key;
use crate::status::Mark;

/// The labels of the five keys.
pub(crate) const KEYS: [&str; 5] = ["Fold", "Up", "Thm", "", ""];

/// Rows the goal may take before it is folded.
const GOAL_ROWS: usize = 3;

/// One node of a theorem's goal tree: the goal, how it was proved, and its subgoals.
pub struct Proof {
    library: usize,
    theorem: usize,
    /// Built when the screen first settles.
    goals: Option<Goals>,
    path: Vec<usize>,
    /// The subgoal the highlight is on.
    selected: usize,
    /// Whether the cursor is on the goal itself rather than a subgoal.
    on_goal: bool,
    /// The first display row shown: the goal, the line saying how it was proved, then the subgoals.
    scroll: usize,
    full: bool,
    by: By,
    goal: Layout,
    subgoals: Vec<(Layout, usize)>,
    /// The node is chosen and its view is not built: the screen shows its title alone until idle.
    pending: bool,
    /// The subgoal a Left came from, which the node's view selects once it is built.
    came_from: Option<usize>,
}

fn number(n: usize) -> String {
    format!("{n}.")
}

/// The goal's rows: fitted to `GOAL_ROWS` and clipped, or every row when `full`; an ellipsis alone
/// when the goal is past a cap of one statement.
pub fn goal_layout(goal: &Expr, full: bool) -> Layout {
    if !statement_within(goal) {
        return layout(goal, &Folds::none(goal), STATEMENT_WIDTH).clipped(STATEMENT_WIDTH, 0);
    }
    if full {
        return layout(goal, &Folds::none(goal), STATEMENT_WIDTH);
    }
    let folds = fit_one(goal, STATEMENT_WIDTH, GOAL_ROWS);
    layout(goal, &folds, STATEMENT_WIDTH).clipped(STATEMENT_WIDTH, GOAL_ROWS)
}

/// The subgoals' rows with the indent that follows their numbers: the ones the caps take fitted to
/// one line, the others as an ellipsis alone, still entered like the rest.
pub fn subgoal_layouts(goal: &Expr, subgoals: &[Expr]) -> Vec<(Layout, usize)> {
    let indent = text_width(&number(subgoals.len())) + 2;
    let width = TEXT_WIDTH - indent;
    let taken = subgoals_within(goal, subgoals);
    subgoals
        .iter()
        .enumerate()
        .map(|(k, expr)| {
            let layout = if k < taken {
                fitted(expr, width, 1)
            } else {
                layout(expr, &Folds::none(expr), width).clipped(width, 0)
            };
            (layout, indent)
        })
        .collect()
}

impl Proof {
    /// The screen of theorem `index`, pending: nothing is read until the first idle.
    pub fn open(library: usize, index: usize) -> Screen {
        Screen::Proof(Proof {
            library,
            theorem: index,
            goals: None,
            path: Vec::new(),
            selected: 0,
            on_goal: false,
            scroll: 0,
            full: false,
            by: By::Hypothesis(0),
            goal: Layout::empty(),
            subgoals: Vec::new(),
            pending: true,
            came_from: None,
        })
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.pending
    }

    fn lib<'a>(&self, ctx: &'a Ctx) -> &'a Lib {
        &ctx.libs[self.library]
    }

    fn goals(&self) -> &Goals {
        self.goals.as_ref().expect("a settled screen has its goals")
    }

    /// The node's place in reading order, from 1.
    fn place(&self) -> u64 {
        self.goals
            .as_ref()
            .map_or(1, |goals| goals.position(&self.path))
    }

    /// Builds what the screen shows for the node the path points at.
    fn refresh(&mut self, ctx: &Ctx) {
        self.rebuild(ctx);
        self.selected = self.selected.min(self.subgoals.len().saturating_sub(1));
        self.on_goal = self.subgoals.is_empty();
        self.scroll = 0;
        self.follow();
    }

    /// Builds the view the pending screen waits for. A theorem the walk refuses gives a notice in
    /// the screen's place.
    pub fn idle(&mut self, ctx: &Ctx) -> Idle {
        if !self.pending {
            return Idle::Nothing;
        }
        if self.goals.is_none() {
            match self.lib(ctx).goals(self.theorem) {
                Ok(goals) => self.goals = Some(goals),
                Err(why) => return Idle::Replace(Box::new(Notice::screen("Proof", &[why]))),
            }
        }
        self.refresh(ctx);
        if let Some(came_from) = self.came_from.take() {
            self.selected = came_from.min(self.subgoals.len().saturating_sub(1));
            self.on_goal = self.subgoals.is_empty();
            self.follow();
        }
        self.pending = false;
        Idle::Redrawn
    }

    /// Rows of the goal, the line saying how it was proved, and the subgoals.
    fn rows(&self) -> usize {
        self.goal.rows() + 1 + self.subgoals.len()
    }

    /// Moves the view to the highlighted subgoal; a view on the goal stays where it is.
    fn follow(&mut self) {
        if !self.on_goal {
            let highlighted = self.goal.rows() + 1 + self.selected;
            self.scroll = reveal(self.scroll, highlighted, CONTENT_ROWS);
        }
        self.scroll = self.scroll.min(self.rows().saturating_sub(CONTENT_ROWS));
    }

    /// Lays out the node again, leaving the cursor where it is.
    fn rebuild(&mut self, ctx: &Ctx) {
        let node = self.goals().node(&self.path);
        let view = self.lib(ctx).view(self.goals(), &node);
        self.by = view.by;
        self.goal = goal_layout(&view.goal, self.full);
        self.subgoals = subgoal_layouts(&view.goal, &view.subgoals);
    }

    pub fn press(&mut self, ctx: &Ctx, key: Key) -> Nav {
        if self.pending {
            match key {
                Key::Clear => return Nav::Pop,
                Key::Left | Key::F2 => self.up(),
                _ => {}
            }
            return Nav::Stay;
        }
        match key {
            Key::Up | Key::Down => {
                if self.on_goal {
                    let by_shown = self.scroll + CONTENT_ROWS > self.goal.rows();
                    if key == Key::Up {
                        self.scroll = self.scroll.saturating_sub(1);
                    } else if !by_shown {
                        self.scroll += 1;
                    } else if !self.subgoals.is_empty() {
                        self.on_goal = false;
                    }
                } else if key == Key::Up && self.selected == 0 {
                    self.on_goal = true;
                } else {
                    self.selected = step(self.selected, self.subgoals.len(), key, 1);
                }
                self.follow();
            }
            Key::Enter | Key::Right => {
                if !self.on_goal && self.selected < self.subgoals.len() {
                    self.path.push(self.selected);
                    self.selected = 0;
                    self.pending = true;
                }
            }
            Key::Left | Key::F2 => self.up(),
            Key::F1 => {
                self.full = !self.full;
                self.rebuild(ctx);
                self.scroll = 0;
                self.follow();
            }
            Key::F3 => {
                if let By::Assertion(i) = self.by {
                    return Nav::push(Theorem::open(ctx, self.library, i));
                }
            }
            Key::Clear => return Nav::Pop,
            _ => {}
        }
        Nav::Stay
    }

    /// Goes to the parent node, remembering the subgoal it came from.
    fn up(&mut self) {
        if let Some(came_from) = self.path.pop() {
            self.came_from = Some(came_from);
            self.pending = true;
        }
    }

    pub fn draw(&self, ctx: &Ctx, canvas: &mut Canvas) {
        let lib = self.lib(ctx);
        let theorem = lib.label(self.theorem);
        let mark = lib.mark(self.theorem).glyph();
        if self.pending {
            let busy = if ctx.busy {
                format!(" {}", mcglyph::ELLIPSIS)
            } else {
                String::new()
            };
            canvas.title(theorem, &format!("{mark}{busy}"));
            canvas.soft_keys(KEYS);
            return;
        }
        let place = format!(
            "{mark} {}/{}",
            capped(self.place()),
            capped(self.goals().total())
        );
        canvas.title(theorem, &place);
        let top = self.scroll as isize;
        let window = 1..1 + CONTENT_ROWS as isize;
        let at = |display: usize| 1 + display as isize - top;
        canvas.layout(&self.goal, GUTTER, at(0), window.clone());
        if self.on_goal && window.contains(&at(0)) {
            canvas.marker(at(0) as usize);
        }
        let by_row = self.goal.rows();
        if window.contains(&at(by_row)) {
            let (left, mark) = match self.by {
                By::Hypothesis(n) => (format!("by hyp {n}"), None),
                By::Assertion(i) => (format!("by {}", lib.label(i)), Some(lib.mark(i))),
            };
            let right = mark.map_or(String::new(), |m: Mark| m.glyph().to_string());
            canvas.list_row(at(by_row) as usize, &left, &right, false);
        }
        for (k, (sub, indent)) in self.subgoals.iter().enumerate() {
            let row = at(by_row + 1 + k);
            if !window.contains(&row) {
                continue;
            }
            canvas.text(MARGIN, row as usize, &number(k + 1));
            canvas.layout(sub, MARGIN + indent, row, row..row + 1);
            if k == self.selected && !self.on_goal {
                canvas.invert_row(row as usize);
            }
        }
        canvas.soft_keys(KEYS);
    }

    pub fn state(&self, ctx: &Ctx) -> State {
        State::Proof {
            label: self.lib(ctx).label(self.theorem).to_string(),
            path: self.path.clone(),
            place: self.place(),
            pending: self.pending,
            selected: self.selected,
            on_goal: self.on_goal,
            scroll: self.scroll,
        }
    }
}

/// A count as the title shows it: whole up to five digits, then `99999+`.
fn capped(n: u64) -> String {
    if n > 99_999 {
        "99999+".to_string()
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Shape;

    #[test]
    fn counts_show_whole_up_to_five_digits() {
        assert_eq!(capped(7), "7");
        assert_eq!(capped(99_999), "99999");
        assert_eq!(capped(100_000), "99999+");
        assert_eq!(capped(u64::MAX), "99999+");
    }

    /// A statement of `tokens` tokens with its typecode and `nodes` subexpressions.
    fn stmt(tokens: usize, nodes: usize) -> Expr {
        let mut parts: Vec<Shape> = (1..nodes).map(|_| Shape::leaf("x")).collect();
        parts.extend((0..tokens - nodes).map(|_| Shape::tok("c")));
        let expr = Expr::build(vec!["|-".to_string()], &Shape::node(parts));
        assert_eq!((expr.tokens().len(), expr.len()), (tokens, nodes));
        expr
    }

    /// How many of the subgoals the view takes, and that each one left out is an ellipsis alone on
    /// one row and each one taken is what `fitted` gives.
    fn taken(goal: &Expr, subgoals: &[Expr]) -> usize {
        let layouts = subgoal_layouts(goal, subgoals);
        assert_eq!(layouts.len(), subgoals.len());
        let taken = layouts
            .iter()
            .zip(subgoals)
            .take_while(|((layout, indent), expr)| {
                *layout == fitted(expr, TEXT_WIDTH - indent, 1) && layout.rows() == 1
            })
            .count();
        let count = subgoals_within(goal, subgoals);
        for ((layout, indent), expr) in layouts.iter().zip(subgoals).skip(count) {
            let width = TEXT_WIDTH - indent;
            let alone = layout_of(expr, width).clipped(width, 0);
            assert_eq!(*layout, alone);
            assert_eq!(layout.rows(), 1);
        }
        assert!(taken >= count, "a taken subgoal is fitted");
        count
    }

    fn layout_of(expr: &Expr, width: usize) -> Layout {
        layout(expr, &Folds::none(expr), width)
    }

    #[test]
    fn a_view_at_the_node_cap_takes_every_subgoal_and_one_node_over_leaves_the_last_out() {
        let goal = stmt(130, 128);
        assert_eq!(taken(&goal, &[stmt(130, 128), stmt(130, 128)]), 2);
        assert_eq!(taken(&goal, &[stmt(130, 128), stmt(131, 129)]), 1);
    }

    #[test]
    fn a_view_at_768_tokens_takes_every_subgoal_and_one_token_over_leaves_the_last_out() {
        let goal = stmt(255, 3);
        let big = || stmt(255, 3);
        assert_eq!(taken(&goal, &[big(), big(), stmt(3, 1)]), 3);
        assert_eq!(taken(&goal, &[big(), big(), stmt(4, 1)]), 2);
    }

    #[test]
    fn the_goal_and_thirty_one_subgoals_are_thirty_two_statements_and_a_thirty_second_subgoal_is_left_out()
     {
        let goal = stmt(2, 1);
        let subs = |n: usize| -> Vec<Expr> { (0..n).map(|_| stmt(2, 1)).collect() };
        assert_eq!(taken(&goal, &subs(31)), 31);
        assert_eq!(taken(&goal, &subs(32)), 31);
    }

    #[test]
    fn a_later_smaller_subgoal_that_would_have_fit_is_left_out_with_the_one_before_it() {
        let goal = stmt(130, 128);
        let small = stmt(2, 1);
        let alone = [&goal, &small];
        assert!(crate::caps::within(&alone));
        let subs = [stmt(130, 128), stmt(131, 129), small];
        assert_eq!(taken(&goal, &subs), 1);
    }

    #[test]
    fn a_goal_over_a_cap_alone_is_an_ellipsis_and_the_subgoals_are_taken_without_it() {
        let goal = stmt(256, 3);
        assert_eq!(taken(&goal, &[stmt(2, 1)]), 1);
        assert_eq!(taken(&goal, &[stmt(255, 3), stmt(255, 3), stmt(255, 3)]), 3);
        assert_eq!(taken(&goal, &[stmt(255, 3), stmt(255, 3), stmt(256, 3)]), 2);
    }

    /// Whether the goal is drawn as an ellipsis alone on one row.
    fn ellipsis_only(goal: &Expr, full: bool) -> bool {
        let alone = layout_of(goal, STATEMENT_WIDTH).clipped(STATEMENT_WIDTH, 0);
        goal_layout(goal, full) == alone
    }

    #[test]
    fn a_goal_is_an_ellipsis_alone_from_256_tokens_or_256_nodes_and_drawn_below() {
        for full in [false, true] {
            assert!(!ellipsis_only(&stmt(255, 3), full), "255 tokens {full}");
            assert!(ellipsis_only(&stmt(256, 3), full), "256 tokens {full}");
            assert!(!ellipsis_only(&stmt(255, 255), full), "255 nodes {full}");
            assert!(ellipsis_only(&stmt(256, 256), full), "256 nodes {full}");
            assert_eq!(goal_layout(&stmt(256, 256), full).rows(), 1);
        }
    }
}
