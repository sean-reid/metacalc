//! The tree the packer's grammar gives a statement's tokens, in the stored format's numbering,
//! to compare with the tree the statement pass builds. The grammar is called as the packer calls
//! it: built over the database with the provable typecode read as `wff`, and each expression
//! parsed with the float hypotheses that are active at its theorem.

use crate::statement::Context;
use mcpack::library::Node;
use mcpack::mm::{Database, Grammar, Kind, StmtId, Sym};
use std::collections::HashMap;

pub struct Parser<'a> {
    db: &'a Database,
    grammar: Grammar<'a>,
    sym: HashMap<&'a str, Sym>,
    stmt: HashMap<&'a str, StmtId>,
    floats: HashMap<Sym, Vec<StmtId>>,
    assertion: HashMap<String, usize>,
}

impl<'a> Parser<'a> {
    pub fn new(db: &'a Database, ctx: &Context) -> Parser<'a> {
        let mut floats: HashMap<Sym, Vec<StmtId>> = HashMap::new();
        for (id, s) in db.stmts.iter().enumerate() {
            if s.kind == Kind::Float {
                floats.entry(s.expr[1]).or_default().push(id as StmtId);
            }
        }
        Parser {
            db,
            grammar: Grammar::new(db, &[("|-", "wff")]).expect("the database has a grammar"),
            sym: db
                .syms
                .iter()
                .enumerate()
                .map(|(i, s)| (s.name.as_str(), i as Sym))
                .collect(),
            stmt: db
                .stmts
                .iter()
                .enumerate()
                .map(|(i, s)| (s.label.as_str(), i as StmtId))
                .collect(),
            floats,
            assertion: ctx
                .library
                .assertions
                .iter()
                .enumerate()
                .map(|(i, a)| (a.label.clone(), i))
                .collect(),
        }
    }

    /// The tree of `tokens`, typecode first, read in theorem `theorem`'s scope: its nodes in
    /// preorder, or why it has none.
    pub fn nodes(
        &self,
        ctx: &Context,
        theorem: &str,
        tokens: &[String],
    ) -> Result<Vec<Node>, String> {
        let at = self.stmt[theorem];
        let expr: Vec<Sym> = tokens.iter().map(|t| self.sym[t.as_str()]).collect();
        let mut floats: Vec<(Sym, StmtId)> = Vec::new();
        for &s in &expr {
            if !self.db.syms[s as usize].is_var || floats.iter().any(|&(v, _)| v == s) {
                continue;
            }
            let active = self.floats[&s]
                .iter()
                .rfind(|&&f| f < at && self.db.stmt(f).scope_end > at);
            let float = active.ok_or_else(|| "a variable with no active float".to_string())?;
            floats.push((s, *float));
        }
        let tree = self
            .grammar
            .parse_expr(&expr, &floats)
            .map_err(|e| format!("{e:?}"))?;
        let mut nodes = Vec::new();
        let mut pending = vec![&*tree];
        while let Some(node) = pending.pop() {
            let s = self.db.stmt(node.stmt);
            if s.kind == Kind::Float {
                nodes.push(Node::Variable(
                    ctx.id_of(&self.db.syms[s.expr[1] as usize].name),
                ));
            } else {
                let index = ctx.syntax_index(self.assertion[&s.label]);
                nodes.push(Node::Axiom(
                    index.ok_or_else(|| format!("{} is in no stored tree", s.label))?,
                ));
            }
            pending.extend(node.children.iter().rev().map(|c| &**c));
        }
        Ok(nodes)
    }
}
