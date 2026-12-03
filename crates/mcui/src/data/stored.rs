//! The goal tree of a theorem built from the proof the library stores, for a theorem the exported
//! database has no proof for. It is the walk the calculator makes, so what it refuses is what the
//! calculator refuses.

use super::goals::{Goals, measure};
use super::source::Source;
use super::{Lib, PROVABLE};
use mcpack::library::{Context, Fault, Proof, Reference, Refusal, Row, Table, walk};
use mcpack::mm::{Kind, Node, StmtId, Sym};
use std::collections::HashMap;
use std::rc::Rc;

const UNSOUND: &str = "the proof does not verify";
const TOO_LARGE: &str = "its proof is too large";

/// The model's words for a walk that ends in `refusal`.
fn text(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Axiom => "an axiom has no proof",
        Refusal::Syntax => "it proves a syntax statement",
        Refusal::Goals
        | Refusal::Stack
        | Refusal::Saved
        | Refusal::Total
        | Refusal::Refs
        | Refusal::Links
        | Refusal::Subgoals
        | Refusal::Hyps => TOO_LARGE,
        Refusal::Underflow
        | Refusal::BadRef
        | Refusal::Forward
        | Refusal::SaveEmpty
        | Refusal::NoEntry
        | Refusal::ManyEntries
        | Refusal::Cut
        | Refusal::Bad
        | Refusal::Index => UNSOUND,
    }
}

pub(super) fn goals(lib: &Lib, source: &Source, i: usize) -> Result<Goals, &'static str> {
    let provable = lib
        .names
        .iter()
        .position(|n| n == PROVABLE)
        .and_then(|id| u8::try_from(id).ok())
        .ok_or("it proves a syntax statement")?;
    let table = walk(lib.bytes, i, provable).map_err(text)?;
    let library = lib.decoded().ok_or(UNSOUND)?;
    let context = Context::with_trees(library).ok_or(UNSOUND)?;
    let proof = context.proof(lib.bytes, i, &table);
    let (frame, hyps) = frame(source, source.ids[i]);
    let mut made: Vec<Rc<Node>> = Vec::with_capacity(table.rows.len());
    for (g, row) in table.rows.iter().enumerate() {
        let node = node(&context, source, &proof, &table, i, (g, row), &hyps, &made)?;
        made.push(Rc::new(node));
    }
    let root = made.pop().ok_or(UNSOUND)?;
    let floats = floats(source, frame, &lib.assertions[i].references);
    let mut sizes = HashMap::new();
    measure(&root, &mut sizes);
    Ok(Goals {
        theorem: i,
        root,
        floats,
        hyps,
        sizes,
    })
}

/// The theorem's floats, as (variable, hypothesis), and its essential hypotheses.
fn frame(source: &Source, id: StmtId) -> (Vec<(Sym, StmtId)>, Vec<StmtId>) {
    let (mut floats, mut hyps) = (Vec::new(), Vec::new());
    for &h in &source.db.stmt(id).frame.hyps {
        let hyp = source.db.stmt(h);
        match hyp.kind {
            Kind::Float => floats.push((hyp.expr[1], h)),
            _ => hyps.push(h),
        }
    }
    (floats, hyps)
}

/// The frame's floats and then those of the dummy variables the proof names, in the order it
/// names them.
fn floats(
    source: &Source,
    mut floats: Vec<(Sym, StmtId)>,
    references: &[Reference],
) -> Vec<(Sym, StmtId)> {
    for reference in references {
        let Reference::Dummy(variable) = reference else {
            continue;
        };
        let Some(&sym) = source.syms.get(variable.name.as_str()) else {
            continue;
        };
        if let Some(&float) = source.floats.get(&sym)
            && floats.iter().all(|&(v, _)| v != sym)
        {
            floats.push((sym, float));
        }
    }
    floats
}

#[allow(clippy::too_many_arguments)]
fn node(
    context: &Context,
    source: &Source,
    proof: &Proof,
    table: &Table,
    theorem: usize,
    (g, row): (usize, &Row),
    hyps: &[StmtId],
    made: &[Rc<Node>],
) -> Result<Node, &'static str> {
    let by_hypothesis = row.by & 0x8000 != 0;
    let built = if by_hypothesis {
        context.hypothesis(theorem, usize::from(row.by & 0x7FFF))
    } else if g == table.rows.len() - 1 {
        context.root(theorem)
    } else {
        Some(context.replacement(proof, row).map_err(fault)?)
    }
    .ok_or(UNSOUND)?;
    let sym = |name: &str| source.syms.get(name).copied().ok_or(UNSOUND);
    let mut expr = vec![sym(&built.typecode)?];
    for token in &built.tokens {
        expr.push(sym(token)?);
    }
    let label = if by_hypothesis {
        *hyps.get(usize::from(row.by & 0x7FFF) - 1).ok_or(UNSOUND)?
    } else {
        *source.ids.get(usize::from(row.by)).ok_or(UNSOUND)?
    };
    Ok(Node {
        label,
        expr,
        children: row
            .subgoals
            .iter()
            .map(|&s| made[usize::from(s)].clone())
            .collect(),
    })
}

fn fault(_: Fault) -> &'static str {
    UNSOUND
}

impl Lib {
    /// The goal tree of theorem `i` built from the proof the library stores, by the walk the
    /// calculator makes, whether or not the exported database has a proof of it. A theorem it
    /// has no proof of takes this path in [`Lib::goals`].
    pub fn stored_goals(&self, i: usize) -> Result<Goals, &'static str> {
        if !self.assertions[i].theorem {
            return Err("an axiom has no proof");
        }
        let source = self.source().ok_or("the library does not export")?;
        goals(self, source, i)
    }
}
