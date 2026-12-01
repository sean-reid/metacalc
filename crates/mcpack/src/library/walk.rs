//! The walk of a theorem's stored proof, as the calculator's walk (pw/pw.z80) reads it: one pass
//! over the proof's numbers on a stack of entries, a table of the distinct goals it makes, or the
//! status that ends the walk. It judges no statement, substitution or disjoint pair. Only the
//! first symbol of the theorem's conclusion, of its essential hypotheses and of each referenced
//! conclusion is compared with the provable typecode.
//!
//! It reads the library's bytes and not a decoded library, so that it refuses a record the
//! way the calculator does, and in the order the calculator meets the faults of a proof.

use super::{CHUNK, DUMMY, HEADER_LEN, SAVE, WIDE};

pub const MAX_ENTRIES: usize = 256;
pub const MAX_SAVED: usize = 256;
pub const MAX_GOALS: usize = 255;
pub const MAX_SUBGOALS: usize = 31;
pub const MAX_LINKS: usize = 360;
pub const MAX_REFS: usize = 192;
pub const MAX_HYPS: usize = 112;
pub const MAX_NODES: u32 = 0xFF_FFFF;

/// The limits the walk refuses past. Those of the calculator are `Caps::CALCULATOR`; a host that
/// wants a table of a proof past them lifts them with `Caps::NONE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub entries: usize,
    pub saved: usize,
    pub goals: usize,
    pub subgoals: usize,
    pub links: usize,
    pub refs: usize,
    pub hyps: usize,
    pub nodes: u32,
}

impl Caps {
    pub const CALCULATOR: Caps = Caps {
        entries: MAX_ENTRIES,
        saved: MAX_SAVED,
        goals: MAX_GOALS,
        subgoals: MAX_SUBGOALS,
        links: MAX_LINKS,
        refs: MAX_REFS,
        hyps: MAX_HYPS,
        nodes: MAX_NODES,
    };

    pub const NONE: Caps = Caps {
        entries: usize::MAX,
        saved: usize::MAX,
        goals: usize::MAX,
        subgoals: usize::MAX,
        links: usize::MAX,
        refs: usize::MAX,
        hyps: usize::MAX,
        nodes: u32::MAX,
    };
}

/// Why the walk of a stored proof ends without a table, numbered as the calculator numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Refusal {
    /// A record, directory entry or proof the format forbids, or that leaves its chunk or the library.
    Bad = 3,
    /// The number is not an assertion of the library.
    Index = 5,
    /// An axiom has no proof.
    Axiom = 9,
    /// A reference takes more entries than the stack holds.
    Underflow = 32,
    /// A number past the references and the saved steps made so far.
    BadRef = 33,
    /// A reference to an assertion at or after the theorem, used or not.
    Forward = 34,
    /// A save marker with an empty stack.
    SaveEmpty = 35,
    /// The proof ends with an empty stack.
    NoEntry = 36,
    /// The proof ends with more than one entry.
    ManyEntries = 37,
    /// A 256th distinct goal.
    Goals = 38,
    /// A 257th entry on the stack.
    Stack = 39,
    /// A 257th save marker.
    Saved = 40,
    /// A number of F0h to FEh with no byte after it.
    Cut = 41,
    /// The theorem concludes another typecode, or its proof ends on a syntax statement.
    Syntax = 42,
    /// A tree of more than 16,777,215 nodes.
    Total = 43,
    /// More than 192 references.
    Refs = 44,
    /// A subgoal past the 360th link.
    Links = 49,
    /// A 32nd subgoal of one goal.
    Subgoals = 50,
    /// More than 112 hypotheses.
    Hyps = 51,
}

impl Refusal {
    pub const ALL: [Refusal; 19] = [
        Refusal::Bad,
        Refusal::Index,
        Refusal::Axiom,
        Refusal::Underflow,
        Refusal::BadRef,
        Refusal::Forward,
        Refusal::SaveEmpty,
        Refusal::NoEntry,
        Refusal::ManyEntries,
        Refusal::Goals,
        Refusal::Stack,
        Refusal::Saved,
        Refusal::Cut,
        Refusal::Syntax,
        Refusal::Total,
        Refusal::Refs,
        Refusal::Links,
        Refusal::Subgoals,
        Refusal::Hyps,
    ];

    /// The calculator's status number.
    pub fn status(self) -> u8 {
        self as u8
    }
}

/// One distinct goal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The address, in bank B, of the step that proves the goal.
    pub step: u16,
    /// The address of the first step of the first entry that step takes, else its own.
    pub begin: u16,
    /// Where its float arguments end: the address of the first step of the first entry after
    /// the floats among those its step takes, else its own address.
    pub fend: u16,
    /// 8000h + the hypothesis's number among the essential ones, or the assertion's number.
    pub by: u16,
    pub subgoals: Vec<u8>,
    pub size: u32,
}

/// The goals of a proof in the order the walk makes them, the root last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub rows: Vec<Row>,
    /// For each save marker in order: the address of the first step of the entry it saves and
    /// the address of the marker.
    pub saved: Vec<(u16, u16)>,
    pub steps: u16,
    pub links: u16,
    pub total: u32,
}

enum Hyp {
    Float,
    /// The first symbol, when the statement has one.
    Essential(Option<u8>),
}

struct Record {
    theorem: bool,
    hyps: Vec<Hyp>,
    first: u8,
    refs: Vec<u16>,
    /// The offset of the proof's first byte and its length.
    proof: (usize, usize),
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn take(&mut self, len: usize) -> Result<&[u8], Refusal> {
        let end = self.pos.checked_add(len).ok_or(Refusal::Bad)?;
        let got = self.bytes.get(self.pos..end).ok_or(Refusal::Bad)?;
        self.pos = end;
        Ok(got)
    }

    fn u8(&mut self) -> Result<u8, Refusal> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<usize, Refusal> {
        let b = self.take(2)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    }
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// The record of assertion `n`, read from inside its chunk. A theorem's reference list and
/// proof are read too when `whole`.
fn record(bytes: &[u8], n: usize, whole: bool) -> Result<Record, Refusal> {
    let directory = u32_at(bytes, HEADER_LEN - 4).ok_or(Refusal::Bad)?;
    let at = directory.checked_add(4 * n).ok_or(Refusal::Bad)?;
    let offset = u32_at(bytes, at).ok_or(Refusal::Bad)?;
    if bytes[at + 3] != 0 || offset >= bytes.len() {
        return Err(Refusal::Bad);
    }
    let end = ((offset / CHUNK + 1) * CHUNK).min(bytes.len());
    let mut cur = Cursor {
        bytes: &bytes[..end],
        pos: offset,
    };
    let theorem = match cur.u8()? {
        0 => false,
        1 => true,
        _ => return Err(Refusal::Bad),
    };
    let label = usize::from(cur.u8()?);
    cur.take(label)?;
    let mut hyps = Vec::new();
    for _ in 0..cur.u8()? {
        hyps.push(match cur.u8()? {
            0 => {
                cur.take(1)?;
                Hyp::Float
            }
            1 => {
                let len = usize::from(cur.u8()?);
                Hyp::Essential(cur.take(len)?.first().copied())
            }
            _ => return Err(Refusal::Bad),
        });
    }
    let pairs = cur.u16()?;
    cur.take(2 * pairs)?;
    let len = usize::from(cur.u8()?);
    let first = *cur.take(len)?.first().ok_or(Refusal::Bad)?;
    let mut record = Record {
        theorem,
        hyps,
        first,
        refs: Vec::new(),
        proof: (0, 0),
    };
    if theorem && whole {
        let pairs = cur.u16()?;
        cur.take(2 * pairs)?;
        for _ in 0..cur.u16()? {
            record.refs.push(cur.u16()? as u16);
        }
        let len = cur.u16()?;
        cur.take(len)?;
        record.proof = (cur.pos - len, len);
    }
    Ok(record)
}

/// The bank B address of the first step of theorem `n`'s proof, when its record reads.
pub fn proof_base(bytes: &[u8], n: usize) -> Option<u16> {
    let r = record(bytes, n, true).ok()?;
    Some(0x8000 | (r.proof.0 & 0x3FFF) as u16)
}

#[derive(Clone, Copy)]
struct Entry {
    goal: Option<usize>,
    start: u16,
}

struct Memo {
    take: usize,
    floats: usize,
    goal: bool,
    by: u16,
}

/// The table of theorem `n` of the library `bytes`, where `provable` is the id of the provable
/// typecode, or the first refusal of the walk, in the order of pw/pw.z80's header.
pub fn walk(bytes: &[u8], n: usize, provable: u8) -> Result<Table, Refusal> {
    walk_within(bytes, n, provable, &Caps::CALCULATOR)
}

/// [`walk`] with other limits.
pub fn walk_within(bytes: &[u8], n: usize, provable: u8, caps: &Caps) -> Result<Table, Refusal> {
    let count = bytes.get(14..16).ok_or(Refusal::Bad)?;
    if n >= usize::from(u16::from_le_bytes([count[0], count[1]])) {
        return Err(Refusal::Index);
    }
    let own = record(bytes, n, true)?;
    if !own.theorem {
        return Err(Refusal::Axiom);
    }
    if own.first != provable {
        return Err(Refusal::Syntax);
    }
    if own.refs.len() > caps.refs {
        return Err(Refusal::Refs);
    }
    if own.hyps.len() > caps.hyps {
        return Err(Refusal::Hyps);
    }
    let ranks = ranks(&own, provable);
    let mut memos = Vec::with_capacity(own.refs.len());
    for &r in &own.refs {
        if r >= DUMMY {
            memos.push(Memo {
                take: 0,
                floats: 0,
                goal: false,
                by: DUMMY,
            });
            continue;
        }
        if usize::from(r) >= n {
            return Err(Refusal::Forward);
        }
        let head = record(bytes, usize::from(r), false)?;
        memos.push(Memo {
            take: head.hyps.len(),
            floats: head.hyps.iter().filter(|h| matches!(h, Hyp::Float)).count(),
            goal: head.first == provable,
            by: r,
        });
    }
    let (start, len) = own.proof;
    let walk = Walk {
        caps,
        base: 0x8000 | (start & 0x3FFF) as u16,
        hyps: own.hyps.len(),
        ranks: &ranks,
        memos: &memos,
    };
    walk.run(&bytes[start..start + len])
}

/// For each hypothesis of the theorem, 0 for a statement that is no goal, else the rank of an
/// essential hypothesis among the essential ones, from 1.
fn ranks(own: &Record, provable: u8) -> Vec<u16> {
    let mut rank = 0;
    own.hyps
        .iter()
        .map(|h| match h {
            Hyp::Float => 0,
            Hyp::Essential(first) => {
                rank += 1;
                if *first == Some(provable) { rank } else { 0 }
            }
        })
        .collect()
}

/// What the pass over the proof's numbers needs of the reads before it.
struct Walk<'a> {
    caps: &'a Caps,
    base: u16,
    hyps: usize,
    ranks: &'a [u16],
    memos: &'a [Memo],
}

impl Walk<'_> {
    fn run(&self, steps: &[u8]) -> Result<Table, Refusal> {
        let (hyps, memos, ranks, caps, base) =
            (self.hyps, self.memos, self.ranks, self.caps, self.base);
        let refs = memos.len();
        let mut rows: Vec<Row> = Vec::new();
        let mut stack: Vec<Entry> = Vec::new();
        let mut saved: Vec<Option<usize>> = Vec::new();
        let mut columns: Vec<(u16, u16)> = Vec::new();
        let (mut numbers, mut links) = (0u16, 0usize);
        let mut pos = 0;
        let push = |stack: &mut Vec<Entry>, entry: Entry| {
            if stack.len() >= caps.entries {
                return Err(Refusal::Stack);
            }
            stack.push(entry);
            Ok(())
        };
        while pos < steps.len() {
            let here = base + pos as u16;
            let byte = steps[pos];
            if byte == SAVE {
                let top = stack.last().ok_or(Refusal::SaveEmpty)?;
                if saved.len() >= caps.saved {
                    return Err(Refusal::Saved);
                }
                columns.push((top.start, here));
                saved.push(top.goal);
                pos += 1;
                continue;
            }
            let k = if byte >= WIDE {
                let low = *steps.get(pos + 1).ok_or(Refusal::Cut)?;
                pos += 2;
                usize::from(WIDE) + (usize::from(byte - WIDE) << 8 | usize::from(low))
            } else {
                pos += 1;
                usize::from(byte)
            };
            numbers += 1;
            if k < hyps {
                let mut entry = Entry {
                    goal: None,
                    start: here,
                };
                if ranks[k] != 0 {
                    entry.goal = Some(make(
                        caps,
                        &mut rows,
                        0x8000 | ranks[k],
                        (here, here, here),
                        &[],
                        0,
                    )?);
                }
                push(&mut stack, entry)?;
            } else if k - hyps < refs {
                let memo = &memos[k - hyps];
                let from = stack
                    .len()
                    .checked_sub(memo.take)
                    .ok_or(Refusal::Underflow)?;
                let begin = stack.get(from).map_or(here, |e| e.start);
                let mut entry = Entry {
                    goal: None,
                    start: begin,
                };
                if memo.goal {
                    let fend = stack.get(from + memo.floats).map_or(here, |e| e.start);
                    let mut subgoals = Vec::new();
                    let mut acc = 0u32;
                    for goal in stack[from..].iter().filter_map(|e| e.goal) {
                        if subgoals.len() >= caps.subgoals {
                            return Err(Refusal::Subgoals);
                        }
                        if links >= caps.links {
                            return Err(Refusal::Links);
                        }
                        links += 1;
                        subgoals.push(goal as u8);
                        acc = acc
                            .checked_add(rows[goal].size)
                            .filter(|&a| a <= caps.nodes)
                            .ok_or(Refusal::Total)?;
                    }
                    entry.goal = Some(make(
                        caps,
                        &mut rows,
                        memo.by,
                        (here, begin, fend),
                        &subgoals,
                        acc,
                    )?);
                }
                stack.truncate(from);
                push(&mut stack, entry)?;
            } else {
                let index = k - hyps - refs;
                let goal = *saved.get(index).ok_or(Refusal::BadRef)?;
                push(&mut stack, Entry { goal, start: here })?;
            }
        }
        let root = match stack.as_slice() {
            [] => return Err(Refusal::NoEntry),
            [one] => one.goal.ok_or(Refusal::Syntax)?,
            _ => return Err(Refusal::ManyEntries),
        };
        Ok(Table {
            saved: columns,
            steps: numbers,
            links: links as u16,
            total: rows[root].size,
            rows,
        })
    }
}

/// Adds a goal of subgoals whose sizes add up to `acc`. `places` is its step, begin and fend.
fn make(
    caps: &Caps,
    rows: &mut Vec<Row>,
    by: u16,
    places: (u16, u16, u16),
    subgoals: &[u8],
    acc: u32,
) -> Result<usize, Refusal> {
    if rows.len() >= caps.goals {
        return Err(Refusal::Goals);
    }
    let size = acc
        .checked_add(1)
        .filter(|&s| s <= caps.nodes)
        .ok_or(Refusal::Total)?;
    rows.push(Row {
        step: places.0,
        begin: places.1,
        fend: places.2,
        by,
        subgoals: subgoals.to_vec(),
        size,
    });
    Ok(rows.len() - 1)
}
