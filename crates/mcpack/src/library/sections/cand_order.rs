use super::{CANDIDATE_ORDER, Cursor, Entry, Node, SectionError, Tree, Trees, Writer};
use crate::library::PackError;

/// Bytes of one entry: the assertion number (u16), c1 and c2.
pub const ENTRY_WIDTH: usize = 4;
/// A child that is a syntax axiom of index 127 or above.
pub const CHILD_LONG: u8 = 0x7F;
/// A child that is a variable.
pub const CHILD_VARIABLE: u8 = 0x80;
/// The root has no such child, or the conclusion is a bare variable.
pub const CHILD_NONE: u8 = 0xFF;

/// One provable assertion with a conclusion tree: its number and the roots of the first and the
/// second child of its conclusion's root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandidateEntry {
    pub number: u16,
    pub c1: u8,
    pub c2: u8,
}

/// The assertions a goal can fit, best first: grouped in runs by the top syntax axiom of the
/// conclusion in the syntax table's order, larger conclusions first and a tie to the lower number,
/// then the run of bare variable conclusions. `starts[s]` is where the run of syntax axiom `s`
/// begins and `starts[tops]` where the bare run does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateOrder {
    pub starts: Vec<u16>,
    pub entries: Vec<CandidateEntry>,
}

/// Bytes of the section for `tops` syntax axioms and `count` entries.
pub fn section_len(tops: usize, count: usize) -> usize {
    6 + 2 * tops + ENTRY_WIDTH * count
}

/// What a conclusion tree contributes to the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Head {
    /// The syntax index of the root, `None` for a bare variable.
    pub top: Option<usize>,
    /// The syntax nodes of the tree.
    pub size: usize,
    pub c1: u8,
    pub c2: u8,
}

fn child_code(node: Node) -> u8 {
    match node {
        Node::Axiom(index) => index.min(CHILD_LONG as usize) as u8,
        Node::Variable(_) => CHILD_VARIABLE,
    }
}

/// The head of `tree`, `arity` giving the children of a syntax axiom by its index.
pub(super) fn head(tree: &Tree, arity: impl Fn(usize) -> usize) -> Option<Head> {
    let nodes = &tree.nodes;
    let Node::Axiom(top) = *nodes.first()? else {
        return Some(Head {
            top: None,
            size: 0,
            c1: CHILD_NONE,
            c2: CHILD_NONE,
        });
    };
    let size = nodes.iter().filter(|n| matches!(n, Node::Axiom(_))).count();
    let roots = arity(top);
    let mut codes = [CHILD_NONE; 2];
    let mut at = 1;
    for code in codes.iter_mut().take(roots) {
        *code = child_code(*nodes.get(at)?);
        let mut open = 1;
        while open > 0 {
            open += match *nodes.get(at)? {
                Node::Axiom(index) => arity(index),
                Node::Variable(_) => 0,
            };
            open -= 1;
            at += 1;
        }
    }
    Some(Head {
        top: Some(top),
        size,
        c1: codes[0],
        c2: codes[1],
    })
}

pub(super) fn encode(
    w: &mut Writer,
    tops: usize,
    heads: &[(usize, Head)],
) -> Result<(), PackError> {
    let too_large = || PackError::SectionTooLarge;
    let len = section_len(tops, heads.len());
    if len > usize::from(u16::MAX) {
        return Err(too_large());
    }
    let mut keyed: Vec<_> = heads
        .iter()
        .map(|&(number, h)| {
            let key = match h.top {
                Some(top) => (false, top, std::cmp::Reverse(h.size), number),
                None => (true, 0, std::cmp::Reverse(0), number),
            };
            (key, h)
        })
        .collect();
    keyed.sort_unstable_by_key(|&(key, _)| key);
    w.open(CANDIDATE_ORDER);
    w.put(&(keyed.len() as u16).to_le_bytes());
    w.put(&(tops as u16).to_le_bytes());
    let headed = keyed.iter().filter(|(key, _)| !key.0).count();
    for run in 0..=tops {
        let start = if run == tops {
            headed
        } else {
            keyed
                .iter()
                .filter(|(key, _)| !key.0 && key.1 < run)
                .count()
        };
        w.put(&(start as u16).to_le_bytes());
    }
    for ((_, _, _, number), h) in keyed {
        w.put(&(number as u16).to_le_bytes());
        w.put(&[h.c1, h.c2]);
    }
    w.close();
    Ok(())
}

pub(super) fn decode(
    bytes: &[u8],
    entry: &Entry,
    assertions: usize,
    trees: &Trees,
) -> Result<CandidateOrder, SectionError> {
    let bad = SectionError::CandidateOrder;
    let mut cur = Cursor::new(bytes, entry.offset, entry.offset + entry.length);
    let count = cur.u16().ok_or(bad)?;
    let tops = cur.u16().ok_or(bad)?;
    if entry.length != section_len(tops, count) || count > assertions || tops != trees.syntax.len()
    {
        return Err(bad);
    }
    let mut starts: Vec<u16> = Vec::with_capacity(tops + 1);
    for _ in 0..=tops {
        let start = cur.u16().ok_or(bad)?;
        if start > count || starts.last().is_some_and(|&last| usize::from(last) > start) {
            return Err(bad);
        }
        starts.push(start as u16);
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let number = cur.u16().ok_or(bad)?;
        if number >= assertions {
            return Err(bad);
        }
        let pair = cur.take(2).ok_or(bad)?;
        entries.push(CandidateEntry {
            number: number as u16,
            c1: pair[0],
            c2: pair[1],
        });
    }
    Ok(CandidateOrder { starts, entries })
}
