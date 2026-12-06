use crate::support::*;
use mcedit::{Catalog, Store, TermId, fits};
use mcpack::library::Node;
use mcpack::mm::{self, Grammar, StmtId};
use std::collections::HashMap;
use std::rc::Rc;

pub const ST_MORE: u8 = 11;
pub const ST_END: u8 = 12;
pub const ST_REFUSED: u8 = 13;

/// Where a test puts the caller's block, the goal and the packed arity table (64 bytes), all in bank B.
#[derive(Clone, Copy)]
pub struct Place {
    pub block: u16,
    pub goal: u16,
    pub arities: u16,
}

/// The scratch area bank B keeps for tests in the reader's image.
pub const READER: Place = Place {
    block: 0xA800,
    arities: 0xA810,
    goal: 0xA8A0,
};

/// What the library's trees section holds, as the host decoder reads it.
pub struct Host {
    pub arities: Vec<u8>,
    pub syntax: Vec<u16>,
    /// Each assertion's conclusion in the goal encoding, none where the grammar read nothing.
    pub conclusions: Vec<Option<Vec<u8>>>,
    /// The candidate order section's assertion numbers, in its order.
    pub order: Vec<u16>,
    /// The candidate order section's run starts.
    pub starts: Vec<u16>,
    /// The two child bytes of each entry of the order.
    pub children: Vec<(u8, u8)>,
}

/// What lib_scan does with an entry of the walk, by the header's rules, and what it costs in units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Skipped,
    Refused,
    Compared,
}

impl Host {
    pub fn of(bytes: &[u8]) -> Host {
        let library = decoded(bytes);
        let constants = library.constants.len();
        let sections = library.sections.unwrap();
        let candidate = sections.candidate_order.unwrap();
        let trees = sections.trees.unwrap();
        let conclusions = trees
            .items
            .iter()
            .map(|item| {
                item.last().unwrap().as_ref().map(|tree| {
                    tree.nodes
                        .iter()
                        .map(|node| match *node {
                            Node::Axiom(i) => {
                                assert!(i < 127);
                                i as u8
                            }
                            Node::Variable(v) => {
                                assert!(v >= constants && v - constants < 127);
                                0x80 + (v - constants) as u8
                            }
                        })
                        .collect()
                })
            })
            .collect();
        Host {
            arities: trees.syntax.iter().map(|s| s.arity as u8).collect(),
            syntax: trees.syntax.iter().map(|s| s.assertion as u16).collect(),
            conclusions,
            order: candidate.entries.iter().map(|e| e.number).collect(),
            starts: candidate.starts,
            children: candidate.entries.iter().map(|e| (e.c1, e.c2)).collect(),
        }
    }

    /// The end of the subterm at `at`: a goal's unknown is two bytes.
    pub fn end(&self, term: &[u8], at: usize) -> usize {
        match term[at] {
            0xFF => at + 2,
            b if b >= 0x80 => at + 1,
            b => (0..self.arities[usize::from(b)]).fold(at + 1, |p, _| self.end(term, p)),
        }
    }

    /// The structural rule as the header of lib_scan words it: the ends reached, or none.
    fn fits_at(&self, goal: &[u8], g: usize, tree: &[u8], t: usize) -> Option<(usize, usize)> {
        let a = tree[t];
        if a >= 0x80 {
            return Some((self.end(goal, g), t + 1));
        }
        match goal[g] {
            0xFF => Some((g + 2, self.end(tree, t))),
            b if b >= 0x80 => None,
            b if b != a => None,
            _ => {
                let (mut g, mut t) = (g + 1, t + 1);
                for _ in 0..self.arities[usize::from(a)] {
                    (g, t) = self.fits_at(goal, g, tree, t)?;
                }
                Some((g, t))
            }
        }
    }

    pub fn fits(&self, goal: &[u8], tree: &[u8]) -> bool {
        self.fits_at(goal, 0, tree, 0)
            .is_some_and(|(g, t)| g == goal.len() && t == tree.len())
    }

    /// The numbers lib_scan's walk of `goal` visits, in order: the run of its root, then the bare run.
    pub fn walk(&self, goal: &[u8]) -> Vec<u16> {
        let tops = self.arities.len();
        let at = |s: usize| usize::from(self.starts[s]);
        let run = if goal[0] < 0x80 {
            at(usize::from(goal[0]))..at(usize::from(goal[0]) + 1)
        } else {
            0..0
        };
        run.chain(at(tops)..self.order.len())
            .map(|i| self.order[i])
            .collect()
    }

    /// Whether an entry's child byte `e` passes the goal's byte `g` at that position, `None` where the goal has no
    /// child there.
    fn passes(e: u8, g: Option<u8>) -> bool {
        match g {
            None => e == 0x7F || e == 0x80 || e == 0xFF,
            Some(0xFF) => true,
            Some(g) if g >= 0x80 => e == 0x80,
            Some(g) => e == 0x80 || e == 0x7F || e == g,
        }
    }

    /// The class of place `place` in the walk of `goal` below `bound`: an entry at or above the bound is skipped, an
    /// entry of the root's run whose child bytes the goal does not pass is refused, the rest are compared.
    pub fn class(&self, goal: &[u8], bound: usize, place: usize) -> Class {
        let walk = self.walk(goal);
        if usize::from(walk[place]) >= bound {
            return Class::Skipped;
        }
        let root = usize::from(goal[0]);
        let run = if goal[0] < 0x80 {
            usize::from(self.starts[root + 1] - self.starts[root])
        } else {
            0
        };
        if place >= run {
            return Class::Compared;
        }
        let entry = usize::from(self.starts[root]) + place;
        let (c1, c2) = self.children[entry];
        let arity = self.arities[root];
        let first = (arity >= 1).then(|| goal[1]);
        let second = (arity >= 2).then(|| goal[self.end(goal, 1)]);
        if Self::passes(c1, first) && Self::passes(c2, second) {
            Class::Compared
        } else {
            Class::Refused
        }
    }

    /// The place of assertion `number` in the walk of `goal`.
    pub fn place(&self, goal: &[u8], number: usize) -> u16 {
        self.walk(goal)
            .iter()
            .position(|&n| usize::from(n) == number)
            .expect("the assertion is in the goal's walk") as u16
    }

    /// The assertions below `bound` the scan must find, in the section's order: a tree that fits
    /// by the header's rule, and not a syntax axiom.
    pub fn expected(&self, goal: &[u8], bound: usize) -> Vec<u16> {
        self.order
            .iter()
            .copied()
            .filter(|&n| {
                usize::from(n) < bound
                    && self.conclusions[usize::from(n)]
                        .as_ref()
                        .is_some_and(|tree| self.fits(goal, tree))
                    && !self.syntax.contains(&n)
            })
            .collect()
    }
}

/// The catalog of a source text, which lives as long as the test binary.
pub fn leaked_catalog(src: &str) -> Rc<Catalog<'static>> {
    let db: &'static mm::Database =
        Box::leak(Box::new(mm::parse(src.as_bytes().to_vec()).unwrap()));
    let grammar: &'static Grammar<'static> =
        Box::leak(Box::new(Grammar::new(db, &[("|-", "wff")]).unwrap()));
    Catalog::new(db, grammar, 0)
}

fn build(
    store: &mut Store,
    catalog: &Catalog,
    syntax: &[StmtId],
    goal: &[u8],
    at: usize,
) -> (TermId, usize) {
    let db = catalog.db;
    match goal[at] {
        0xFF => {
            let wff = db.syms.iter().position(|s| !s.is_var).unwrap() as u32;
            (store.new_meta(wff), at + 2)
        }
        b if b >= 0x80 => {
            let var = db.syms.iter().position(|s| s.is_var).unwrap() as u32;
            (store.var(var), at + 1)
        }
        b => {
            let stmt = syntax[usize::from(b)];
            let (mut kids, mut next) = (Vec::new(), at + 1);
            for _ in 0..db.stmt(stmt).frame.hyps.len() {
                let (kid, end) = build(store, catalog, syntax, goal, next);
                kids.push(kid);
                next = end;
            }
            (store.app(stmt, &kids), next)
        }
    }
}

/// The syntax axioms of a library in its syntax table's order, as statements of `catalog`.
pub fn syntax_stmts(catalog: &Catalog, host: &Host) -> Vec<StmtId> {
    host.syntax
        .iter()
        .map(|&n| catalog.assertion(usize::from(n)).unwrap())
        .collect()
}

/// What the model says lib_scan finds below `bound`: the run of the goal's root and then the bare
/// run of `Catalog::runs`, each assertion kept when its number is below the bound and `fits` says
/// so, in that order. `syntax` is the library's syntax table as statements.
pub fn model_hits(catalog: &Catalog, syntax: &[StmtId], goal: &[u8], bound: usize) -> Vec<u16> {
    let mut store = Store::new(catalog.db, HashMap::new());
    let (term, end) = build(&mut store, catalog, syntax, goal, 0);
    assert_eq!(end, goal.len(), "a whole goal");
    let top = (goal[0] < 0x80).then(|| syntax[usize::from(goal[0])]);
    let (run, bare) = catalog.runs(top);
    run.iter()
        .chain(bare)
        .filter_map(|&id| {
            let number = catalog.number(id).unwrap();
            let tree = catalog.parsed(id).unwrap();
            (number < bound && fits(&store, catalog.db, term, &tree.conclusion))
                .then_some(number as u16)
        })
        .collect()
}

pub struct Scan {
    pub status: u8,
    pub hl: u16,
    pub out: Out,
    pub next: u16,
    pub budget: u16,
}

/// The arity table of the engine packed as lib_pack packs it: four bits each, the even index in the
/// low half, 64 bytes. An entry above 15 is a bug of the caller.
pub fn pack(table: &[u8]) -> Vec<u8> {
    assert!(table.len() <= 128, "at most 128 entries");
    let mut out = vec![0u8; 64];
    for (i, &a) in table.iter().enumerate() {
        assert!(a <= 15, "an arity of {a} does not pack");
        out[i / 2] |= a << (4 * (i % 2));
    }
    out
}

/// As `pack` for the entries that fit and the first 128, for the tests that give lib_scan a table
/// the packer would refuse.
pub fn pack_lossy(table: &[u8]) -> Vec<u8> {
    let kept: Vec<u8> = table.iter().take(128).map(|a| a & 15).collect();
    pack(&kept)
}

impl Rig {
    /// One call of lib_scan: the block and the goal are written first, and the arities too when
    /// they are given (the table is otherwise where `place` says already).
    pub fn scan_call(
        &mut self,
        place: Place,
        block: [u16; 4],
        goal: &[u8],
        arities: Option<&[u8]>,
        regs: Option<Regs>,
    ) -> Scan {
        let mut bytes = Vec::new();
        for word in block {
            bytes.extend(word.to_le_bytes());
        }
        self.poke(place.block, &bytes);
        if let Some(table) = arities {
            self.poke(place.arities, &pack_lossy(table));
        }
        self.poke(place.goal, goal);
        let regs = regs.unwrap_or(Regs {
            a: 0xA5,
            bc: goal.len() as u16,
            de: place.goal,
            hl: place.block,
            ..Regs::default()
        });
        let out = self.call("LIB_SCAN", regs);
        let after = self.peek(place.block, 8);
        Scan {
            status: out.status(),
            hl: out.hl,
            out,
            next: u16::from_le_bytes([after[0], after[1]]),
            budget: u16::from_le_bytes([after[4], after[5]]),
        }
    }

    /// Every number lib_scan finds below `bound` at `budget` assertions a call, and the calls made.
    pub fn scan_all(
        &mut self,
        place: Place,
        goal: &[u8],
        host: &Host,
        bound: u16,
        budget: u16,
    ) -> (Vec<u16>, usize) {
        let (mut found, mut calls, mut next) = (Vec::new(), 0, 0u16);
        loop {
            let s = self.scan_call(
                place,
                [next, bound, budget, place.arities],
                goal,
                Some(&host.arities),
                None,
            );
            calls += 1;
            assert!(calls < 100_000, "the scan does not end");
            match s.status {
                ST_OK => {
                    found.push(s.hl);
                    assert_eq!(
                        s.next,
                        host.place(goal, usize::from(s.hl)) + 1,
                        "the block's next is the place after the hit"
                    );
                    next = s.next;
                }
                ST_MORE => {
                    assert!(
                        s.budget < 8,
                        "a call that says more has less than a compare left"
                    );
                    next = s.next;
                }
                ST_END => return (found, calls),
                other => panic!("status {other} at {next} goal {goal:02X?}"),
            }
        }
    }
}

/// Goals from a conclusion: itself, and with each of a spread of subterms an unknown.
pub fn goals_from(host: &Host, tree: &[u8], id: u8) -> Vec<Vec<u8>> {
    let mut out = vec![tree.to_vec()];
    for at in 0..tree.len() {
        if at % 3 != 0 && at + 1 != tree.len() {
            continue;
        }
        let end = host.end(tree, at);
        let mut goal = tree[..at].to_vec();
        goal.extend([0xFF, id]);
        goal.extend(&tree[end..]);
        out.push(goal);
    }
    out
}

pub fn goal_ok(host: &Host, goal: &[u8]) -> bool {
    goal.len() <= 192 && goal[0] != 0xFF && host.end(goal, 0) == goal.len()
}
