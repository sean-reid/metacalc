//! The statement of a goal built as the Z80's statement pass will have to build it: the stored
//! tree of the applied assertion's conclusion, each variable replaced by the tree that the syntax
//! steps of the matching float argument build, those steps read from the stored proof and a saved
//! step walked again from where its entry began. It is written from the format's rules in
//! crates/mcpack/src/library/mod.rs and calls nothing of the host model.

use crate::host::Row;
use crate::proofs::layout;
use mcpack::library::{Hypothesis, Library, Node, Reference, Shapes, Step, Trees};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

const PROVABLE: &str = "|-";

/// The applied assertion's conclusion has no stored tree: the grammar read nothing from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoTree(pub usize);

/// A syntax statement as the stack of the statement pass holds it: the nodes of its tree in
/// preorder and its tokens after the typecode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arg {
    pub nodes: Vec<Node>,
    pub tokens: Vec<String>,
}

/// A saved step that a goal's float arguments use again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reuse {
    /// Whether the saved entry begins inside the float arguments: else it began before the
    /// goal's first argument and only its address says where.
    pub inside: bool,
    /// Steps of the entry, a saved step inside it walked again.
    pub steps: usize,
    pub nodes: usize,
}

/// What the walk over a goal's float arguments held and did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Trace {
    /// Proof steps of the float arguments, a saved step counted once where it is used.
    pub counted: usize,
    /// The same with every saved step's entry walked again.
    pub walked: usize,
    /// Proof steps from the first step the goal's step takes to that step, all its entries.
    pub range: usize,
    /// Whether the end of the float arguments is the start of the first subgoal's entry, or the
    /// goal's own step when it has no essential hypothesis, as the goal table says.
    pub end_in_table: bool,
    pub peak_entries: usize,
    /// Bytes of the trees on the stack at its most, in the stored format without a length.
    pub peak_bytes: usize,
    /// The same with each tree's length bytes.
    pub peak_framed: usize,
    pub peak_tokens: usize,
    /// Bytes of the trees on the stack when the float arguments are all built, which the
    /// goal's own tree is built beside.
    pub args_bytes: usize,
    /// How deep a saved step's walk lay inside another's.
    pub nest: usize,
    pub reuses: Vec<Reuse>,
}

/// A goal's statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    pub typecode: String,
    pub nodes: Vec<Node>,
    /// The tokens after the typecode: the conclusion's symbols, each variable replaced by its
    /// argument's tokens.
    pub tokens: Vec<String>,
    pub trace: Trace,
}

/// The decoded library and the lookups the statement pass makes of its records.
pub struct Context<'a> {
    pub library: &'a Library,
    pub trees: &'a Trees,
    pub shapes: &'a Shapes,
    syntax: HashMap<usize, usize>,
    ids: HashMap<&'a str, usize>,
    pub constants: HashSet<&'a str>,
    /// Syntax axioms the proofs apply that the library's syntax table leaves out, in the order
    /// they were first met; the node of one has the index after the table's.
    pub outside: RefCell<Vec<usize>>,
}

/// A theorem's stored proof: its steps with the addresses the goal table gives, and each saved
/// entry's first step and marker.
pub struct Proof {
    theorem: usize,
    steps: Vec<Step>,
    at: HashMap<u16, usize>,
    saved: Vec<(usize, usize)>,
}

/// A step's address, in bank B, as the Z80 sees it.
fn address(base: usize) -> u16 {
    0x8000 | (base & 0x3FFF) as u16
}

impl<'a> Context<'a> {
    pub fn new(library: &'a Library) -> Context<'a> {
        let sections = library.sections.as_ref().expect("the library has sections");
        let trees = sections.trees.as_ref().expect("the library has trees");
        let shapes = sections.shapes.as_ref().expect("the library has shapes");
        let names = library
            .constants
            .iter()
            .map(String::as_str)
            .chain(library.variables.iter().map(|v| v.name.as_str()));
        Context {
            library,
            trees,
            shapes,
            syntax: trees
                .syntax
                .iter()
                .enumerate()
                .map(|(i, a)| (a.assertion, i))
                .collect(),
            ids: names.enumerate().map(|(i, n)| (n, i)).collect(),
            constants: library.constants.iter().map(String::as_str).collect(),
            outside: RefCell::new(Vec::new()),
        }
    }

    /// The stored proof of theorem `n` in the library `bytes`.
    pub fn proof(&self, bytes: &[u8], n: usize) -> Proof {
        let steps = self.library.assertions[n].proof.clone();
        let mut at = address(layout(bytes, n).proof);
        let mut map = HashMap::new();
        let mut saved = Vec::new();
        let mut starts: Vec<usize> = Vec::new();
        let (hyps, refs) = self.shape_of(n);
        for (i, step) in steps.iter().enumerate() {
            map.insert(at, i);
            match *step {
                Step::Save => {
                    saved.push((*starts.last().expect("a save has an entry"), i));
                    at += 1;
                }
                Step::Number(k) => {
                    at += if k < 0xF0 { 1 } else { 2 };
                    let take = self.takes(n, k, hyps, refs);
                    let start = if take == 0 {
                        i
                    } else {
                        starts[starts.len() - take]
                    };
                    starts.truncate(starts.len() - take);
                    starts.push(start);
                }
            }
        }
        Proof {
            theorem: n,
            steps,
            at: map,
            saved,
        }
    }

    fn shape_of(&self, n: usize) -> (usize, usize) {
        let a = &self.library.assertions[n];
        (a.hypotheses.len(), a.references.len())
    }

    /// How many entries step `k` of theorem `n` takes off the stack.
    fn takes(&self, n: usize, k: usize, hyps: usize, refs: usize) -> usize {
        match k.checked_sub(hyps) {
            Some(r) if r < refs => match &self.library.assertions[n].references[r] {
                Reference::Assertion(j) => self.library.assertions[*j].hypotheses.len(),
                _ => 0,
            },
            _ => 0,
        }
    }

    pub fn name(&self, id: usize) -> &str {
        let constants = &self.library.constants;
        match id.checked_sub(constants.len()) {
            None => &constants[id],
            Some(v) => &self.library.variables[v].name,
        }
    }

    /// The node index of syntax axiom `j`: its place in the syntax table, else one past the table
    /// for each axiom the table leaves out.
    fn index_of(&self, j: usize) -> usize {
        if let Some(&i) = self.syntax.get(&j) {
            return i;
        }
        let mut outside = self.outside.borrow_mut();
        let at = outside.iter().position(|&x| x == j).unwrap_or_else(|| {
            outside.push(j);
            outside.len() - 1
        });
        self.trees.syntax.len() + at
    }

    fn leaf(&self, variable: &str) -> Arg {
        Arg {
            nodes: vec![Node::Variable(self.ids[variable])],
            tokens: vec![variable.to_string()],
        }
    }

    /// The floats' variables of assertion `j`, in record order.
    pub fn floats(&self, j: usize) -> Vec<&str> {
        let floats = self.library.assertions[j].hypotheses.iter();
        floats
            .filter_map(|h| match h {
                Hypothesis::Float { variable, .. } => Some(variable.as_str()),
                Hypothesis::Essential(_) => None,
            })
            .collect()
    }

    /// The statement `symbols` of assertion `j` after its typecode, each variable replaced by the
    /// tokens of the argument at the float's place.
    fn replace_tokens(&self, j: usize, symbols: &[String], args: &[Arg]) -> Vec<String> {
        let floats = self.floats(j);
        let mut out = Vec::new();
        for symbol in &symbols[1..] {
            match floats.iter().position(|f| *f == symbol) {
                Some(p) => out.extend(args[p].tokens.iter().cloned()),
                None => out.push(symbol.clone()),
            }
        }
        out
    }

    fn observe(&self, stack: &[Arg], trace: &mut Trace) {
        let bytes: usize = stack.iter().map(|a| self.node_bytes(&a.nodes)).sum();
        let framed: usize = stack.iter().map(|a| self.stored_bytes(&a.nodes)).sum();
        let tokens: usize = stack.iter().map(|a| a.tokens.len()).sum();
        trace.peak_entries = trace.peak_entries.max(stack.len());
        trace.peak_bytes = trace.peak_bytes.max(bytes);
        trace.peak_framed = trace.peak_framed.max(framed);
        trace.peak_tokens = trace.peak_tokens.max(tokens);
    }

    /// The steps `from` to `to` of the proof on `stack`, which they leave one entry taller for
    /// each entry they complete. Only syntax steps are met: a goal in the float arguments is a
    /// fault. A saved step is walked again from the first step of the entry it copies.
    fn walk(
        &self,
        p: &Proof,
        range: (usize, usize),
        stack: &mut Vec<Arg>,
        trace: &mut Trace,
        depth: usize,
        first: usize,
    ) {
        let a = &self.library.assertions[p.theorem];
        let (hyps, refs) = (a.hypotheses.len(), a.references.len());
        for i in range.0..range.1 {
            let Step::Number(k) = p.steps[i] else {
                continue;
            };
            trace.walked += 1;
            trace.counted += usize::from(depth == 0);
            if k < hyps {
                match &a.hypotheses[k] {
                    Hypothesis::Float { variable, .. } => stack.push(self.leaf(variable)),
                    Hypothesis::Essential(_) => panic!("an essential hypothesis in a float"),
                }
            } else if k < hyps + refs {
                match &a.references[k - hyps] {
                    Reference::Dummy(v) => stack.push(self.leaf(&v.name)),
                    Reference::Invalid(_) => panic!("an invalid dummy entry"),
                    Reference::Assertion(j) => {
                        let syntax = &self.library.assertions[*j];
                        assert_ne!(syntax.conclusion[0], PROVABLE, "a goal in a float");
                        let index = self.index_of(*j);
                        let args = stack.split_off(stack.len() - syntax.hypotheses.len());
                        let mut nodes = vec![Node::Axiom(index)];
                        args.iter().for_each(|x| nodes.extend(&x.nodes));
                        let tokens = self.replace_tokens(*j, &syntax.conclusion, &args);
                        stack.push(Arg { nodes, tokens });
                    }
                }
            } else {
                let (start, marker) = p.saved[k - hyps - refs];
                let before = trace.walked;
                trace.nest = trace.nest.max(depth + 1);
                self.walk(p, (start, marker), stack, trace, depth + 1, first);
                if depth == 0 {
                    trace.reuses.push(Reuse {
                        inside: start >= first,
                        steps: trace.walked - before,
                        nodes: stack.last().expect("the entry is built").nodes.len(),
                    });
                }
            }
            self.observe(stack, trace);
        }
    }

    /// The end of the float arguments of the goal whose entries lie in steps `from` to `to`: the
    /// step after the one that completes the entry of the last float.
    fn float_end(&self, p: &Proof, from: usize, to: usize, floats: usize, all: usize) -> usize {
        let a = &self.library.assertions[p.theorem];
        let (hyps, refs) = (a.hypotheses.len(), a.references.len());
        let mut ends: Vec<usize> = Vec::new();
        for i in from..to {
            if let Step::Number(k) = p.steps[i] {
                ends.truncate(ends.len() - self.takes(p.theorem, k, hyps, refs));
                ends.push(i + 1);
            }
        }
        assert_eq!(
            ends.len(),
            all,
            "the goal's step takes the entries it finds"
        );
        floats.checked_sub(1).map_or(from, |last| ends[last])
    }

    /// The statement of the goal `row` of the theorem `p` proves; `first_subgoal` is the row of
    /// the goal's first subgoal when it has one.
    pub fn statement(
        &self,
        p: &Proof,
        row: &Row,
        first_subgoal: Option<&Row>,
    ) -> Result<Built, NoTree> {
        let n = p.theorem;
        if row.by & 0x8000 != 0 {
            return Ok(self.hypothesis(n, usize::from(row.by & 0x7FFF)));
        }
        let j = usize::from(row.by);
        let a = &self.library.assertions[j];
        let floats = self.floats(j);
        let (from, to) = (p.at[&row.begin], p.at[&row.step]);
        let end = self.float_end(p, from, to, floats.len(), a.hypotheses.len());
        let mut trace = Trace {
            range: (from..to)
                .filter(|&i| matches!(p.steps[i], Step::Number(_)))
                .count(),
            end_in_table: match first_subgoal {
                Some(sub) => p.at[&sub.begin] == end,
                None => end == to,
            },
            ..Trace::default()
        };
        let mut stack = Vec::new();
        self.walk(p, (from, end), &mut stack, &mut trace, 0, from);
        assert_eq!(stack.len(), floats.len(), "one entry for each float");
        trace.args_bytes = stack.iter().map(|x| self.node_bytes(&x.nodes)).sum();
        let tree = self.trees.items[j].last().and_then(Option::as_ref);
        let tree = tree.ok_or(NoTree(j))?;
        let mut nodes = Vec::new();
        for node in &tree.nodes {
            match *node {
                Node::Variable(id) => {
                    let place = floats.iter().position(|f| *f == self.name(id));
                    nodes.extend(&stack[place.expect("a variable with a float")].nodes);
                }
                Node::Axiom(_) => nodes.push(*node),
            }
        }
        Ok(Built {
            typecode: a.conclusion[0].clone(),
            nodes,
            tokens: self.replace_tokens(j, &a.conclusion, &stack),
            trace,
        })
    }

    /// The stored statement of the `rank`th essential hypothesis of theorem `n`, from 1.
    fn hypothesis(&self, n: usize, rank: usize) -> Built {
        let a = &self.library.assertions[n];
        let essentials = a.hypotheses.iter().filter_map(|h| match h {
            Hypothesis::Essential(symbols) => Some(symbols),
            Hypothesis::Float { .. } => None,
        });
        let symbols = essentials.clone().nth(rank - 1).expect("the hypothesis");
        let tree = self.trees.items[n][rank - 1].as_ref().expect("a tree");
        Built {
            typecode: symbols[0].clone(),
            nodes: tree.nodes.clone(),
            tokens: symbols[1..].to_vec(),
            trace: Trace::default(),
        }
    }
}
