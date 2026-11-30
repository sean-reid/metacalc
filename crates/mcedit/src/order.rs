use crate::catalog::Catalog;
use mcpack::mm::{Kind, StmtId, Tree};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;

/// The provable assertions in section order, and where each run of one top syntax axiom lies.
pub(crate) struct Order {
    list: Vec<StmtId>,
    runs: HashMap<StmtId, Range<usize>>,
    bare: Range<usize>,
}

/// The syntax nodes of a tree, variables not counted.
fn size(cat: &Catalog, tree: &Tree) -> usize {
    if cat.db.stmt(tree.stmt).kind == Kind::Float {
        return 0;
    }
    1 + tree.children.iter().map(|c| size(cat, c)).sum::<usize>()
}

impl Order {
    fn build(cat: &Catalog) -> Order {
        let provable: Vec<_> = cat.grammar.provable().collect();
        let mut keyed = Vec::new();
        for (number, &id) in (0..).zip(&cat.assertions) {
            if !provable.contains(&cat.db.stmt(id).expr[0]) {
                continue;
            }
            let Ok(parsed) = cat.parsed(id) else { continue };
            let top = parsed.conclusion.stmt;
            let bare = cat.db.stmt(top).kind == Kind::Float;
            let key = if bare {
                (true, 0, Reverse(0), number)
            } else {
                (false, top, Reverse(size(cat, &parsed.conclusion)), number)
            };
            keyed.push((key, id));
        }
        keyed.sort_unstable();
        let mut runs: HashMap<StmtId, Range<usize>> = HashMap::new();
        let mut bare = 0..0;
        for (at, &((is_bare, top, _, _), _)) in keyed.iter().enumerate() {
            let range = if is_bare {
                &mut bare
            } else {
                runs.entry(top).or_insert(at..at)
            };
            if range.end == range.start {
                range.start = at;
            }
            range.end = at + 1;
        }
        Order {
            list: keyed.into_iter().map(|(_, id)| id).collect(),
            runs,
            bare,
        }
    }
}

impl Catalog<'_> {
    fn order(&self) -> &Order {
        self.order.get_or_init(|| Order::build(self))
    }

    /// Every provable assertion, as a library section would hold them. The first key is the top
    /// syntax axiom of the conclusion, in database order of the axioms. Within one axiom the
    /// larger conclusion comes first, size being the syntax nodes of its tree with variables not
    /// counted, and a tie goes to the lower assertion number. A conclusion that is a bare
    /// variable has size 0 and fits every goal; those come last as a run of their own, lowest
    /// number first. The order depends on the catalog alone.
    pub fn section(&self) -> &[StmtId] {
        &self.order().list
    }

    /// The assertions whose conclusion has `top` as its top syntax axiom, then those that fit
    /// every goal, each run in section order.
    pub(crate) fn runs(&self, top: Option<StmtId>) -> (&[StmtId], &[StmtId]) {
        let order = self.order();
        let run = top.and_then(|t| order.runs.get(&t)).cloned();
        (
            run.map_or(&[][..], |r| &order.list[r]),
            &order.list[order.bare.clone()],
        )
    }
}
