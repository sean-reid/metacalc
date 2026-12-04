//! The statement of a goal built as the Z80's statement pass will have to build it. A goal that is
//! a hypothesis or the root is the stored statement. Any other goal is the stored tree of the
//! applied assertion's conclusion, each variable replaced by the tree of the matching float
//! argument; those trees come the same way from the records of the syntax steps, which are read
//! from the stored proof from the goal's first step. A saved step is built again by running the
//! steps of the smallest goal that holds its marker, from that goal's first step to the marker, on
//! the same stack. It is written from the format's rules in crates/mcpack/src/library/mod.rs and
//! calls nothing of the host model.

use super::walk::{Row, Table, proof_base};
use super::{Hypothesis, Library, Node, Reference, Shapes, Step, Trees};
use std::collections::{HashMap, HashSet};

const PROVABLE: &str = "|-";
/// Syntax table indexes and variable numbers below this take one byte in a stored tree, the rest
/// an escape byte and one more.
const INLINE: usize = 127;
/// The longest tree whose length is one byte; longer ones are FFh and two bytes.
const SHORT_TREE: usize = 253;

/// Why a goal's statement cannot be built from the proof the walk accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The assertion has no stored conclusion tree, so a step that applies it cannot be built.
    NoTree(usize),
    /// A step that makes a goal lies among the float arguments of another goal.
    GoalInFloat,
    /// A saved entry that leaves no entry or more than one.
    Saved,
    /// A variable that no float of the applied assertion's record names, or a dummy that names
    /// no variable.
    Variable,
    /// Float arguments that leave other than one entry for each float.
    Floats,
}

/// A syntax statement as the stack of the statement pass holds it: the nodes of its tree in
/// preorder and its tokens after the typecode, with the syntax theorems its steps applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arg {
    pub nodes: Vec<Node>,
    pub tokens: Vec<String>,
    theorems: Vec<usize>,
}

/// What one rebuild of a saved step cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rebuild {
    /// Proof steps executed, those of rebuilds inside it included.
    pub steps: usize,
    /// Nodes of the entry it keeps.
    pub nodes: usize,
}

/// What the pass over a goal's float arguments held and did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Trace {
    /// Number steps of the float arguments as the proof lists them: a saved step is one.
    pub listed: usize,
    /// Number steps executed, those of every rebuild included.
    pub executed: usize,
    /// Save markers read and passed over.
    pub markers: usize,
    /// Number steps from the goal's first step to its own, all its entries.
    pub range: usize,
    /// The step the walk's column gives for the end of the float arguments, as an index of the
    /// stored proof: the first step of the entry after the floats.
    pub end: usize,
    /// The step after the one that completes the last float's entry, which markers separate from
    /// `end` or not.
    pub skim: usize,
    /// Where the pass would stop if it stopped when its stack first holds as many entries as the
    /// record has floats.
    pub first_full: usize,
    /// Rebuilds made by the goal's own steps.
    pub rebuilds: Vec<Rebuild>,
    /// How deep a rebuild lay inside another.
    pub nest: usize,
    pub peak_entries: usize,
    /// Bytes of the trees live at once, in the stored format with each length.
    pub peak_trees: usize,
    /// Tokens live at once, a byte each.
    pub peak_tokens: usize,
    /// Trees and tokens together, at the moment of the most.
    pub peak_live: usize,
    /// The syntax theorems the goal's float arguments apply, and those among them in an argument
    /// whose variable the applied assertion's conclusion has.
    pub theorems: Vec<usize>,
    pub theorems_in_tree: Vec<usize>,
    floats: usize,
    full: Option<usize>,
}

/// A goal's statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    pub typecode: String,
    pub nodes: Vec<Node>,
    /// The tokens after the typecode.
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
}

/// A saved entry of a stored proof.
pub struct Saved {
    pub marker: usize,
    pub start: usize,
    pub goal: bool,
    pub used: bool,
    /// The first step of the entry the marker saves, as the walk's column gives it.
    pub from: usize,
}

/// A theorem's stored proof: its steps with the addresses the goal table gives, whether each
/// makes a goal, and each saved entry.
pub struct Proof {
    pub theorem: usize,
    pub steps: Vec<Step>,
    pub at: HashMap<u16, usize>,
    pub makes_goal: Vec<bool>,
    /// How many entries each step takes off the stack.
    pub takes: Vec<usize>,
    pub saved: Vec<Saved>,
}

impl Proof {
    /// The index of the step at `address`.
    pub fn index(&self, address: u16) -> usize {
        self.at[&address]
    }

    /// How many saved syntax steps the proof uses.
    pub fn saved_used(&self) -> usize {
        self.saved.iter().filter(|s| s.used && !s.goal).count()
    }
}

impl<'a> Context<'a> {
    pub fn new(library: &'a Library) -> Context<'a> {
        Context::with_trees(library).expect("the library has trees and shapes")
    }

    /// The context of a library that carries the trees and shapes sections.
    pub fn with_trees(library: &'a Library) -> Option<Context<'a>> {
        let sections = library.sections.as_ref()?;
        let trees = sections.trees.as_ref()?;
        let shapes = sections.shapes.as_ref()?;
        let names = library
            .constants
            .iter()
            .map(String::as_str)
            .chain(library.variables.iter().map(|v| v.name.as_str()));
        Some(Context {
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
        })
    }

    /// The symbol id of `name`.
    pub fn id_of(&self, name: &str) -> usize {
        self.ids[name]
    }

    /// The place of assertion `j` in the syntax table, when a stored tree applies it.
    pub fn syntax_index(&self, j: usize) -> Option<usize> {
        self.syntax.get(&j).copied()
    }

    /// The stored proof of theorem `n` in the library `bytes`, with `table`, the goal table of the
    /// theorem, whose columns give each saved entry's first step.
    pub fn proof(&self, bytes: &[u8], n: usize, table: &Table) -> Proof {
        let a = &self.library.assertions[n];
        let (hyps, refs) = (a.hypotheses.len(), a.references.len());
        let mut at = proof_base(bytes, n).expect("the theorem's record reads");
        let mut map = HashMap::new();
        let mut makes_goal = Vec::new();
        let mut takes = Vec::new();
        let mut saved: Vec<Saved> = Vec::new();
        let mut entries: Vec<(usize, bool)> = Vec::new();
        for (i, step) in a.proof.iter().enumerate() {
            map.insert(at, i);
            makes_goal.push(false);
            takes.push(0);
            match *step {
                Step::Save => {
                    let &(start, goal) = entries.last().expect("a save has an entry");
                    saved.push(Saved {
                        marker: i,
                        start,
                        goal,
                        used: false,
                        from: 0,
                    });
                    at += 1;
                }
                Step::Number(k) => {
                    at += if k < 0xF0 { 1 } else { 2 };
                    let (take, goal) = match k.checked_sub(hyps) {
                        None => (
                            0,
                            matches!(&a.hypotheses[k], Hypothesis::Essential(s) if s[0] == PROVABLE),
                        ),
                        Some(r) if r < refs => match &a.references[r] {
                            Reference::Assertion(j) => {
                                let t = &self.library.assertions[*j];
                                (t.hypotheses.len(), t.conclusion[0] == PROVABLE)
                            }
                            _ => (0, false),
                        },
                        Some(r) => {
                            saved[r - refs].used = true;
                            (0, saved[r - refs].goal)
                        }
                    };
                    let start = if take == 0 {
                        i
                    } else {
                        entries[entries.len() - take].0
                    };
                    entries.truncate(entries.len() - take);
                    entries.push((start, goal));
                    makes_goal[i] = goal;
                    takes[i] = take;
                }
            }
        }
        assert_eq!(
            table.saved.len(),
            saved.len(),
            "a column row for each marker"
        );
        for (s, &(begin, marker)) in saved.iter_mut().zip(&table.saved) {
            s.from = map[&begin];
            assert_eq!(map[&marker], s.marker, "the marker's address");
            assert_eq!(s.from, s.start, "the column's first step is the entry's");
        }
        Proof {
            theorem: n,
            steps: a.proof.clone(),
            at: map,
            makes_goal,
            takes,
            saved,
        }
    }

    /// The bytes the nodes of a tree take in the library, its length not counted.
    pub fn node_bytes(&self, nodes: &[Node]) -> usize {
        let constants = self.library.constants.len();
        nodes
            .iter()
            .map(|n| match *n {
                Node::Axiom(i) => 1 + usize::from(i >= INLINE),
                Node::Variable(id) => 1 + usize::from(id - constants >= INLINE),
            })
            .sum()
    }

    /// The bytes a tree takes in the library: its nodes and its length.
    pub fn stored_bytes(&self, nodes: &[Node]) -> usize {
        let body = self.node_bytes(nodes);
        body + if body <= SHORT_TREE { 1 } else { 3 }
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

    pub fn name(&self, id: usize) -> &str {
        let constants = &self.library.constants;
        match id.checked_sub(constants.len()) {
            None => &constants[id],
            Some(v) => &self.library.variables[v].name,
        }
    }

    fn leaf(&self, variable: &str) -> Arg {
        Arg {
            nodes: vec![Node::Variable(self.ids[variable])],
            tokens: vec![variable.to_string()],
            theorems: Vec::new(),
        }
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

    /// The stored tree of assertion `j`'s conclusion, each variable replaced by the tree of the
    /// argument at the float's place.
    fn replace_tree(&self, j: usize, args: &[Arg]) -> Result<Vec<Node>, Fault> {
        let tree = self.trees.items[j].last().and_then(Option::as_ref);
        let tree = tree.ok_or(Fault::NoTree(j))?;
        let floats = self.floats(j);
        let mut nodes = Vec::new();
        for node in &tree.nodes {
            match *node {
                Node::Variable(id) => {
                    let place = floats.iter().position(|f| *f == self.name(id));
                    nodes.extend(&args[place.ok_or(Fault::Variable)?].nodes);
                }
                Node::Axiom(_) => nodes.push(*node),
            }
        }
        Ok(nodes)
    }

    /// Records what the stack holds, with `result`, the bytes and tokens of the statement being
    /// built beside it.
    fn observe(&self, stack: &[Arg], result: (usize, usize), trace: &mut Trace) {
        let trees: usize = stack.iter().map(|a| self.stored_bytes(&a.nodes)).sum();
        let tokens: usize = stack.iter().map(|a| a.tokens.len()).sum();
        let (trees, tokens) = (trees + result.0, tokens + result.1);
        trace.peak_entries = trace.peak_entries.max(stack.len());
        trace.peak_trees = trace.peak_trees.max(trees);
        trace.peak_tokens = trace.peak_tokens.max(tokens);
        trace.peak_live = trace.peak_live.max(trees + tokens);
    }

    /// Runs steps `range` of the proof on `stack`. Only syntax steps are met: a step that makes a
    /// goal is a fault. A saved step runs the steps of the smallest goal that holds its marker,
    /// from that goal's first step to the marker, keeps the entry that leaves on top and drops the
    /// others.
    fn run(
        &self,
        p: &Proof,
        range: (usize, usize),
        stack: &mut Vec<Arg>,
        trace: &mut Trace,
        depth: usize,
    ) -> Result<(), Fault> {
        let a = &self.library.assertions[p.theorem];
        let (hyps, refs) = (a.hypotheses.len(), a.references.len());
        for i in range.0..range.1 {
            let Step::Number(k) = p.steps[i] else {
                trace.markers += 1;
                continue;
            };
            if p.makes_goal[i] {
                return Err(Fault::GoalInFloat);
            }
            trace.executed += 1;
            trace.listed += usize::from(depth == 0);
            if k < hyps {
                match &a.hypotheses[k] {
                    Hypothesis::Float { variable, .. } => stack.push(self.leaf(variable)),
                    Hypothesis::Essential(_) => return Err(Fault::GoalInFloat),
                }
            } else if k < hyps + refs {
                match &a.references[k - hyps] {
                    Reference::Dummy(v) => stack.push(self.leaf(&v.name)),
                    Reference::Invalid(_) => return Err(Fault::Variable),
                    Reference::Assertion(j) => {
                        let syntax = &self.library.assertions[*j];
                        let args = stack.split_off(stack.len() - syntax.hypotheses.len());
                        let mut theorems: Vec<usize> =
                            args.iter().flat_map(|x| x.theorems.clone()).collect();
                        if syntax.theorem {
                            theorems.push(*j);
                        }
                        theorems.sort_unstable();
                        theorems.dedup();
                        stack.push(Arg {
                            nodes: self.replace_tree(*j, &args)?,
                            tokens: self.replace_tokens(*j, &syntax.conclusion, &args),
                            theorems,
                        });
                    }
                }
            } else {
                let s = &p.saved[k - hyps - refs];
                if s.goal {
                    return Err(Fault::GoalInFloat);
                }
                let (before, base) = (trace.executed, stack.len());
                trace.nest = trace.nest.max(depth + 1);
                self.run(p, (s.from, s.marker), stack, trace, depth + 1)?;
                if stack.len() != base + 1 {
                    return Err(Fault::Saved);
                }
                if depth == 0 {
                    trace.rebuilds.push(Rebuild {
                        steps: trace.executed - before,
                        nodes: stack[base].nodes.len(),
                    });
                }
            }
            if depth == 0 && trace.full.is_none() && stack.len() == trace.floats {
                trace.full = Some(i + 1);
            }
            self.observe(stack, (0, 0), trace);
        }
        Ok(())
    }

    /// The end of the float arguments of the goal whose steps lie in `from` to `to`: the step
    /// after the one that completes the entry of the last float. The entries of all the goal's
    /// hypotheses are skimmed for it, each as the step that completes it.
    pub fn float_end(&self, p: &Proof, from: usize, to: usize, floats: usize, all: usize) -> usize {
        let mut ends: Vec<usize> = Vec::new();
        for i in from..to {
            if let Step::Number(_) = p.steps[i] {
                ends.truncate(ends.len() - p.takes[i]);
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

    /// The statement of a goal that applies an assertion, built by replacement: the root of a
    /// theorem too, which the pass takes from the stored conclusion instead.
    pub fn replacement(&self, p: &Proof, row: &Row) -> Result<Built, Fault> {
        assert_eq!(row.by & 0x8000, 0, "a goal that applies an assertion");
        let j = usize::from(row.by);
        let a = &self.library.assertions[j];
        let floats = self.floats(j).len();
        let (from, to) = (p.at[&row.begin], p.at[&row.step]);
        let end = p.index(row.fend);
        let skim = self.float_end(p, from, to, floats, a.hypotheses.len());
        assert!(
            end >= skim && (skim..end).all(|i| matches!(p.steps[i], Step::Save)),
            "the column's end is the skim's, or past markers only"
        );
        let mut trace = Trace {
            skim,
            range: (from..to)
                .filter(|&i| matches!(p.steps[i], Step::Number(_)))
                .count(),
            end,
            floats,
            ..Trace::default()
        };
        let mut stack = Vec::new();
        self.run(p, (from, end), &mut stack, &mut trace, 0)?;
        if stack.len() != floats {
            return Err(Fault::Floats);
        }
        trace.first_full = if floats == 0 {
            from
        } else {
            trace.full.expect("the stack held the floats")
        };
        let nodes = self.replace_tree(j, &stack)?;
        let tokens = self.replace_tokens(j, &a.conclusion, &stack);
        let result = (self.stored_bytes(&nodes), tokens.len());
        self.observe(&stack, result, &mut trace);
        trace.theorems = stack.iter().flat_map(|x| x.theorems.clone()).collect();
        let tree = self.trees.items[j].last().and_then(Option::as_ref);
        let in_tree = |v: &str| {
            let tree = tree.expect("a tree");
            tree.nodes
                .iter()
                .any(|n| matches!(*n, Node::Variable(id) if self.name(id) == v))
        };
        let names = self.floats(j);
        trace.theorems_in_tree = (0..floats)
            .filter(|&k| in_tree(names[k]))
            .flat_map(|k| stack[k].theorems.clone())
            .collect();
        for list in [&mut trace.theorems, &mut trace.theorems_in_tree] {
            list.sort_unstable();
            list.dedup();
        }
        Ok(Built {
            typecode: a.conclusion[0].clone(),
            nodes,
            tokens,
            trace,
        })
    }

    /// The stored conclusion of theorem `n`, when it has a stored tree.
    pub fn root(&self, n: usize) -> Option<Built> {
        let a = &self.library.assertions[n];
        let tree = self.trees.items[n].last()?.as_ref()?;
        Some(Built {
            typecode: a.conclusion[0].clone(),
            nodes: tree.nodes.clone(),
            tokens: a.conclusion[1..].to_vec(),
            trace: Trace::default(),
        })
    }

    /// The stored statement of the `rank`th essential hypothesis of theorem `n`, from 1, when it
    /// has a stored tree.
    pub fn hypothesis(&self, n: usize, rank: usize) -> Option<Built> {
        let a = &self.library.assertions[n];
        let essentials = a.hypotheses.iter().filter_map(|h| match h {
            Hypothesis::Essential(symbols) => Some(symbols),
            Hypothesis::Float { .. } => None,
        });
        let symbols = essentials.clone().nth(rank - 1).expect("the hypothesis");
        let tree = self.trees.items[n][rank - 1].as_ref()?;
        Some(Built {
            typecode: symbols[0].clone(),
            nodes: tree.nodes.clone(),
            tokens: symbols[1..].to_vec(),
            trace: Trace::default(),
        })
    }
}
