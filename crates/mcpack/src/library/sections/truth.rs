use super::cand_order::{Head, head};
use super::trees::PROVABLE;
use super::{CandidateOrder, GlyphMap, Node, Part, Shapes, Title, Tree, Trees};
use crate::library::{Hypothesis, Library};
use std::fmt;

/// Why a library's sections are not true to its records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionCheckError(pub String);

impl fmt::Display for SectionCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SectionCheckError {}

/// Checks that no title names an earlier assertion than the title before it.
pub fn titles_in_order(titles: &[Title]) -> Result<(), SectionCheckError> {
    match titles.windows(2).find(|w| w[0].assertion > w[1].assertion) {
        Some(pair) => Err(SectionCheckError(format!(
            "title {:?} comes before {:?} but names a later assertion",
            pair[1].text, pair[0].text
        ))),
        None => Ok(()),
    }
}

/// Checks every section of a decoded library against its records; a library without sections
/// passes.
pub fn verify_sections(library: &Library) -> Result<(), SectionCheckError> {
    let Some(sections) = &library.sections else {
        return Ok(());
    };
    if let Some(titles) = &sections.titles {
        titles_in_order(titles)?;
    }
    if let Some(map) = &sections.glyphs {
        let names: Vec<&str> = library
            .constants
            .iter()
            .chain(library.variables.iter().map(|v| &v.name))
            .map(String::as_str)
            .collect();
        let want = GlyphMap::of(&names).map_err(|e| SectionCheckError(format!("{e:?}")))?;
        if map.fingerprint != want.fingerprint {
            return Err(SectionCheckError(format!(
                "the glyph map is for font table {:04X}, this build has {:04X}",
                map.fingerprint, want.fingerprint
            )));
        }
        let mut wrong = map.symbols.iter().zip(&want.symbols).zip(&names);
        if let Some((_, name)) = wrong.find(|((got, want), _)| got != want) {
            return Err(SectionCheckError(format!(
                "the glyph map disagrees with the font for {name}"
            )));
        }
    }
    if let Some(kinds) = &sections.kinds {
        let wrong = library
            .assertions
            .iter()
            .zip(&kinds.theorems)
            .find(|(a, theorem)| a.theorem != **theorem);
        if let Some((assertion, _)) = wrong {
            return Err(SectionCheckError(format!(
                "the kinds section disagrees with the record of {}",
                assertion.label
            )));
        }
    }
    if let Some(trees) = &sections.trees {
        check_trees(library, trees)?;
        if let Some(shapes) = &sections.shapes {
            check_shapes(library, trees, shapes)?;
        }
        if let Some(order) = &sections.candidate_order {
            check_candidate_order(library, trees, order)?;
        }
    }
    Ok(())
}

/// The typecode of the root of `tree` and how many tokens it expands to, when every child has
/// the typecode of the float it stands for and no node expands past `limit` tokens.
fn measure<'a>(
    library: &'a Library,
    trees: &Trees,
    tree: &Tree,
    limit: usize,
) -> Option<(&'a str, usize)> {
    let mut values: Vec<(&str, usize)> = Vec::new();
    for node in tree.nodes.iter().rev() {
        let value = match *node {
            Node::Variable(id) => {
                let variable = library
                    .variables
                    .get(id.checked_sub(library.constants.len())?)?;
                (variable.typecode.as_str(), 1)
            }
            Node::Axiom(index) => {
                let axiom = trees.syntax.get(index)?;
                let source = &library.assertions[axiom.assertion];
                let at = values.len().checked_sub(axiom.arity)?;
                let mut children = values.split_off(at);
                children.reverse();
                for (child, hypothesis) in children.iter().zip(&source.hypotheses) {
                    match hypothesis {
                        Hypothesis::Float { typecode, .. } if typecode == child.0 => {}
                        _ => return None,
                    }
                }
                let length = axiom.parts.iter().fold(0usize, |sum, part| {
                    sum.saturating_add(match part {
                        Part::Token(_) => 1,
                        Part::Child(slot) => children[*slot].1,
                    })
                });
                (source.conclusion.first()?.as_str(), length)
            }
        };
        if value.1 > limit {
            return None;
        }
        values.push(value);
    }
    let root = values.pop()?;
    values.is_empty().then_some(root)
}

fn check_shapes(
    library: &Library,
    trees: &Trees,
    shapes: &Shapes,
) -> Result<(), SectionCheckError> {
    let want = trees.shapes();
    for ((axiom, got), want) in trees.syntax.iter().zip(&shapes.axioms).zip(&want.axioms) {
        if got != want {
            return Err(SectionCheckError(format!(
                "the shape stored for {} is not the parts of its statement",
                library.assertions[axiom.assertion].label
            )));
        }
    }
    Ok(())
}

fn check_trees(library: &Library, trees: &Trees) -> Result<(), SectionCheckError> {
    let name = |id: usize| -> &str {
        match id.checked_sub(library.constants.len()) {
            None => &library.constants[id],
            Some(var) => &library.variables[var].name,
        }
    };
    for axiom in &trees.syntax {
        let source = &library.assertions[axiom.assertion];
        if source.theorem {
            return Err(SectionCheckError(format!(
                "the syntax table names the theorem {}",
                source.label
            )));
        }
        if source.conclusion.first().map(String::as_str) == Some(PROVABLE.0) {
            return Err(SectionCheckError(format!(
                "the syntax table names the provable statement {}",
                source.label
            )));
        }
    }
    for (assertion, item) in library.assertions.iter().zip(&trees.items) {
        let essentials = assertion.hypotheses.iter().filter_map(|h| match h {
            Hypothesis::Essential(expr) => Some(expr),
            Hypothesis::Float { .. } => None,
        });
        let statements = essentials.chain([&assertion.conclusion]);
        for (statement, tree) in statements.zip(item) {
            let Some(tree) = tree else { continue };
            let tokens: Vec<&str> = statement.iter().skip(1).map(String::as_str).collect();
            let typecode = statement.first().map_or("", String::as_str);
            let fits = measure(library, trees, tree, tokens.len()).is_some_and(|(root, length)| {
                length == tokens.len() && (root == typecode || (typecode, root) == PROVABLE)
            });
            if !fits {
                return Err(SectionCheckError(format!(
                    "{}: a parse tree has the wrong size or typecodes for the statement `{}`",
                    assertion.label,
                    statement.join(" ")
                )));
            }
            let expanded = trees.fold(
                tree,
                |id| vec![name(id)],
                |parts, mut children| {
                    let mut out: Vec<&str> = Vec::new();
                    for part in parts {
                        match part {
                            Part::Token(token) => out.push(token),
                            Part::Child(slot) => out.append(&mut children[*slot]),
                        }
                    }
                    out
                },
            );
            if expanded.as_deref() != Some(tokens.as_slice()) {
                return Err(SectionCheckError(format!(
                    "{}: a parse tree does not expand to the statement `{}`",
                    assertion.label,
                    statement.join(" ")
                )));
            }
        }
    }
    Ok(())
}

/// Checks the candidate order against the library's records and trees.
fn check_candidate_order(
    library: &Library,
    trees: &Trees,
    order: &CandidateOrder,
) -> Result<(), SectionCheckError> {
    let fail = |text: String| Err(SectionCheckError(text));
    let label = |n: usize| library.assertions[n].label.as_str();
    let heads: Vec<Option<Head>> = library
        .assertions
        .iter()
        .zip(&trees.items)
        .map(|(assertion, item)| {
            let provable = assertion.conclusion.first().map(String::as_str) == Some(PROVABLE.0);
            let tree = item.last()?.as_ref().filter(|_| provable)?;
            head(tree, |i| trees.syntax[i].arity)
        })
        .collect();
    let tops = trees.syntax.len();
    let count = order.entries.len();
    if order.starts.len() != tops + 1 || order.starts.iter().any(|&s| usize::from(s) > count) {
        return fail("the run table does not fit the syntax table and the entries".into());
    }
    if order.starts.windows(2).any(|w| w[0] > w[1]) {
        return fail("the run table falls".into());
    }
    if order.starts[0] != 0 {
        return fail("the first run does not start at the first entry".into());
    }
    let mut seen = vec![false; heads.len()];
    let mut run = 0;
    let mut last: Option<(usize, Head)> = None;
    for (at, entry) in order.entries.iter().enumerate() {
        while run < tops + 1 && usize::from(order.starts[run]) <= at {
            run += 1;
        }
        let number = usize::from(entry.number);
        let Some(Some(head)) = heads.get(number) else {
            let text = library.assertions.get(number).map_or_else(
                || format!("entry {at} names assertion {number}, which the library does not have"),
                |a| {
                    format!(
                        "{} is listed in the candidate order but is not provable or has no conclusion tree",
                        a.label
                    )
                },
            );
            return fail(text);
        };
        if std::mem::replace(&mut seen[number], true) {
            return fail(format!(
                "{} is listed twice in the candidate order",
                label(number)
            ));
        }
        // `run` is one past the run holding this entry; the bare run is the last.
        let in_bare = run == tops + 1;
        match (head.top, in_bare) {
            (None, false) => {
                return fail(format!(
                    "{}, whose conclusion is a bare variable, is inside the run of a syntax axiom",
                    label(number)
                ));
            }
            (Some(_), true) => {
                return fail(format!(
                    "{}, whose conclusion has a syntax axiom at its root, is in the bare run",
                    label(number)
                ));
            }
            (Some(top), false) if top != run - 1 => {
                return fail(format!(
                    "{} is in a run that is not its conclusion's root",
                    label(number)
                ));
            }
            _ => {}
        }
        if let Some((before, prev)) = last.filter(|(_, prev)| prev.top == head.top) {
            if head.size > prev.size {
                return fail(format!(
                    "{} comes after {} in the candidate order but has a larger conclusion",
                    label(number),
                    label(before)
                ));
            }
            if head.size == prev.size && number < before {
                return fail(format!(
                    "{} and {} have conclusions of one size but their numbers fall",
                    label(before),
                    label(number)
                ));
            }
        }
        if (entry.c1, entry.c2) != (head.c1, head.c2) {
            return fail(format!(
                "{}: the child roots {:02X} {:02X} are not the {:02X} {:02X} its tree has",
                label(number),
                entry.c1,
                entry.c2,
                head.c1,
                head.c2
            ));
        }
        last = Some((number, *head));
    }
    match heads
        .iter()
        .zip(&seen)
        .position(|(h, &s)| h.is_some() && !s)
    {
        Some(n) => fail(format!("{} is missing from the candidate order", label(n))),
        None => Ok(()),
    }
}
