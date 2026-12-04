//! pw_goal and pw_goal_more against the host builder (statement.rs): every goal of a library, the
//! tree and the tokens the Z80 leaves, the goal's kind, the units it spent.

use crate::host::{Table, mirror};
use crate::libs::{LIBRARIES, shipped};
use crate::proofs::*;
use crate::rig::*;
use crate::sources::{equality_source, syntax_source};
use crate::statement::{Built, Context, Fault};
use crate::support::*;
use mcpack::library::{Library, Node, decode};

pub const GOAL: &str = "PW_GOAL";
pub const GOAL_MORE: &str = "PW_GOAL_MORE";
pub const NOT_FOUND: u8 = 0xE5;

/// The most calls of pw_goal_more one build can need. A call spends at least one unit or ends the
/// build, and the dearest goal of the test libraries spends 482 units (goalwide.rs), which a
/// budget of 1 makes 481 continues.
pub const MORE_CALLS_MAX: usize = 1_000;

/// Counts one continue of a build and fails past the most a build can need, with the status it
/// kept answering.
pub fn counted(calls: &mut usize, out: &Out, what: &str) {
    *calls += 1;
    assert!(
        *calls <= MORE_CALLS_MAX,
        "{what}: status {} after {MORE_CALLS_MAX} continues",
        out.status()
    );
}

pub const BIG: u8 = 52;
pub const FULL: u8 = 53;
pub const NO_SCRATCH: u8 = 54;
pub const GOAL_NUMBER: u8 = 55;
pub const NO_TREE: u8 = 56;
pub const EMPTY: u8 = 59;
pub const STEP: u8 = 60;
pub const GOAL_IN_FLOAT: u8 = 63;
pub const FLOATS: u8 = 64;

/// What a goal's statement is, as the host builds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Want {
    pub kind: u8,
    pub hypothesis: u8,
    pub tree: Vec<u8>,
    /// The typecode, then the tokens.
    pub tokens: Vec<u8>,
    /// Units of work: steps executed and markers passed, or 1 for a stored statement.
    pub units: usize,
}

/// The tree in the stored format, one byte a node, a node past 126 with an escape.
pub fn tree_bytes(ctx: &Context, nodes: &[Node]) -> Vec<u8> {
    let constants = ctx.library.constants.len();
    let mut out = Vec::new();
    for node in nodes {
        match *node {
            Node::Axiom(i) if i < 127 => out.push(i as u8),
            Node::Axiom(i) => out.extend([0x7F, (i - 127) as u8]),
            Node::Variable(id) if id - constants < 127 => out.push(0x80 + (id - constants) as u8),
            Node::Variable(id) => out.extend([0xFF, (id - constants - 127) as u8]),
        }
    }
    out
}

fn want_of(ctx: &Context, built: &Built, kind: u8, hypothesis: u8, units: usize) -> Want {
    let mut tokens = vec![ctx.id_of(&built.typecode) as u8];
    tokens.extend(built.tokens.iter().map(|t| ctx.id_of(t) as u8));
    Want {
        kind,
        hypothesis,
        tree: tree_bytes(ctx, &built.nodes),
        tokens,
        units,
    }
}

/// The statement of goal `g` of theorem `n` as the host builds it, or the assertion that has no
/// stored tree.
pub fn wanted_in(
    ctx: &Context,
    proof: &crate::statement::Proof,
    n: usize,
    table: &Table,
    g: usize,
    _library: &Library,
) -> Result<Want, Fault> {
    let row = &table.rows[g];
    if row.by & 0x8000 != 0 {
        let rank = usize::from(row.by & 0x7FFF);
        let built = ctx.hypothesis(n, rank).ok_or(Fault::NoTree(n))?;
        return Ok(want_of(ctx, &built, 1, (rank - 1) as u8, 1));
    }
    if g == table.rows.len() - 1 {
        let root = ctx.root(n).ok_or(Fault::NoTree(n))?;
        return Ok(want_of(ctx, &root, 2, 0, 1));
    }
    let built = ctx.replacement(proof, row)?;
    let units = built.trace.executed + built.trace.markers;
    Ok(want_of(ctx, &built, 0, 0, units))
}

/// Writes bytes of the spare page by their address in bank C.
pub fn spare_put(rig: &mut Rig, at: u16, bytes: &[u8]) {
    let page = rig.m.ram_page(SPARE_PAGE);
    page[usize::from(at - 0xC000)..][..bytes.len()].copy_from_slice(bytes);
}

pub fn spare_get(rig: &mut Rig, at: u16, len: usize) -> Vec<u8> {
    rig.m.ram_page(SPARE_PAGE)[usize::from(at - 0xC000)..][..len].to_vec()
}

/// Sets the bytes fm_open and fm_drop leave, by hand, since this image has no fm; app_pages makes the calls.
pub fn order(rig: &mut Rig) {
    let (ready, open, owned, magic) = (
        rig.label("KV_READY"),
        rig.label("FV_OPEN"),
        rig.label("FM_OWNED"),
        rig.label("FM_OPEN_MAGIC"),
    );
    spare_put(rig, ready, &owned.to_le_bytes());
    spare_put(rig, open, &magic.to_le_bytes());
    let (walk, tokp, tre) = (
        rig.label("FV_WALK"),
        rig.label("FV_TOKP"),
        rig.label("FV_TRE"),
    );
    spare_put(rig, walk, &[1]);
    let tokens = rig.label("FM_TOKENS");
    spare_put(rig, tokp, &tokens.to_le_bytes());
    let trees = rig.label("FM_TREES");
    spare_put(rig, tre, &trees.to_le_bytes());
}

/// A find after a walk: the mark is the walk's, not fm's.
pub fn find_after_walk(rig: &mut Rig, place: u32) -> Out {
    let (ready, walked) = (rig.label("KV_READY"), rig.label("FM_WALKED"));
    spare_put(rig, ready, &walked.to_le_bytes());
    rig.find(place)
}

/// A buffer whose address has a low byte that is not 0, so that DE holds a non-zero E on entry.
pub const SEEDED: u16 = BLOCK + 0x21;

pub fn goal_regs(g: u8, budget: u16) -> Regs {
    Regs {
        a: g,
        bc: budget,
        de: BLOCK,
        hl: 0x5555,
        ix: 0x1357,
        iy: 0x2468,
    }
}

pub fn more_regs(budget: u16) -> Regs {
    Regs {
        a: 0x5A,
        ..goal_regs(0x5A, budget)
    }
}

/// What a finished build left: the statement and the registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built0 {
    pub status: u8,
    pub kind: u8,
    pub hypothesis: u8,
    pub tree: Vec<u8>,
    pub tokens: Vec<u8>,
}

/// Builds goal `g` with `budget`, going on until it stops going on. Returns the last call and
/// how many times it said it had more.
pub fn build(rig: &mut Rig, g: u8, budget: u16) -> (Out, usize) {
    let mut out = rig.call(GOAL, goal_regs(g, budget));
    let mut mores = 0;
    while out.status() == MORE {
        counted(&mut mores, &out, &format!("goal {g} at budget {budget}"));
        out = rig.call(GOAL_MORE, more_regs(budget));
    }
    (out, mores)
}

/// The statement a status 0 call left.
pub fn left(rig: &mut Rig, out: &Out, at: &str) -> Built0 {
    left_in(rig, out, at, BLOCK)
}

/// `left` for a build that was given `buffer`.
pub fn left_in(rig: &mut Rig, out: &Out, at: &str, buffer: u16) -> Built0 {
    assert_eq!(out.status(), 0, "{at}: a finished build");
    let count = usize::from(out.bc >> 8);
    let tokens = rig.peek(buffer, count);
    let tre = u16::from_le_bytes(spare_get(rig, rig.label("FV_TRE"), 2).try_into().unwrap());
    let length = usize::from(out.hl);
    let stored = spare_get(rig, tre, 2 + length);
    assert_eq!(
        usize::from(u16::from_le_bytes([stored[0], stored[1]])),
        length,
        "the length word"
    );
    Built0 {
        status: 0,
        kind: (out.bc & 0xFF) as u8,
        hypothesis: (out.de & 0xFF) as u8,
        tree: stored[2..].to_vec(),
        tokens,
    }
}

/// Opens `bytes`, walks theorem `n` and sets what fm will set. Returns the rig.
pub fn walked(bytes: &[u8], n: usize) -> Rig {
    let mut rig = opened(bytes);
    let tc = provable(bytes).unwrap();
    let (status, _) = rig.sliced(n as u16, tc, 0);
    assert_eq!(status, ST_OK);
    order(&mut rig);
    rig
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Counts {
    pub goals: usize,
    pub replaced: usize,
    pub hypotheses: usize,
    pub roots: usize,
    pub units: usize,
    pub most_units: usize,
    pub cut_builds: usize,
    pub continues: usize,
}

/// Every goal of every theorem of `bytes`, built on the Z80 and compared with the host: tree,
/// tokens, kind, hypothesis number and units, and a build cut at 1, 2, 3 and around its units, every `every_cut`th goal.
pub fn sweep(bytes: &[u8], every_cut: usize) -> Counts {
    let library = decode(bytes).expect("it decodes");
    let ctx = Context::new(&library);
    let mut counts = Counts::default();
    let mut rig = opened(bytes);
    let tc = provable(bytes).unwrap();
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        let Some(table) = mirror(&library, bytes, n) else {
            continue;
        };
        let (status, _) = rig.sliced(n as u16, tc, 0);
        assert_eq!(status, ST_OK, "{}", a.label);
        order(&mut rig);
        let proof = ctx.proof(bytes, n, &table);
        for g in 0..table.rows.len() {
            let at = format!("{} goal {g}", a.label);
            let want = wanted_in(&ctx, &proof, n, &table, g, &library).expect(&at);
            rig.poke(SEEDED, &[NOT_FOUND; 255]);
            let seeded = Regs {
                de: SEEDED,
                ..goal_regs(g as u8, 60_000)
            };
            let out = rig.call(GOAL, seeded);
            let got = left_in(&mut rig, &out, &at, SEEDED);
            assert_eq!(got.tree, want.tree, "{at}: tree");
            assert_eq!(got.tokens, want.tokens, "{at}: tokens");
            assert_eq!(got.kind, want.kind, "{at}: kind");
            assert_eq!(got.hypothesis, want.hypothesis, "{at}: E");
            let spent = 60_000 - spare_left(&mut rig);
            assert_eq!(spent, want.units, "{at}: units");
            counts.goals += 1;
            counts.units += want.units;
            counts.most_units = counts.most_units.max(want.units);
            match want.kind {
                0 => counts.replaced += 1,
                1 => counts.hypotheses += 1,
                _ => counts.roots += 1,
            }
            if every_cut != 0 && counts.goals % every_cut == 0 {
                let u = want.units as u16;
                let mut cuts = vec![1, 2, 3, u.saturating_sub(1), u, u + 1, u + 2];
                cuts.retain(|&c| c != 0);
                cuts.sort_unstable();
                cuts.dedup();
                for cut in cuts {
                    let before = got.clone();
                    rig.poke(BLOCK, &[NOT_FOUND; 255]);
                    let (out, mores) = build(&mut rig, g as u8, cut);
                    assert_eq!(left(&mut rig, &out, &at), before, "{at}: cut at {cut}");
                    let expect = if want.units == 0 {
                        0
                    } else {
                        want.units.div_ceil(usize::from(cut)) - 1
                    };
                    assert_eq!(mores, expect, "{at}: slices at {cut}");
                    counts.cut_builds += 1;
                    counts.continues += mores;
                }
            }
        }
    }
    counts
}

fn spare_left(rig: &mut Rig) -> usize {
    let at = rig.label("PV_LEFT");
    let b = spare_get(rig, at, 2);
    usize::from(u16::from_le_bytes([b[0], b[1]]))
}

#[test]
fn every_goal_of_the_fixture_is_built_as_the_host_builds_it() {
    let got = sweep(&fixture(), 1);
    println!("{got:?}");
    assert_eq!(
        got,
        Counts {
            goals: 22,
            replaced: 3,
            hypotheses: 12,
            roots: 7,
            units: 25,
            most_units: 3,
            cut_builds: 69,
            continues: 4,
        }
    );
}

#[test]
fn every_goal_of_the_syntax_fixtures_is_built_as_the_host_builds_it() {
    let got = sweep(&packed(&syntax_source()), 1);
    println!("{got:?}");
    assert_eq!(
        got,
        Counts {
            goals: 15,
            replaced: 4,
            hypotheses: 6,
            roots: 5,
            units: 24,
            most_units: 8,
            cut_builds: 51,
            continues: 16,
        }
    );
}

#[test]
fn every_goal_that_applies_a_syntax_theorem_is_built_as_the_host_builds_it() {
    let got = sweep(&packed(&equality_source()), 1);
    println!("{got:?}");
    assert_eq!(
        got,
        Counts {
            goals: 6,
            replaced: 1,
            hypotheses: 1,
            roots: 4,
            units: 13,
            most_units: 8,
            cut_builds: 22,
            continues: 13,
        }
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn every_goal_of_the_shipped_libraries_is_built_as_the_host_builds_it() {
    let want = [
        ("prop", (2782, 1074, 952, 756, 6348, 57), (10750, 6137)),
        ("pred", (4558, 2186, 1247, 1125, 16458, 83), (19232, 21207)),
        (
            "ring",
            (20000, 13871, 3080, 3049, 256489, 265),
            (20750, 86840),
        ),
    ];
    let mut all = Vec::new();
    for (name, (goals, replaced, hypotheses, roots, units, most), (cut_builds, continues)) in want {
        let got = sweep(&shipped(name), if name == "ring" { 5 } else { 1 });
        println!("{name}: {got:?}");
        let expected = Counts {
            goals,
            replaced,
            hypotheses,
            roots,
            units,
            most_units: most,
            cut_builds,
            continues,
        };
        all.push((name, got, expected));
    }
    for (name, got, expected) in all {
        assert_eq!(got, expected, "{name}");
        assert!(LIBRARIES.contains(&name));
    }
}
