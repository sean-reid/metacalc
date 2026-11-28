//! The claim the statement pass rests on: for every goal of every proof of a library, the tree
//! that replacement builds from the packed library's bytes (statement.rs) is the tree the host
//! model's parser gives the goal, and its tokens are the model's. The same walk measures what the
//! Z80's pass would hold and do for each goal.

use crate::figures::expected;
use crate::host::mirror;
use crate::libs::{LIBRARIES, shipped};
use crate::proofs::{BASE, Num, Save, fixture, packed, theorem};
use crate::shape::{compare, model_of};
use crate::statement::{Built, Context, NoTree};
use mcpack::library::{Step, decode};
use mcpack::mm;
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
    fn see(&mut self, value: usize, at: impl FnOnce() -> String) {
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
    /// The places of the reading order, a shared goal once for each use.
    pub places: u64,
    pub compared: usize,
    pub no_tree: usize,
    /// Goals whose tree applies a syntax axiom that the library's syntax table leaves out, the
    /// theorems they belong to, and each such axiom with the goals that apply it.
    pub outside_goals: usize,
    pub outside_theorems: usize,
    pub outside_axioms: Vec<(String, usize)>,
    pub tree_differs: usize,
    pub tokens_differ: usize,
    pub tree_tokens_differ: usize,
    /// Roots built with no axiom outside the table whose tree is not the stored conclusion's, and
    /// roots built with one, which cannot equal it; and roots whose stored tree is not the model's.
    pub roots_differ_from_stored: usize,
    pub roots_outside: usize,
    pub stored_roots_differ: usize,
    pub roots_without_stored_tree: usize,
    pub tree_nodes: Worst,
    pub tokens_with_typecode: Worst,
    pub model_nodes: Worst,
    pub stack_entries: Worst,
    pub stack_bytes: Worst,
    pub stack_framed: Worst,
    pub stack_tokens: Worst,
    pub live_bytes: Worst,
    pub goal_bytes: Worst,
    pub steps_median: usize,
    pub steps_p99: usize,
    pub steps_worst: Worst,
    pub walked_median: usize,
    pub walked_p99: usize,
    pub walked_worst: Worst,
    pub range_worst: Worst,
    pub end_not_in_table: usize,
    pub reusing: usize,
    pub reusing_from_before: usize,
    pub reuse_steps: Worst,
    pub reuse_nodes: Worst,
    pub reuse_nest: Worst,
    pub within_statement_caps: usize,
    pub within_literal_caps: usize,
    pub views_within: usize,
    /// The most save markers in one proof, which a table of where each saved entry began holds.
    pub saved_steps: Worst,
    pub syntax_axioms: usize,
    pub variables: usize,
}

fn nearest_rank(sorted: &[usize], per_hundred: usize) -> usize {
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

/// What the built statement and the model's differ in, or nothing.
fn differences(ctx: &Context, built: &Built, model: &Expr) -> Vec<&'static str> {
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
    out
}

/// Builds every goal of every proof of the library by replacement and compares it with the
/// model's. Returns the figures and a line for each goal that differs or cannot be built.
pub fn claim(name: &str, bytes: &[u8]) -> (Figures, Vec<String>) {
    let library = decode(bytes).expect("it decodes");
    let lib = model_of(name, bytes);
    let ctx = Context::new(&library);
    let mut f = Figures::default();
    let mut bad = Vec::new();
    let (mut counted, mut walked) = (Vec::new(), Vec::new());
    let mut axioms: BTreeMap<usize, usize> = BTreeMap::new();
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
        let proof = ctx.proof(bytes, n);
        let saves = a.proof.iter().filter(|s| matches!(s, Step::Save)).count();
        f.saved_steps.see(saves, || a.label.clone());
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
            let first = row.subgoals.first().map(|&s| &table.rows[usize::from(s)]);
            let built = match ctx.statement(&proof, row, first) {
                Ok(built) => built,
                Err(NoTree(j)) => {
                    f.no_tree += 1;
                    bad.push(format!("{name}: {}: no stored tree for {j}", at()));
                    continue;
                }
            };
            f.compared += 1;
            let outside = ctx.outside(&built.nodes);
            f.outside_goals += usize::from(!outside.is_empty());
            for j in &outside {
                *axioms.entry(*j).or_default() += 1;
            }
            if !outside.is_empty() {
                theorems.insert(n);
            }
            for what in differences(&ctx, &built, &view.goal) {
                match what {
                    "the tree" => f.tree_differs += 1,
                    "the replaced tokens" => f.tokens_differ += 1,
                    _ => f.tree_tokens_differ += 1,
                }
                bad.push(format!(
                    "{name}: {}: {what} differs: built {:?} {:?}, model {:?}",
                    at(),
                    built.nodes,
                    built.tokens,
                    view.goal
                ));
            }
            if root && !by_hypothesis {
                match ctx.conclusion_tree(n) {
                    None => f.roots_without_stored_tree += 1,
                    Some(stored) => {
                        let mut pos = 0;
                        let shape = ctx.shape_at(stored, &mut pos);
                        if Expr::build(vec![built.typecode.clone()], &shape) != view.goal {
                            f.stored_roots_differ += 1;
                            bad.push(format!("{name}: {}: the stored root differs", at()));
                        }
                        if !outside.is_empty() {
                            f.roots_outside += 1;
                        } else if stored != built.nodes {
                            f.roots_differ_from_stored += 1;
                            bad.push(format!("{name}: {}: the root's tree differs", at()));
                        }
                    }
                }
            }
            let size = built.nodes.len();
            f.tree_nodes.see(size, at);
            f.tokens_with_typecode.see(built.tokens.len() + 1, at);
            f.goal_bytes.see(ctx.node_bytes(&built.nodes), at);
            if by_hypothesis {
                continue;
            }
            let t = &built.trace;
            counted.push(t.counted);
            walked.push(t.walked);
            f.steps_worst.see(t.counted, at);
            f.walked_worst.see(t.walked, at);
            f.range_worst.see(t.range, at);
            f.end_not_in_table += usize::from(!t.end_in_table);
            f.stack_entries.see(t.peak_entries, at);
            f.stack_bytes.see(t.peak_bytes, at);
            f.stack_framed.see(t.peak_framed, at);
            f.stack_tokens.see(t.peak_tokens, at);
            f.live_bytes.see(
                t.peak_bytes
                    .max(t.args_bytes + ctx.node_bytes(&built.nodes)),
                at,
            );
            f.reusing += usize::from(!t.reuses.is_empty());
            f.reusing_from_before += usize::from(t.reuses.iter().any(|r| !r.inside));
            f.reuse_nest.see(t.nest, at);
            for r in &t.reuses {
                f.reuse_steps.see(r.steps, at);
                f.reuse_nodes.see(r.nodes, at);
            }
        }
    }
    f.outside_theorems = theorems.len();
    f.outside_axioms = axioms
        .into_iter()
        .map(|(j, goals)| (library.assertions[j].label.clone(), goals))
        .collect();
    counted.sort_unstable();
    walked.sort_unstable();
    assert_eq!(counted.len(), f.compared - f.hypotheses);
    f.steps_median = counted[counted.len() / 2];
    f.steps_p99 = nearest_rank(&counted, 99);
    f.walked_median = walked[walked.len() / 2];
    f.walked_p99 = nearest_rank(&walked, 99);
    let sections = library.sections.as_ref().unwrap();
    f.syntax_axioms = sections.trees.as_ref().unwrap().syntax.len();
    f.variables = library.variables.len();
    (f, bad)
}

fn report(name: &str, f: &Figures) {
    println!("{name}: {f:#?}");
}

/// The base and three theorems whose goals take syntax steps: the arguments of ax-1 in an order
/// that tells them apart, a saved implication used again in the arguments of two goals, one saved
/// before the first argument of the goal that uses it.
fn syntax_source() -> String {
    let mut src = String::from(BASE);
    src += &theorem(
        "order",
        &[],
        "|- ( q -> ( ( p -> q ) -> q ) )",
        &["wi", "ax-1"],
        &[Num(1), Num(0), Num(1), Num(2), Num(3)],
    );
    src += &theorem(
        "twice",
        &[],
        "|- ( ( p -> q ) -> ( ( p -> q ) -> ( p -> q ) ) )",
        &["wi", "ax-1"],
        &[Num(0), Num(1), Num(2), Save, Num(4), Num(3)],
    );
    src += &theorem(
        "chain",
        &[("e1", "|- ( p -> q )")],
        "|- ( ( p -> q ) -> ( p -> q ) )",
        &["wi", "ax-1", "ax-mp"],
        &[
            Num(0),
            Num(1),
            Num(3),
            Save,
            Num(6),
            Num(6),
            Num(3),
            Num(2),
            Num(6),
            Num(6),
            Num(4),
            Num(5),
        ],
    );
    src
}

fn measured(name: &str, bytes: &[u8]) -> Figures {
    let (f, bad) = claim(name, bytes);
    report(name, &f);
    assert!(
        bad.is_empty(),
        "{name}: {} goals differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert!(f.compared > 0, "{name}: no goal compared");
    assert_eq!(f.compared, f.goals, "{name}: every goal is compared");
    f
}

#[test]
fn replacement_builds_the_models_statement_of_every_goal_of_the_fixture() {
    assert_eq!(measured("fixture", &fixture()), expected("fixture"));
}

#[test]
fn replacement_builds_the_models_statement_of_goals_that_take_syntax_steps() {
    let bytes = packed(&syntax_source());
    assert_eq!(measured("syntax", &bytes), expected("syntax"));
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn replacement_builds_the_models_statement_of_every_goal_of_the_shipped_libraries() {
    let got: Vec<Figures> = LIBRARIES
        .iter()
        .map(|name| measured(name, &shipped(name)))
        .collect();
    for (name, f) in LIBRARIES.iter().zip(&got) {
        assert_eq!(*f, expected(name), "{name}");
    }
}
