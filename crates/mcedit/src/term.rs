use mcpack::mm::{Database, StmtId, Sym};
use std::cell::Cell;
use std::collections::HashMap;

pub type TermId = u32;
pub type MetaId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// A variable of the theorem being proved, or a dummy picked for it. It is fixed like a constant.
    Var(Sym),
    /// An unknown that unification or an assignment determines.
    Meta(MetaId),
    /// A syntax axiom applied to one subterm per mandatory hypothesis.
    App(StmtId),
}

#[derive(Clone, Copy, Debug)]
struct Node {
    head: Head,
    start: u32,
    len: u32,
}

#[derive(Clone, Copy, Debug)]
struct Meta {
    typecode: Sym,
    bound: Option<TermId>,
    node: TermId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clash {
    Constructor,
    Occurs,
    Typecode,
    /// A term or metavariable id the store does not hold.
    Unknown,
    /// The step passed the frames or visits cap of a metered store.
    Limit,
}

/// A point to roll the store back to: terms, metavariables and bindings made after it are dropped.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    nodes: u32,
    args: u32,
    metas: u32,
    trail: u32,
}

/// One piece of a flattened term.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Sym(Sym),
    Meta(MetaId),
}

/// High-water marks of the arena, in the units a fixed-memory port has to budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Peak {
    pub nodes: usize,
    pub args: usize,
    pub metas: usize,
}

/// Most term frames a step may hold at once. A frame is one side of a call of `unify`, `occurs`,
/// `same` or a condition scan that reached its term through a bound metavariable, counted along
/// the recursion until that term's last node is done.
pub const MAX_FRAMES: usize = 32;
/// Most visits a step may make. A visit is one call of `unify` on a pair of terms, one call of
/// `occurs` on a term, one call of `same` on a pair of terms, and one condition scan visit; the
/// scan's own definition is on `Session::scan_conditions`. Each counts after the metavariable
/// chains of its terms are followed and before anything is decided about them.
pub const MAX_VISITS: usize = 2048;

/// The most nodes a term may expand to, counting every occurrence of a shared subterm.
pub const MAX_TERM_NODES: usize = 4096;
/// The most levels a term may nest.
pub const MAX_TERM_DEPTH: usize = 128;

/// Terms with metavariables, kept in append-only arenas so that rolling back is a truncation.
pub struct Store<'a> {
    db: &'a Database,
    var_types: HashMap<Sym, Sym>,
    nodes: Vec<Node>,
    args: Vec<TermId>,
    metas: Vec<Meta>,
    trail: Vec<MetaId>,
    peak: Peak,
    meter: Cell<Meter>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Meter {
    on: bool,
    visits: usize,
    frames: usize,
    over: bool,
}

impl<'a> Store<'a> {
    pub fn new(db: &'a Database, var_types: HashMap<Sym, Sym>) -> Self {
        Store {
            db,
            var_types,
            nodes: Vec::new(),
            args: Vec::new(),
            metas: Vec::new(),
            trail: Vec::new(),
            peak: Peak::default(),
            meter: Cell::new(Meter::default()),
        }
    }

    /// Starts counting visits and frames from zero; `unify`, `occurs`, `same` and `visit` refuse
    /// past the caps until `unmeter`.
    pub fn meter(&self) {
        self.meter.set(Meter {
            on: true,
            ..Meter::default()
        });
    }

    /// Stops counting. The visits made stay readable.
    pub fn unmeter(&self) {
        let mut m = self.meter.get();
        m.on = false;
        self.meter.set(m);
    }

    /// Whether the store is counting.
    pub fn metered(&self) -> bool {
        self.meter.get().on
    }

    /// The visits counted since `meter`.
    pub fn visits(&self) -> usize {
        self.meter.get().visits
    }

    /// The most frames held at once since `meter`.
    pub fn frames(&self) -> usize {
        self.meter.get().frames
    }

    /// Whether a count passed a cap since `meter`.
    pub fn over(&self) -> bool {
        self.meter.get().over
    }

    /// Counts one visit made with `frames` frames held. False when a cap is passed, now or
    /// before.
    pub fn visit(&self, frames: usize) -> bool {
        let mut m = self.meter.get();
        if !m.on {
            return true;
        }
        if m.over {
            return false;
        }
        m.visits += 1;
        m.frames = m.frames.max(frames);
        m.over = m.visits > MAX_VISITS || frames > MAX_FRAMES;
        self.meter.set(m);
        !m.over
    }

    fn push(&mut self, head: Head, kids: &[TermId]) -> TermId {
        let start = self.args.len() as u32;
        self.args.extend_from_slice(kids);
        self.nodes.push(Node {
            head,
            start,
            len: kids.len() as u32,
        });
        self.peak.nodes = self.peak.nodes.max(self.nodes.len());
        self.peak.args = self.peak.args.max(self.args.len());
        self.nodes.len() as TermId - 1
    }

    pub fn var(&mut self, var: Sym) -> TermId {
        self.push(Head::Var(var), &[])
    }

    pub fn app(&mut self, syntax: StmtId, kids: &[TermId]) -> TermId {
        self.push(Head::App(syntax), kids)
    }

    /// A fresh unbound metavariable of `typecode`, and the term that stands for it.
    pub fn new_meta(&mut self, typecode: Sym) -> TermId {
        let id = self.metas.len() as MetaId;
        let node = self.push(Head::Meta(id), &[]);
        self.metas.push(Meta {
            typecode,
            bound: None,
            node,
        });
        self.peak.metas = self.peak.metas.max(self.metas.len());
        node
    }

    pub fn peak(&self) -> Peak {
        self.peak
    }

    /// Whether two terms are the same once bound metavariables are followed; an unbound
    /// metavariable is the same only as itself.
    pub fn same(&self, a: TermId, b: TermId) -> bool {
        self.same_at(a, b, 0)
    }

    fn same_at(&self, a: TermId, b: TermId, frames: usize) -> bool {
        let (wa, wb) = (self.walk(a), self.walk(b));
        let frames = frames + usize::from(wa != a) + usize::from(wb != b);
        if !self.visit(frames) {
            return false;
        }
        let (a, b) = (wa, wb);
        if a == b {
            return self.head(a).is_some();
        }
        match (self.head(a), self.head(b)) {
            (Some(Head::Var(x)), Some(Head::Var(y))) => x == y,
            (Some(Head::App(x)), Some(Head::App(y))) if x == y => self
                .children(a)
                .iter()
                .zip(self.children(b))
                .all(|(&p, &q)| self.same_at(p, q, frames)),
            _ => false,
        }
    }

    /// The current sizes of the arenas.
    pub fn len(&self) -> Peak {
        Peak {
            nodes: self.nodes.len(),
            args: self.args.len(),
            metas: self.metas.len(),
        }
    }

    pub fn meta_count(&self) -> usize {
        self.metas.len()
    }

    pub fn meta_term(&self, meta: MetaId) -> Option<TermId> {
        self.metas.get(meta as usize).map(|m| m.node)
    }

    pub fn meta_typecode(&self, meta: MetaId) -> Option<Sym> {
        self.metas.get(meta as usize).map(|m| m.typecode)
    }

    pub fn is_unbound(&self, meta: MetaId) -> bool {
        self.metas
            .get(meta as usize)
            .is_some_and(|m| m.bound.is_none())
    }

    pub fn unbound(&self) -> impl Iterator<Item = MetaId> + '_ {
        (0..self.metas.len() as MetaId).filter(|&m| self.is_unbound(m))
    }

    pub fn mark(&self) -> Mark {
        Mark {
            nodes: self.nodes.len() as u32,
            args: self.args.len() as u32,
            metas: self.metas.len() as u32,
            trail: self.trail.len() as u32,
        }
    }

    /// Whether a metavariable that existed at `mark` was bound since.
    pub fn bound_since(&self, mark: Mark) -> bool {
        self.trail[mark.trail as usize..]
            .iter()
            .any(|&meta| meta < mark.metas)
    }

    pub fn rollback(&mut self, mark: Mark) {
        for meta in self.trail.drain(mark.trail as usize..) {
            self.metas[meta as usize].bound = None;
        }
        self.nodes.truncate(mark.nodes as usize);
        self.args.truncate(mark.args as usize);
        self.metas.truncate(mark.metas as usize);
    }

    /// Follows bound metavariables to the term they stand for.
    ///
    /// Term and metavariable ids are invalidated by `rollback`; the accessors treat an unknown id as
    /// no term rather than panic.
    pub fn walk(&self, mut term: TermId) -> TermId {
        while let Some(Node {
            head: Head::Meta(m),
            ..
        }) = self.nodes.get(term as usize)
        {
            match self.metas[*m as usize].bound {
                Some(next) => term = next,
                None => break,
            }
        }
        term
    }

    pub fn head(&self, term: TermId) -> Option<Head> {
        self.nodes.get(self.walk(term) as usize).map(|n| n.head)
    }

    /// The subterms of a term; its metavariables are not resolved.
    pub fn children(&self, term: TermId) -> &[TermId] {
        match self.nodes.get(self.walk(term) as usize) {
            Some(n) => &self.args[n.start as usize..(n.start + n.len) as usize],
            None => &[],
        }
    }

    pub fn typecode(&self, term: TermId) -> Option<Sym> {
        Some(match self.head(term)? {
            Head::Var(v) => *self.var_types.get(&v)?,
            Head::Meta(m) => self.metas[m as usize].typecode,
            Head::App(s) => self.db.stmt(s).expr[0],
        })
    }

    fn occurs(&self, meta: MetaId, term: TermId, frames: usize) -> Result<bool, Clash> {
        let walked = self.walk(term);
        let frames = frames + usize::from(walked != term);
        if !self.visit(frames) {
            return Err(Clash::Limit);
        }
        match self.head(walked) {
            Some(Head::Meta(m)) => Ok(m == meta),
            Some(Head::App(_)) => {
                for &k in self.children(walked) {
                    if self.occurs(meta, k, frames)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    pub fn bind(&mut self, meta: MetaId, term: TermId) -> Result<(), Clash> {
        self.bind_at(meta, term, 0)
    }

    fn bind_at(&mut self, meta: MetaId, term: TermId, frames: usize) -> Result<(), Clash> {
        let wanted = self.meta_typecode(meta).ok_or(Clash::Unknown)?;
        match self.typecode(term) {
            None => return Err(Clash::Unknown),
            Some(t) if t != wanted => return Err(Clash::Typecode),
            Some(_) => {}
        }
        if self.occurs(meta, term, frames)? {
            return Err(Clash::Occurs);
        }
        self.metas[meta as usize].bound = Some(term);
        self.trail.push(meta);
        Ok(())
    }

    /// First-order unification. On failure the bindings made so far stay; roll back to a mark.
    pub fn unify(&mut self, a: TermId, b: TermId) -> Result<(), Clash> {
        self.unify_at(a, b, 0)
    }

    fn unify_at(&mut self, a: TermId, b: TermId, frames: usize) -> Result<(), Clash> {
        let (wa, wb) = (self.walk(a), self.walk(b));
        let frames = frames + usize::from(wa != a) + usize::from(wb != b);
        let (a, b) = (wa, wb);
        let (Some(&na), Some(&nb)) = (self.nodes.get(a as usize), self.nodes.get(b as usize))
        else {
            return Err(Clash::Unknown);
        };
        if !self.visit(frames) {
            return Err(Clash::Limit);
        }
        if a == b {
            return Ok(());
        }
        match (na.head, nb.head) {
            (Head::Meta(m), _) => self.bind_at(m, b, frames),
            (_, Head::Meta(m)) => self.bind_at(m, a, frames),
            (Head::Var(x), Head::Var(y)) if x == y => Ok(()),
            (Head::App(x), Head::App(y)) if x == y => {
                for i in 0..na.len {
                    let ka = self.args[(na.start + i) as usize];
                    let kb = self.args[(nb.start + i) as usize];
                    self.unify_at(ka, kb, frames)?;
                }
                Ok(())
            }
            _ => Err(Clash::Constructor),
        }
    }

    /// Whether `term` expands to at most `MAX_TERM_NODES` nodes within `MAX_TERM_DEPTH` levels. The
    /// walk stops at the first excess, so it takes at most `MAX_TERM_NODES` steps whatever the sharing.
    pub fn in_bounds(&self, term: TermId) -> bool {
        let mut budget = MAX_TERM_NODES;
        self.bounded(term, 1, &mut budget)
    }

    fn bounded(&self, term: TermId, depth: usize, budget: &mut usize) -> bool {
        if depth > MAX_TERM_DEPTH || *budget == 0 {
            return false;
        }
        *budget -= 1;
        let term = self.walk(term);
        match self.nodes.get(term as usize) {
            Some(Node {
                head: Head::App(_), ..
            }) => self
                .children(term)
                .iter()
                .all(|&k| self.bounded(k, depth + 1, budget)),
            _ => true,
        }
    }

    pub fn is_ground(&self, term: TermId) -> bool {
        let term = self.walk(term);
        match self.head(term) {
            Some(Head::Var(_)) => true,
            Some(Head::App(_)) => self.children(term).iter().all(|&k| self.is_ground(k)),
            _ => false,
        }
    }

    /// Adds the variables of a term to `out`, once each.
    pub fn variables(&self, term: TermId, out: &mut Vec<Sym>) {
        let term = self.walk(term);
        match self.head(term) {
            Some(Head::Var(v)) => {
                if !out.contains(&v) {
                    out.push(v);
                }
            }
            Some(Head::App(_)) => {
                for &k in self.children(term) {
                    self.variables(k, out);
                }
            }
            _ => {}
        }
    }

    /// The term as symbols, a syntax axiom written out with its subterms in place of its variables.
    pub fn pieces(&self, term: TermId, out: &mut Vec<Piece>) {
        let term = self.walk(term);
        match self.head(term) {
            Some(Head::Var(v)) => out.push(Piece::Sym(v)),
            Some(Head::Meta(m)) => out.push(Piece::Meta(m)),
            Some(Head::App(s)) => {
                let stmt = self.db.stmt(s);
                let kids = self.children(term).to_vec();
                for &sym in &stmt.expr[1..] {
                    let slot = if self.db.syms[sym as usize].is_var {
                        stmt.frame
                            .hyps
                            .iter()
                            .position(|&h| self.db.stmt(h).expr[1] == sym)
                    } else {
                        None
                    };
                    match slot {
                        Some(i) => self.pieces(kids[i], out),
                        None => out.push(Piece::Sym(sym)),
                    }
                }
            }
            None => {}
        }
    }

    /// The term in Metamath notation with unbound metavariables written `?n`; nothing for an unknown id.
    pub fn show(&self, term: TermId) -> Option<String> {
        self.head(term)?;
        let mut pieces = Vec::new();
        self.pieces(term, &mut pieces);
        let words: Vec<String> = pieces
            .iter()
            .map(|p| match *p {
                Piece::Sym(s) => self.db.syms[s as usize].name.clone(),
                Piece::Meta(m) => format!("?{m}"),
            })
            .collect();
        Some(words.join(" "))
    }
}
