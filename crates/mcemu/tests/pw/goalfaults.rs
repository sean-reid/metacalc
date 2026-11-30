//! The faults a stored library or a walk's table can hold that pw_goal must see, each in a fixture of
//! its own: the statuses 57 to 62 and 56 for a conclusion with no stored tree.

use crate::goal::*;
use crate::host::mirror;
use crate::proofs::*;
use crate::rig::*;
use crate::statement::Context;
use crate::support::*;
use mcpack::library::{TREES, decode, locate_sections};

/// An edit of a tree: the bytes, where its body starts and its length.
type Edit<'a> = dyn Fn(&mut [u8], usize, usize, usize) + 'a;

pub const TREE: u8 = 57;
pub const VAR: u8 = 58;
pub const SAVED_NO: u8 = 61;
pub const SAVED_ONE: u8 = 62;

/// Floats p and q, the essential hypothesis h; the references wi, ax-1 and ax-mp; one marker. The
/// goal ax-1 over wi(p, q) and q is built by replacement and reuses the entry the marker saves.
pub fn faults_source() -> String {
    let mut src = String::from(BASE);
    src += &theorem(
        "tf",
        &[("h", "|- p")],
        "|- q",
        &["wi", "ax-1", "ax-mp"],
        &[
            Num(0),
            Num(1),
            Num(2),
            Num(0),
            Num(1),
            Save,
            Num(3),
            Num(6),
            Num(4),
            Num(5),
        ],
    );
    src
}

fn num(ctx: &Context, label: &str) -> usize {
    ctx.library
        .assertions
        .iter()
        .position(|a| a.label == label)
        .unwrap()
}

/// Where the tree of assertion `j`'s conclusion lies in `bytes`: its header, its body, its length.
pub fn conclusion_tree(bytes: &[u8], ctx: &Context, j: usize) -> (usize, usize, usize) {
    stored_tree(bytes, ctx, j, ctx.trees.items[j].len() - 1)
}

/// The same for tree `which` of the item of assertion `j`: its essential hypotheses' trees, then
/// its conclusion's.
pub fn stored_tree(bytes: &[u8], ctx: &Context, j: usize, which: usize) -> (usize, usize, usize) {
    let entries = locate_sections(bytes).unwrap().unwrap();
    let section = entries.iter().find(|e| e.id == TREES).unwrap().offset;
    let rows = section + 2 + 3 * ctx.trees.syntax.len();
    let mut at = get32(bytes, rows + 4 * j) as usize;
    for k in 0..=which {
        let (len, body) = match bytes[at] {
            0xFE => (0, at + 1),
            0xFF => (get16(bytes, at + 1), at + 3),
            n => (usize::from(n), at + 1),
        };
        if k == which {
            return (at, body, len);
        }
        at = body + len;
    }
    unreachable!("an item has a conclusion")
}

pub struct Fixture {
    pub bytes: Vec<u8>,
    pub n: usize,
    pub goal: u8,
    pub root: u8,
    pub ax1: usize,
    pub wi: usize,
}

/// The fixture's library, with `change` applied to its bytes and given the located trees.
pub fn faulty(change: impl FnOnce(&mut Vec<u8>, &Context)) -> Fixture {
    let clean = packed(&faults_source());
    let library = decode(&clean).unwrap();
    let ctx = Context::new(&library);
    let bytes = edited(&clean, |b| change(b, &ctx));
    let at = |l: &str| number_of(&clean, l) as usize;
    let (n, ax1) = (at("tf"), at("ax-1"));
    let table = mirror(&library, &clean, n).unwrap();
    let goal = table.rows.iter().position(|r| usize::from(r.by) == ax1);
    Fixture {
        n,
        goal: goal.expect("a goal that applies ax-1") as u8,
        root: table.rows.len() as u8 - 1,
        ax1,
        wi: at("wi"),
        bytes,
    }
}

impl Fixture {
    pub fn rig(&self) -> Rig {
        walked(&self.bytes, self.n)
    }
}

/// Sets the walk's sum to that of its persistent bytes, as the walk makes it.
pub fn reseal_walk(rig: &mut Rig) {
    let (from, to) = (rig.label("PV_STAGE"), rig.label("PV_SUM"));
    let sum: u16 = spare_get(rig, from, usize::from(to - from))
        .iter()
        .map(|&b| u16::from(b))
        .sum();
    spare_put(rig, to, &sum.to_le_bytes());
}

fn goal_status(rig: &mut Rig, g: u8) -> (u8, bool) {
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    let out = rig.call(GOAL, goal_regs(g, 0));
    (out.status(), rig.peek(BLOCK, 255) == [NOT_FOUND; 255])
}

/// Every fault of the module by name, as a rig on which `goal` gives `status`, built over the
/// fixture, and the goal and status wanted.
pub const FAULTS: [(&str, u8); 13] = [
    ("escape ends a tree", TREE),
    ("variable escape ends a tree", TREE),
    ("variable past 255", TREE),
    ("stored statement ends in an escape", TREE),
    ("variable of no float", VAR),
    ("no stored tree", NO_TREE),
    ("saved number past the markers", SAVED_NO),
    ("saved entry of no entry", SAVED_ONE),
    ("saved entry of two entries", SAVED_ONE),
    ("float end before the begin", STEP),
    ("float end past the proof", STEP),
    ("goal step at the proof's end", STEP),
    ("goal step before the proof", STEP),
];

pub fn fault(name: &str) -> (Rig, u8) {
    let patch = |f: &Edit<'_>| {
        faulty(|b, ctx| {
            let (_, body, len) = conclusion_tree(b, ctx, num(ctx, "ax-1"));
            f(b, body, len, 0)
        })
    };
    let at_goal = |f: Fixture| (f.rig(), f.goal);
    match name {
        "escape ends a tree" => at_goal(patch(&|b, body, len, _| b[body + len - 1] = 0x7F)),
        "variable escape ends a tree" => {
            at_goal(patch(&|b, body, len, _| b[body + len - 1] = 0xFF))
        }
        "variable past 255" => at_goal(patch(&|b, body, len, _| {
            b[body + len - 2..body + len].copy_from_slice(&[0xFF, 0x81])
        })),
        "stored statement ends in an escape" => {
            let f = faulty(|b, ctx| {
                let (_, body, len) = conclusion_tree(b, ctx, num(ctx, "tf"));
                b[body + len - 1] = 0x7F;
            });
            (f.rig(), f.root)
        }
        "variable of no float" => {
            let r = {
                let library = decode(&packed(&faults_source())).unwrap();
                Context::new(&library).id_of("r") - library.constants.len()
            };
            at_goal(patch(&|b, body, len, _| b[body + len - 1] = 0x80 + r as u8))
        }
        "no stored tree" => {
            let f = faulty(|b, ctx| {
                let (hdr, _, _) = conclusion_tree(b, ctx, num(ctx, "ax-1"));
                b[hdr] = 0xFE;
            });
            (f.rig(), f.goal)
        }
        "saved number past the markers" => {
            let f = faulty(|_, _| {});
            let mut rig = f.rig();
            let at = rig.label("PV_NSAVED");
            spare_put(&mut rig, at, &[0, 0]);
            reseal_walk(&mut rig);
            (rig, f.goal)
        }
        "saved entry of no entry" | "saved entry of two entries" => {
            let f = faulty(|_, _| {});
            let mut rig = f.rig();
            let (saveb, begin) = (rig.label("PW_SAVEB"), rig.label("PW_BEGIN"));
            let marker = spare_get(&mut rig, saveb + 2, 2);
            let first = if name.ends_with("no entry") {
                marker
            } else {
                spare_get(&mut rig, begin + 2 * u16::from(f.goal), 2)
            };
            spare_put(&mut rig, saveb, &first);
            (rig, f.goal)
        }
        "float end before the begin" | "float end past the proof" => {
            let f = faulty(|_, _| {});
            let mut rig = f.rig();
            let (fend, begin) = (rig.label("PW_FEND"), rig.label("PW_BEGIN"));
            let at = 2 * u16::from(f.goal);
            let put = if name.ends_with("begin") {
                spare_get(&mut rig, begin + at, 2)
                    .iter()
                    .zip([1u8, 0])
                    .map(|(&b, d)| b.wrapping_sub(d))
                    .collect()
            } else {
                vec![0xFF, 0xBF]
            };
            spare_put(&mut rig, fend + at, &put);
            (rig, f.goal)
        }
        "goal step at the proof's end" | "goal step before the proof" => {
            let f = faulty(|_, _| {});
            let mut rig = f.rig();
            let (step, proof, end) = (
                rig.label("PW_STEP"),
                rig.label("PV_PROOF"),
                rig.label("PV_PEND"),
            );
            let from = if name.ends_with("end") { end } else { proof };
            let mut at = spare_get(&mut rig, from, 2);
            if name.ends_with("before the proof") {
                let v = u16::from_le_bytes([at[0], at[1]]) - 1;
                at = v.to_le_bytes().to_vec();
            }
            spare_put(&mut rig, step + 2 * u16::from(f.goal), &at);
            (rig, f.goal)
        }
        _ => panic!("no fault {name}"),
    }
}

#[test]
fn the_fixture_builds_every_goal_as_the_host_does_before_it_is_damaged() {
    let f = faulty(|_, _| {});
    let library = decode(&f.bytes).unwrap();
    let ctx = Context::new(&library);
    let table = mirror(&library, &f.bytes, f.n).unwrap();
    let proof = ctx.proof(&f.bytes, f.n, &table);
    let mut rig = f.rig();
    for g in 0..table.rows.len() {
        let want = wanted_in(&ctx, &proof, f.n, &table, g, &library).unwrap();
        let (out, _) = build(&mut rig, g as u8, 0);
        let got = left(&mut rig, &out, "fixture");
        assert_eq!((got.tree, got.tokens), (want.tree, want.tokens), "goal {g}");
    }
    let rebuilt = ctx
        .replacement(&proof, &table.rows[usize::from(f.goal)])
        .unwrap();
    assert_eq!(
        rebuilt.trace.rebuilds.len(),
        1,
        "the goal reuses a saved entry"
    );
    let (_, body, len) = conclusion_tree(&f.bytes, &ctx, f.ax1);
    let tree = ctx.trees.items[f.ax1].last().unwrap().clone().unwrap();
    assert_eq!(
        f.bytes[body..body + len],
        tree_bytes(&ctx, &tree.nodes),
        "the located tree"
    );
    assert!(f.wi != f.ax1);
}

#[test]
fn each_fault_gives_its_status_and_leaves_the_buffer() {
    let mut seen = std::collections::BTreeSet::new();
    for (name, want) in FAULTS {
        let (mut rig, g) = fault(name);
        let tre = rig.label("FV_TRE");
        let before = spare_get(&mut rig, tre, 2);
        assert_ne!(before, [0, 0], "{name}: fv_tre is set");
        let (status, kept) = goal_status(&mut rig, g);
        assert_eq!(status, want, "{name}");
        assert!(kept, "{name}: the buffer");
        assert_eq!(spare_get(&mut rig, tre, 2), before, "{name}: fv_tre");
        seen.insert(status);
    }
    println!("statuses of the faults: {seen:?}");
    for want in [TREE, VAR, NO_TREE, SAVED_NO, SAVED_ONE, STEP] {
        assert!(seen.contains(&want), "no fault gave {want}");
    }
}
