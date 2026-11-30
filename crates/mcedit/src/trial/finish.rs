use super::Trial;
use crate::error::Error;
use crate::session::Checkpoint;
use mcpack::mm::{Kind, Sym};

/// What the finish after the last step did: assignments tried, fitting or not, and assignments
/// taken back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Finish {
    pub assigns: usize,
    pub backups: usize,
}

/// One unknown of the search and the variable it holds.
struct Level {
    meta: crate::term::MetaId,
    vars: Vec<Sym>,
    next: usize,
    held: Option<Checkpoint>,
}

impl Trial<'_> {
    /// The assigns and back-ups of the finish the last step ran, zero when it ran none.
    pub fn finish(&self) -> Finish {
        self.finish
    }

    /// Sets the cap of assigns the finish may try, in place of `MAX_ASSIGNS`.
    #[doc(hidden)]
    pub fn set_finish_cap(&mut self, cap: usize) {
        self.finish_cap = cap;
    }

    /// With no goal open, gives every unknown left a variable of its typecode. The unknowns go
    /// lowest id first. An unknown tries the theorem's own variables of its typecode in statement
    /// order, then the others in declaration order, and takes the first that breaks no distinct
    /// variable rule; the search then goes on to the next unknown. When no variable fits an
    /// unknown, the search takes back the assignment of the unknown before it and tries that
    /// one's next variable. Every assignment tried counts one assign, fitting or not, and taking
    /// one back counts one back-up. When the search runs out of choices the unknowns stay
    /// unbound. When it would try one assign past the cap it leaves the unknowns unbound and
    /// refuses with `Error::Search`. Nothing is logged and the heap count does not change.
    pub(super) fn bind_unknowns(&mut self) -> Result<(), Error> {
        let mut levels = self.unknown_levels();
        let start = self.session.checkpoint();
        let mut at = 0;
        let mut finish = Finish::default();
        while at < levels.len() {
            let level = &mut levels[at];
            if level.next == level.vars.len() {
                if at == 0 {
                    self.session.rollback(start);
                    break;
                }
                at -= 1;
                finish.backups += 1;
                let held = levels[at]
                    .held
                    .take()
                    .expect("a level below holds a variable");
                self.session.rollback(held);
                continue;
            }
            if finish.assigns == self.finish_cap {
                self.session.rollback(start);
                return Err(Error::Search);
            }
            let var = level.vars[level.next];
            level.next += 1;
            finish.assigns += 1;
            let mark = self.session.checkpoint();
            match self.session.assign(level.meta, var) {
                Ok(outcome) if outcome.violations.is_empty() => {
                    level.held = Some(mark);
                    at += 1;
                    if let Some(above) = levels.get_mut(at) {
                        above.next = 0;
                    }
                }
                _ => self.session.rollback(mark),
            }
        }
        self.finish = finish;
        Ok(())
    }

    /// The unknowns left, lowest id first, each with the variables it tries in order.
    fn unknown_levels(&self) -> Vec<Level> {
        let db = self.session.db();
        let own: Vec<(Sym, Sym)> = db
            .stmt(self.session.theorem())
            .frame
            .hyps
            .iter()
            .map(|&h| db.stmt(h))
            .filter(|h| h.kind == Kind::Float)
            .map(|h| (h.expr[0], h.expr[1]))
            .collect();
        self.session
            .store()
            .unbound()
            .filter_map(|meta| {
                let typecode = self.session.store().meta_typecode(meta)?;
                let mut vars: Vec<Sym> = own
                    .iter()
                    .filter(|p| p.0 == typecode)
                    .map(|p| p.1)
                    .collect();
                for var in self.session.vars().of_typecode(typecode) {
                    if !vars.contains(&var) {
                        vars.push(var);
                    }
                }
                Some(Level {
                    meta,
                    vars,
                    next: 0,
                    held: None,
                })
            })
            .collect()
    }
}
