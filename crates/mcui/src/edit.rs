//! The proof editor behind the proving screen: a logged trial opened from its saved bytes, one
//! step at a time, and what the screen shows of it afterwards.

use crate::data::{Lib, PROVABLE};
use crate::expr::{Expr, Shape};
use crate::proofs::{Model, SavedProof};
use crate::status::Mark;
use mcedit::{Act, Candidates, Error, GoalId, Head, Saved, Session, TermId, Trial};
use mcpack::mm::StmtId;
use std::collections::{HashMap, HashSet};

/// What a trial starts from.
pub enum Start<'a> {
    New,
    /// The variable of the theorem is archived, so its bytes are not read.
    Archived,
    Saved(&'a SavedProof),
}

/// The notice for a variable that is archived.
pub(crate) const ARCHIVED: &str = "Unarchive it first";
/// The notice for a saved proof written against another library.
pub(crate) const LIBRARY_CHANGED: &str = "the library has changed";
/// The notice for a saved proof that is not one of this version.
pub(crate) const DAMAGED: &str = "the saved proof is damaged";

/// Candidates listed for one goal.
const CANDIDATES: usize = 200;

pub struct Pick {
    pub assertion: StmtId,
    pub label: String,
    /// The goals applying it would leave once those equal to a hypothesis are closed.
    pub new_goals: usize,
    /// The mark of an assertion no step may use, none for one that may be applied.
    pub mark: Option<Mark>,
}

pub enum Picks {
    /// The goal is still a bare unknown, so every assertion would fit.
    Unknown,
    /// No search was made, so there is nothing to draw.
    Hidden,
    /// The goal's term is past what the calculator holds for a search, so its list is empty and drawn blank.
    Unscanned,
    List(Vec<Pick>),
}

pub struct Hyp {
    pub id: StmtId,
    pub expr: Expr,
    /// The bytes of its term as the engine writes it.
    pub bytes: usize,
}

/// How a goal of the tree stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The goal itself is open.
    Open,
    /// Applied, with an open goal somewhere beneath it.
    Partial,
    /// Nothing at or below it is open.
    Done,
}

/// One goal of the tree.
pub struct Node {
    pub goal: GoalId,
    pub depth: usize,
    pub standing: Standing,
    pub expr: Expr,
    /// The bytes of its term as the engine writes it.
    pub bytes: usize,
}

/// What the screen shows of the goal on screen.
pub struct Snap {
    /// The goal on screen, none once nothing is open.
    pub goal: Option<GoalId>,
    pub open: usize,
    /// Nothing is open and no unknown is left.
    pub finished: bool,
    pub goal_expr: Option<Expr>,
    /// The bytes of the goal's term as the engine writes it.
    pub goal_bytes: Option<usize>,
    pub picks: Picks,
}

/// A live trial on one theorem: the steps its log holds, each key press that changes it one
/// group, and what the screen needs of it.
pub struct Editor {
    trial: Trial<'static>,
    lead: Vec<String>,
    /// Steps replayed to rebuild the trial when it was opened.
    replayed: usize,
    /// Steps Undo has replayed since.
    undone: usize,
    /// The assertions no step may use, with the mark the list shows beside each.
    barred: HashMap<StmtId, Mark>,
    /// Whether the candidates are searched.
    search: bool,
}

const TOO_LARGE: &str = "Its proof is too large";
pub(crate) const TOO_MANY_UNKNOWNS: &str = "Too many unknowns are left";
const DISTINCT: &str = "It breaks a distinct variable rule";
const UNCHECKED: &str = "It has not been checked";
const FAILED: &str = "It failed its check";

/// The assertions no step may use: every theorem whose mark is unchecked or failed, which a
/// theorem the kernel rejects is. An axiom is never barred.
fn barred(lib: &Lib) -> HashMap<StmtId, Mark> {
    (0..lib.len())
        .filter(|&i| lib.is_theorem(i))
        .filter_map(|i| match lib.mark(i) {
            mark @ (Mark::Unchecked | Mark::Failed) => Some((lib.stmt_of(i)?, mark)),
            _ => None,
        })
        .collect()
}

/// The theorems the kernel rejects.
fn rejected(lib: &Lib) -> HashSet<StmtId> {
    (0..lib.len())
        .filter(|&i| lib.unproved(i))
        .filter_map(|i| lib.stmt_of(i))
        .collect()
}

/// Whether some step of `trial` applies an assertion of `rejected`.
fn rests_on(trial: &Trial<'_>, rejected: &HashSet<StmtId>) -> bool {
    trial
        .log()
        .iter()
        .any(|l| matches!(l.step.act, Act::Apply(a) if rejected.contains(&a)))
}

impl Editor {
    /// A trial on theorem `theorem` of `lib`: a new one, or the one `from` holds. Also gives the
    /// goal that was on screen when it was saved. `model` says whether the finish runs, whether
    /// `snap` searches candidates and in what order they are listed.
    ///
    /// When the finish of the saved proof's last step needs more assigns than the cap, the proof
    /// opens without its last group, on the goal that group began on, and the third value is the
    /// title of the notice to show: "Apply", or "Use" when the last step was a close.
    pub fn start(
        lib: &Lib,
        theorem: usize,
        from: Start,
        model: Model,
    ) -> Result<(Editor, Option<GoalId>, Option<&'static str>), &'static str> {
        if !lib.is_theorem(theorem) {
            return Err("an axiom has no proof");
        }
        if !crate::caps::within(&lib.statement(theorem).all()) {
            return Err("its statement is too large");
        }
        let catalog = lib.catalog().ok_or("the library does not export")?;
        if lib
            .statement(theorem)
            .conclusion
            .lead
            .first()
            .map(String::as_str)
            != Some(PROVABLE)
        {
            return Err("it proves a syntax statement");
        }
        let id = lib.stmt_of(theorem).ok_or("the library does not export")?;
        let mut cut = None;
        let (mut trial, screen) = match from {
            Start::Archived => return Err(ARCHIVED),
            Start::Saved(saved) => {
                let bytes = Trial::saved_steps(&saved.bytes);
                match Trial::open_with(catalog.clone(), bytes, model.finish) {
                    Err(Error::Saved(Saved::Replay(at, why)))
                        if *why == Error::Search && Trial::saved_count(bytes) == Some(at + 1) =>
                    {
                        let dropped = Trial::saved_cut(bytes).ok_or(DAMAGED)?;
                        cut = Some(if dropped.close { "Use" } else { "Apply" });
                        let (trial, _) = Trial::open_with(catalog, &dropped.bytes, model.finish)
                            .map_err(|_| DAMAGED)?;
                        (trial, Some(dropped.goal))
                    }
                    other => other.map_err(|e| match e {
                        Error::Saved(Saved::Library) => LIBRARY_CHANGED,
                        Error::Cap(_) | Error::TooLarge => "its statement is too large",
                        _ => DAMAGED,
                    })?,
                }
            }
            Start::New => {
                let mut trial = Trial::start(catalog, id).map_err(|e| match e {
                    Error::Cap(_) | Error::TooLarge => "its statement is too large",
                    _ => "it proves a syntax statement",
                })?;
                trial.set_finish(model.finish);
                (trial, None)
            }
        };
        if trial.session().theorem() != id {
            return Err("the saved proof is for another theorem");
        }
        if rests_on(&trial, &rejected(lib)) {
            return Err("the saved proof uses a theorem that failed its check");
        }
        let barred = barred(lib);
        trial.bar(barred.keys().copied());
        let editor = Editor {
            replayed: trial.log().len(),
            trial,
            lead: lib.statement(theorem).conclusion.lead.clone(),
            undone: 0,
            barred,
            search: model.search,
        };
        Ok((editor, screen, cut))
    }

    /// Steps in force.
    pub fn steps(&self) -> usize {
        self.trial.log().len()
    }

    /// Steps replayed to open the screen.
    pub fn replayed(&self) -> usize {
        self.replayed
    }

    /// Steps replayed by every Undo since the screen opened.
    pub fn undone(&self) -> usize {
        self.undone
    }

    /// The saved form, with `on_screen` as the goal to come back to.
    pub fn save(&self, on_screen: Option<GoalId>) -> Vec<u8> {
        self.trial.save(on_screen)
    }

    pub fn hyps(&self) -> Vec<Hyp> {
        self.trial
            .session()
            .hypotheses()
            .iter()
            .map(|&(id, term)| Hyp {
                id,
                expr: self.expr(term),
                bytes: self.term_bytes(term),
            })
            .collect()
    }

    /// The bytes the engine writes for a term: one for each node, a variable included, and two for an unbound unknown.
    fn term_bytes(&self, term: TermId) -> usize {
        let store = self.trial.session().store();
        match store.head(term) {
            Some(Head::Meta(_)) => 2,
            Some(Head::App(_)) => {
                1 + store
                    .children(term)
                    .iter()
                    .map(|&kid| self.term_bytes(kid))
                    .sum::<usize>()
            }
            _ => 1,
        }
    }

    fn expr(&self, term: TermId) -> Expr {
        Expr::build(self.lead.clone(), &self.shape(term))
    }

    fn shape(&self, term: TermId) -> Shape {
        let session = self.trial.session();
        let (store, db) = (session.store(), session.db());
        match store.head(term) {
            Some(Head::Var(var)) => Shape::leaf(&db.syms[var as usize].name),
            Some(Head::Meta(meta)) => Shape::leaf(&format!("?{meta}")),
            Some(Head::App(syntax)) => {
                let stmt = db.stmt(syntax);
                let kids = store.children(term);
                let parts = stmt.expr[1..]
                    .iter()
                    .map(|&sym| {
                        let slot = db.syms[sym as usize]
                            .is_var
                            .then(|| {
                                stmt.frame
                                    .hyps
                                    .iter()
                                    .position(|&h| db.stmt(h).expr[1] == sym)
                            })
                            .flatten();
                        match slot {
                            Some(i) => self.shape(kids[i]),
                            None => Shape::tok(&db.syms[sym as usize].name),
                        }
                    })
                    .collect();
                Shape::node(parts)
            }
            None => Shape::leaf("?"),
        }
    }

    /// Why a step on `assertion` was refused, as the notice says it.
    fn refusal(&self, error: &Error, assertion: Option<StmtId>) -> &'static str {
        match error {
            Error::Unify(_) => "No match",
            Error::GoalNotOpen | Error::NoSuchGoal => "That goal is not open",
            Error::Cap(_) | Error::TooLarge => TOO_LARGE,
            Error::Search => TOO_MANY_UNKNOWNS,
            Error::Distinct(_) => DISTINCT,
            Error::BareUnknown => "Not known yet",
            Error::NothingToUndo => "Nothing to undo",
            Error::Barred => match assertion.and_then(|a| self.barred.get(&a)) {
                Some(Mark::Unchecked) => UNCHECKED,
                _ => FAILED,
            },
            _ => "Refused",
        }
    }

    pub fn apply(&mut self, goal: GoalId, assertion: StmtId) -> Result<(), &'static str> {
        let done = self.trial.apply(goal, assertion);
        done.map(drop)
            .map_err(|e| self.refusal(&e, Some(assertion)))
    }

    pub fn close(&mut self, goal: GoalId, hyp: StmtId) -> Result<(), &'static str> {
        let done = self.trial.close(goal, hyp);
        done.map_err(|e| self.refusal(&e, None))
    }

    /// Takes back the last group and returns the goal it started on.
    pub fn undo(&mut self) -> Result<Option<GoalId>, &'static str> {
        let goal = self.trial.undo().map_err(|e| self.refusal(&e, None))?;
        self.undone += self.trial.log().len();
        Ok(Some(goal))
    }

    /// The goal on screen and what depends on it: `goal` when it is open, else the one after
    /// `after`, else the first open goal.
    pub fn snap(&mut self, goal: Option<GoalId>, after: Option<GoalId>) -> Snap {
        let session = self.trial.session();
        let open = session
            .tree_order()
            .iter()
            .filter(|o| session.is_open(o.0))
            .count();
        let goal = goal
            .filter(|&g| session.is_open(g))
            .or_else(|| self.trial.following(after));
        let picks = match goal {
            Some(_) if !self.search => Picks::Hidden,
            Some(g)
                if self.term_bytes(self.trial.session().goal(g).expect("open goal").term)
                    > crate::caps::MAX_TERM_BYTES =>
            {
                Picks::Unscanned
            }
            Some(g) => match self.trial.candidates(g, CANDIDATES) {
                Ok(Candidates::List(found)) => Picks::List(
                    found
                        .iter()
                        .map(|c| Pick {
                            assertion: c.assertion,
                            label: self.trial.session().db().stmt(c.assertion).label.clone(),
                            new_goals: c.new_goals,
                            mark: self.barred.get(&c.assertion).copied(),
                        })
                        .collect(),
                ),
                _ => Picks::Unknown,
            },
            None => Picks::List(Vec::new()),
        };
        Snap {
            goal,
            open,
            finished: self.trial.finished(),
            goal_expr: goal
                .map(|g| self.expr(self.trial.session().goal(g).expect("open goal").term)),
            goal_bytes: goal
                .map(|g| self.term_bytes(self.trial.session().goal(g).expect("open goal").term)),
            picks,
        }
    }

    /// The whole goal tree in order.
    pub fn tree(&self) -> Vec<Node> {
        let session = self.trial.session();
        outline(session)
            .into_iter()
            .map(|(goal, depth, standing)| {
                let term = session.goal(goal).expect("goals in the tree exist").term;
                Node {
                    goal,
                    depth,
                    standing,
                    expr: self.expr(term),
                    bytes: self.term_bytes(term),
                }
            })
            .collect()
    }
}

/// The goals of `session` in tree order, each with its depth and how it stands.
#[doc(hidden)]
pub fn outline(session: &Session<'_>) -> Vec<(GoalId, usize, Standing)> {
    let order = session.tree_order();
    let mut has_open = vec![false; session.goal_count()];
    for &(g, _) in order.iter().rev() {
        has_open[g as usize] =
            session.is_open(g) || session.children(g).any(|k| has_open[k as usize]);
    }
    order
        .iter()
        .map(|&(g, depth)| {
            let standing = match (session.is_open(g), has_open[g as usize]) {
                (true, _) => Standing::Open,
                (false, true) => Standing::Partial,
                (false, false) => Standing::Done,
            };
            (g, depth, standing)
        })
        .collect()
}

#[cfg(test)]
mod tests;
