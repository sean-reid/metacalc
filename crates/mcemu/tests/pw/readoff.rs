//! What a built tree says: its size in the library's stored format, its tokens and its shape,
//! read off with the syntax table and the shapes section.

use crate::statement::Context;
use mcpack::library::Node;
use mcui::expr::Shape;

/// Syntax table indexes and variable numbers below this take one byte in a stored tree, the rest
/// an escape byte and one more.
const INLINE: usize = 127;
/// The longest tree whose length is one byte; longer ones are FFh and two bytes.
const SHORT_TREE: usize = 253;

impl Context<'_> {
    /// Syntax axiom `index` of the table: its assertion, its arity and its shape bytes.
    fn axiom(&self, index: usize) -> (usize, usize, &[u8]) {
        let axiom = &self.trees.syntax[index];
        (axiom.assertion, axiom.arity, &self.shapes.axioms[index])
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

    /// The tokens of the subtree at `at`, read off the tree with the shapes: each syntax axiom's
    /// constants are those of its own conclusion, in order, and each shape byte says which child
    /// goes where. `at` moves past the subtree.
    pub fn tokens_of(&self, nodes: &[Node], at: &mut usize) -> Vec<String> {
        let node = nodes[*at];
        *at += 1;
        match node {
            Node::Variable(id) => vec![self.name(id).to_string()],
            Node::Axiom(index) => {
                let (assertion, arity, shape) = self.axiom(index);
                let children: Vec<Vec<String>> =
                    (0..arity).map(|_| self.tokens_of(nodes, at)).collect();
                let conclusion = &self.library.assertions[assertion].conclusion;
                let mut constants = conclusion[1..]
                    .iter()
                    .filter(|s| self.constants.contains(s.as_str()));
                let mut out = Vec::new();
                for &part in shape {
                    match part {
                        0 => out.push(constants.next().expect("a constant").clone()),
                        k => out.extend(children[usize::from(k) - 1].iter().cloned()),
                    }
                }
                assert!(
                    constants.next().is_none(),
                    "every constant has a shape byte"
                );
                out
            }
        }
    }

    /// The tree at `at` as the model's shape type holds it: the constants of each syntax axiom and
    /// the children where the shape bytes put them, a variable a leaf of its name.
    pub fn shape_at(&self, nodes: &[Node], at: &mut usize) -> Shape {
        let node = nodes[*at];
        *at += 1;
        match node {
            Node::Variable(id) => Shape::leaf(self.name(id)),
            Node::Axiom(index) => {
                let (assertion, arity, shape) = self.axiom(index);
                let mut children: Vec<Option<Shape>> =
                    (0..arity).map(|_| Some(self.shape_at(nodes, at))).collect();
                let conclusion = &self.library.assertions[assertion].conclusion;
                let mut constants = conclusion[1..]
                    .iter()
                    .filter(|s| self.constants.contains(s.as_str()));
                let parts = shape
                    .iter()
                    .map(|&part| match part {
                        0 => Shape::tok(constants.next().expect("a constant")),
                        k => children[usize::from(k) - 1].take().expect("a child once"),
                    })
                    .collect();
                Shape::node(parts)
            }
        }
    }
}
