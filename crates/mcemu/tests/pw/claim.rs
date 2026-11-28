//! The claim the statement pass rests on: for every goal of every proof of a library, the tree
//! that the pass builds from the packed library's bytes (statement.rs) is the tree the packer's
//! grammar gives the goal's tokens, node for node, and the host model's Expr and tokens agree.
//! The same walk measures what the Z80's pass would hold and do for each goal it builds.

use crate::figures::expected;
use crate::host::mirror;
use crate::libs::{LIBRARIES, shipped};
use crate::parsed::Parser;
use crate::proofs::{fixture, fixture_source, packed, parse};
use crate::shape::{compare, model_of};
use crate::sources::{equality_source, syntax_source};
use crate::statement::{Built, Context, NoTree};
use mcpack::library::{Node, Reference, decode};
use mcpack::mm::{self, Database};
use mcui::caps;
use mcui::expr::Expr;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

const SYNTAX: &str = "it proves a syntax statement";

/// The largest value of a measure and the first goal that reaches it, as "theorem goal" with the
/// goal's number in the order the walk makes them, from 0.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Worst(pub usize, pub String);

impl Worst {
    pub fn see(&mut self, value: usize, at: impl FnOnce() -> String) {
        if value > self.0 {
            *self = Worst(value, at());
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Figures {
    pub theorems: usize,
    pub with_tree: usize,
    pub syntax_statements: usize,
    pub refused_otherwise: usize,
    /// Distinct goals, which is also the number of views: a view is a goal and its subgoals.
    pub goals: usize,
    pub applied: usize,
    pub hypotheses: usize,
    pub roots: usize,
    pub roots_by_hypothesis: usize,
    /// Goals the pass builds from steps: those that apply an assertion and are not a root.
    pub built: usize,
    /// The places of the reading order, a shared goal once for each use.
    pub places: u64,
    pub compared: usize,
    pub no_tree: usize,
    /// The syntax assertions some proof applies, how many are theorems, how many have a stored
    /// conclusion tree, and the labels of those that have none.
    pub used_syntax: usize,
    pub used_syntax_theorems: usize,
    pub used_with_tree: usize,
    pub used_without_tree: Vec<String>,
    /// Goals whose float arguments apply a syntax theorem, the theorems they belong to, and each
    /// such theorem with the goals that apply it.
    pub theorem_goals: usize,
    /// The same counting only the arguments whose variable the applied assertion's conclusion
    /// has, so that the syntax theorem's result is a part of the goal's tree.
    pub theorem_goals_in_tree: usize,
    pub theorem_theorems: usize,
    pub theorem_steps: Vec<(String, usize)>,
    /// Goals whose tree differs from the packer's grammar's, and goals it cannot read.
    pub parser_differs: usize,
    pub parser_fails: usize,
    pub tree_differs: usize,
    pub tokens_differ: usize,
    pub tree_tokens_differ: usize,
    pub hypotheses_without_tree: usize,
    pub roots_without_stored_tree: usize,
    /// Roots whose replacement tree or tokens are not the stored conclusion's.
    pub roots_differ_from_stored: usize,
    /// The saved syntax steps that proofs use, those no goal's steps hold, and those that begin
    /// before the first step of the smallest goal that holds them.
    pub saved_used: usize,
    pub saved_outside: usize,
    pub saved_before: usize,
    pub tree_nodes: Worst,
    pub tokens_with_typecode: Worst,
    pub model_nodes: Worst,
    /// The largest goal tree in the stored format, length included.
    pub goal_bytes: Worst,
    pub stack_entries: Worst,
    pub stack_trees: Worst,
    pub stack_tokens: Worst,
    pub stack_live: Worst,
    pub listed_median: usize,
    pub listed_p99: usize,
    pub listed_worst: Worst,
    pub executed_median: usize,
    pub executed_p99: usize,
    pub executed_worst: Worst,
    pub markers_worst: Worst,
    /// Number steps from the goal's first step to its own, which the skim for the end of the
    /// float arguments reads.
    pub range_median: usize,
    pub range_p99: usize,
    pub range_worst: Worst,
    /// Applied goals, roots too, whose end of float arguments is not the first subgoal's begin in
    /// the table, or the goal's own step when it has no subgoal.
    pub end_not_in_table: usize,
    /// Built goals where the stack first holds as many entries as the record has floats before
    /// the float arguments end.
    pub full_early: usize,
    pub reusing: usize,
    pub rebuild_steps: Worst,
    pub rebuild_nodes: Worst,
    pub nest: Worst,
    pub within_statement_caps: usize,
    pub within_literal_caps: usize,
    pub views_within: usize,
    pub syntax_axioms: usize,
    pub variables: usize,
}

pub fn nearest_rank(sorted: &[usize], per_hundred: usize) -> usize {
    sorted[(sorted.len() * per_hundred).div_ceil(100) - 1]
}

fn distinct_nodes(
    goals: &mcui::data::Goals,
    of: &crate::shape::Pairs,
    count: usize,
) -> Vec<Rc<mm::Node>> {
    let mut out: Vec<Option<Rc<mm::Node>>> = vec![None; count];
    let mut todo = vec![goals.root.clone()];
    while let Some(node) = todo.pop() {
        let g = of.goal_of[&Rc::as_ptr(&node)];
        if out[g].is_none() {
            todo.extend(node.children.iter().cloned());
            out[g] = Some(node);
        }
    }
    out.into_iter()
        .map(|n| n.expect("every goal has a node"))
        .collect()
}

/// What the built statement and the model's, or the grammar's, differ in, or nothing.
fn differences(
    ctx: &Context,
    parser: &Parser,
    theorem: &str,
    built: &Built,
    model: &Expr,
) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut at = 0;
    let shape = ctx.shape_at(&built.nodes, &mut at);
    assert_eq!(at, built.nodes.len(), "one tree");
    if Expr::build(vec![built.typecode.clone()], &shape) != *model {
        out.push("the tree");
    }
    let mut tokens = vec![built.typecode.clone()];
    tokens.extend(built.tokens.iter().cloned());
    if tokens != model.tokens() {
        out.push("the replaced tokens");
    }
    let mut at = 0;
    let mut read = vec![built.typecode.clone()];
    read.extend(ctx.tokens_of(&built.nodes, &mut at));
    if read != model.tokens() {
        out.push("the tokens read off the tree");
    }
    match parser.nodes(ctx, theorem, &tokens) {
        Ok(nodes) if nodes == built.nodes => {}
        Ok(_) => out.push("the grammar's tree"),
        Err(_) => out.push("the grammar's reading"),
    }
    out
}

/// The syntax assertions that some proof of the library applies, counted by whether they have a
/// stored conclusion tree.
fn used_syntax(ctx: &Context, f: &mut Figures) {
    let library = ctx.library;
    let mut used = BTreeSet::new();
    for a in library.assertions.iter().filter(|a| a.theorem) {
        for r in &a.references {
            if let Reference::Assertion(j) = r
                && library.assertions[*j].conclusion[0] != "|-"
            {
                used.insert(*j);
            }
        }
    }
    f.used_syntax = used.len();
    for j in used {
        let a = &library.assertions[j];
        f.used_syntax_theorems += usize::from(a.theorem);
        if ctx.trees.items[j].last().is_some_and(Option::is_some) {
            f.used_with_tree += 1;
        } else {
            f.used_without_tree.push(a.label.clone());
        }
    }
}

/// The stored tree of assertion `label`'s conclusion as the labels and variables it names.
pub fn stored_tree(ctx: &Context, label: &str) -> String {
    let j = ctx.library.assertions.iter().position(|a| a.label == label);
    let tree = ctx.trees.items[j.expect("the assertion")].last();
    let nodes = &tree.expect("a conclusion").as_ref().expect("a tree").nodes;
    let named = nodes.iter().map(|n| match *n {
        Node::Axiom(i) => ctx.library.assertions[ctx.trees.syntax[i].assertion]
            .label
            .clone(),
        Node::Variable(id) => ctx.name(id).to_string(),
    });
    named.collect::<Vec<_>>().join(" ")
}

/// Builds every goal of every proof of the library and compares it with the grammar's tree and
/// the model's. Returns the figures and a line for each goal that differs or cannot be built.
pub fn claim(name: &str, bytes: &[u8], db: &Database) -> (Figures, Vec<String>) {
    let library = decode(bytes).expect("it decodes");
    let lib = model_of(name, bytes);
    let ctx = Context::new(&library);
    let parser = Parser::new(db, &ctx);
    let mut f = Figures::default();
    let mut bad = Vec::new();
    used_syntax(&ctx, &mut f);
    let (mut listed, mut executed, mut ranges) = (Vec::new(), Vec::new(), Vec::new());
    let mut steps: BTreeMap<usize, usize> = BTreeMap::new();
    let mut theorems: BTreeSet<usize> = BTreeSet::new();
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        f.theorems += 1;
        match lib.goals(n) {
            Ok(_) => f.with_tree += 1,
            Err(SYNTAX) => {
                f.syntax_statements += 1;
                continue;
            }
            Err(_) => {
                f.refused_otherwise += 1;
                continue;
            }
        }
        let table = mirror(&library, bytes, n).expect("the host reads a tree");
        let (goals, pairs) = compare(&lib, &library, bytes, n, &table);
        let nodes = distinct_nodes(&goals, &pairs, table.rows.len());
        let proof = ctx.proof(bytes, n, &table.rows);
        let (used, outside, before) = proof.audit();
        f.saved_used += used;
        f.saved_outside += outside;
        f.saved_before += before;
        f.places += goals.total();
        for (g, node) in nodes.iter().enumerate() {
            let at = || format!("{} {g}", a.label);
            let row = &table.rows[g];
            let view = lib.view(&goals, node);
            f.goals += 1;
            let root = g == table.rows.len() - 1;
            let by_hypothesis = row.by & 0x8000 != 0;
            f.applied += usize::from(!by_hypothesis);
            f.hypotheses += usize::from(by_hypothesis);
            f.roots += usize::from(root);
            f.roots_by_hypothesis += usize::from(root && by_hypothesis);
            let mut statements: Vec<&Expr> = view.subgoals.iter().collect();
            statements.push(&view.goal);
            f.views_within += usize::from(caps::within(&statements));
            f.within_statement_caps += usize::from(caps::statement_within(&view.goal));
            f.within_literal_caps += usize::from(
                view.goal.len() <= caps::MAX_STATEMENT_NODES
                    && view.goal.tokens().len() <= caps::MAX_TOKENS,
            );
            f.model_nodes.see(view.goal.len(), at);
            let replaced = if by_hypothesis {
                None
            } else {
                match ctx.replacement(&proof, row) {
                    Ok(built) => Some(built),
                    Err(NoTree(j)) => {
                        f.no_tree += 1;
                        bad.push(format!("{name}: {}: no stored tree for {j}", at()));
                        continue;
                    }
                }
            };
            let stored = if by_hypothesis {
                let stored = ctx.hypothesis(n, usize::from(row.by & 0x7FFF));
                f.hypotheses_without_tree += usize::from(stored.is_none());
                stored
            } else if root {
                let stored = ctx.root(n);
                f.roots_without_stored_tree += usize::from(stored.is_none());
                stored
            } else {
                None
            };
            if let (Some(r), Some(s)) = (&replaced, &stored)
                && (&r.nodes, &r.tokens) != (&s.nodes, &s.tokens)
            {
                f.roots_differ_from_stored += 1;
                bad.push(format!("{name}: {}: the root's replacement differs", at()));
            }
            let Some(built) = stored.or_else(|| replaced.clone()) else {
                bad.push(format!("{name}: {}: no stored statement", at()));
                continue;
            };
            f.compared += 1;
            if let Some(r) = &replaced {
                let first = row
                    .subgoals
                    .first()
                    .map(|&s| table.rows[usize::from(s)].begin);
                let table_end = proof.index(first.unwrap_or(row.step));
                f.end_not_in_table += usize::from(table_end != r.trace.end);
                let used = &r.trace.theorems;
                f.theorem_goals += usize::from(!used.is_empty());
                f.theorem_goals_in_tree += usize::from(!r.trace.theorems_in_tree.is_empty());
                if !used.is_empty() {
                    theorems.insert(n);
                }
                for j in used {
                    *steps.entry(*j).or_default() += 1;
                }
            }
            for what in differences(&ctx, &parser, &a.label, &built, &view.goal) {
                match what {
                    "the tree" => f.tree_differs += 1,
                    "the replaced tokens" => f.tokens_differ += 1,
                    "the tokens read off the tree" => f.tree_tokens_differ += 1,
                    "the grammar's tree" => f.parser_differs += 1,
                    _ => f.parser_fails += 1,
                }
                bad.push(format!(
                    "{name}: {}: {what} differs: built {:?} {:?}, model {:?}",
                    at(),
                    built.nodes,
                    built.tokens,
                    view.goal
                ));
            }
            f.tree_nodes.see(built.nodes.len(), at);
            f.tokens_with_typecode.see(built.tokens.len() + 1, at);
            f.goal_bytes.see(ctx.stored_bytes(&built.nodes), at);
            let Some(r) = replaced.filter(|_| !root) else {
                continue;
            };
            f.built += 1;
            let t = &r.trace;
            listed.push(t.listed);
            executed.push(t.executed);
            ranges.push(t.range);
            f.listed_worst.see(t.listed, at);
            f.executed_worst.see(t.executed, at);
            f.markers_worst.see(t.markers, at);
            f.range_worst.see(t.range, at);
            f.full_early += usize::from(t.first_full != t.end);
            f.stack_entries.see(t.peak_entries, at);
            f.stack_trees.see(t.peak_trees, at);
            f.stack_tokens.see(t.peak_tokens, at);
            f.stack_live.see(t.peak_live, at);
            f.reusing += usize::from(!t.rebuilds.is_empty());
            f.nest.see(t.nest, at);
            for r in &t.rebuilds {
                f.rebuild_steps.see(r.steps, at);
                f.rebuild_nodes.see(r.nodes, at);
            }
        }
    }
    f.theorem_theorems = theorems.len();
    f.theorem_steps = steps
        .into_iter()
        .map(|(j, goals)| (library.assertions[j].label.clone(), goals))
        .collect();
    listed.sort_unstable();
    executed.sort_unstable();
    ranges.sort_unstable();
    assert_eq!(listed.len(), f.built);
    f.listed_median = listed[listed.len() / 2];
    f.listed_p99 = nearest_rank(&listed, 99);
    f.executed_median = executed[executed.len() / 2];
    f.executed_p99 = nearest_rank(&executed, 99);
    f.range_median = ranges[ranges.len() / 2];
    f.range_p99 = nearest_rank(&ranges, 99);
    let sections = library.sections.as_ref().unwrap();
    f.syntax_axioms = sections.trees.as_ref().unwrap().syntax.len();
    f.variables = library.variables.len();
    (f, bad)
}

fn report(name: &str, f: &Figures) {
    println!("{name}: {f:#?}");
}

fn measured(name: &str, bytes: &[u8], db: &Database) -> Figures {
    let (f, bad) = claim(name, bytes, db);
    report(name, &f);
    assert!(
        bad.is_empty(),
        "{name}: {} goals differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert!(f.compared > 0, "{name}: no goal compared");
    assert_eq!(f.compared, f.goals, "{name}: every goal is compared");
    assert_eq!(
        f.built + f.hypotheses + f.roots - f.roots_by_hypothesis,
        f.goals,
        "{name}: every goal is built from steps, a hypothesis or a root"
    );
    f
}

fn shipped_db(name: &str) -> Database {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    let bytes = std::fs::read(format!("{dir}/{name}.mm")).expect("the database reads");
    mm::parse(bytes).expect("the database parses")
}

#[test]
fn the_pass_builds_the_grammars_tree_of_every_goal_of_the_fixture() {
    let db = parse(&fixture_source());
    assert_eq!(measured("fixture", &fixture(), &db), expected("fixture"));
}

#[test]
fn the_pass_builds_the_grammars_tree_of_goals_that_take_syntax_steps() {
    let src = syntax_source();
    let got = measured("syntax", &packed(&src), &parse(&src));
    assert_eq!(got, expected("syntax"));
}

#[test]
fn the_pass_builds_the_grammars_tree_of_goals_that_apply_a_syntax_theorem() {
    let src = equality_source();
    let bytes = packed(&src);
    let got = measured("equality", &bytes, &parse(&src));
    assert_eq!(got, expected("equality"));
    let library = decode(&bytes).unwrap();
    let ctx = Context::new(&library);
    assert_eq!(stored_tree(&ctx, "weq"), "wceq cv x cv y");
    assert_eq!(stored_tree(&ctx, "wceq"), "wceq A B");
    assert_eq!(stored_tree(&ctx, "wi"), "wi p q");
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding the .mclib and .mm of prop, pred, ring>"]
fn the_pass_builds_the_grammars_tree_of_every_goal_of_the_shipped_libraries() {
    let got: Vec<Figures> = LIBRARIES
        .iter()
        .map(|name| measured(name, &shipped(name), &shipped_db(name)))
        .collect();
    for (name, f) in LIBRARIES.iter().zip(&got) {
        assert_eq!(*f, expected(name), "{name}");
    }
    let cases: [(&str, &[(&str, &str)]); 3] = [
        ("prop", &[("wi", "wi ph ps"), ("wn", "wn ph")]),
        (
            "pred",
            &[("weq", "wceq cv x cv y"), ("wel", "wcel cv x cv y")],
        ),
        (
            "ring",
            &[("weq", "wceq cv x cv y"), ("wel", "wcel cv x cv y")],
        ),
    ];
    for (name, labels) in cases {
        let library = decode(&shipped(name)).unwrap();
        let ctx = Context::new(&library);
        for (label, tree) in labels {
            assert_eq!(stored_tree(&ctx, label), *tree, "{name} {label}");
        }
    }
}
