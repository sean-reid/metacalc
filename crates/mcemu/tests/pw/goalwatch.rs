//! What every exit of pw_goal and pw_goal_more writes and keeps: the ranges the header names and
//! nothing else, the caller's ports, interrupt state and speed, a read that leaves the library at
//! the byte where it does, and the scratch's edges.

use crate::goal::*;
use crate::goalfaults::*;
use crate::guard::prime;
use crate::host::{Table, mirror};
use crate::proofs::*;
use crate::rig::*;
use crate::statement::{Context, Proof};
use crate::support::*;
use mcpack::library::{Reference, Step, decode};

type Pages = [Vec<u8>; 3];
const PAGES: [u8; 3] = [OS_PAGE, APP_PAGE, SPARE_PAGE];
use crate::goalcost::{CALLER, PRIVATE};

fn snap(rig: &mut Rig) -> Pages {
    PAGES.map(|p| rig.m.ram_page(p).to_vec())
}

fn base(page: u8) -> usize {
    if page == APP_PAGE { 0x8000 } else { 0xC000 }
}

fn word(rig: &mut Rig, label: &str) -> usize {
    let at = rig.label(label);
    usize::from(u16::from_le_bytes(
        spare_get(rig, at, 2).try_into().unwrap(),
    ))
}

/// What a goal call may write before it is known to have ended: the scratch, its variables, the
/// private stack, the reader's bytes it names and the caller's stack.
fn may_write(rig: &mut Rig) -> Vec<(u8, usize, usize)> {
    let l = |rig: &Rig, n: &str| usize::from(rig.label(n));
    let tokp = word(rig, "FV_TOKP");
    let mut out = vec![
        (SPARE_PAGE, tokp, l(rig, "PG_SCRATCH_END") - tokp),
        (SPARE_PAGE, l(rig, "PW_VARS"), l(rig, "PW_USED")),
        (SPARE_PAGE, l(rig, "PW_STACK_TOP") - PRIVATE, PRIVATE),
        (OS_PAGE, 0xC000 + 0x4000 - CALLER, CALLER),
    ];
    out.push((APP_PAGE, l(rig, "TEST_TARGET"), 0x20));
    for (name, len) in [("LR_K", 1), ("LR_CN", 1), ("LR_BUFP", 2), ("LR_SCRATCH", 2)] {
        out.push((APP_PAGE, l(rig, name), len));
    }
    out
}

fn strays(rig: &mut Rig, before: &Pages, ok: &[(u8, usize, usize)]) -> Vec<(u8, usize)> {
    let after = snap(rig);
    let mut found = Vec::new();
    for (i, &page) in PAGES.iter().enumerate() {
        for at in (0..before[i].len()).filter(|&at| before[i][at] != after[i][at]) {
            let a = base(page) + at;
            if !ok
                .iter()
                .any(|&(p, s, n)| p == page && (s..s + n).contains(&a))
            {
                found.push((page, a));
            }
        }
    }
    found
}

fn ranges(found: &[(u8, usize)]) -> Vec<String> {
    let mut out: Vec<(u8, usize, usize)> = Vec::new();
    for &(p, a) in found {
        match out.last_mut() {
            Some(r) if r.0 == p && r.2 + 1 == a => r.2 = a,
            _ => out.push((p, a, a)),
        }
    }
    out.iter()
        .map(|&(p, a, b)| format!("page {p} {a:#x}..={b:#x}"))
        .collect()
}

/// A call of `target` with a marked buffer, watched. Checks the caller's state and every write.
pub fn watched(rig: &mut Rig, target: &str, regs: Regs, what: &str) -> Out {
    call_checked(rig, target, regs, what, true)
}

fn call_checked(rig: &mut Rig, target: &str, regs: Regs, what: &str, watch: bool) -> Out {
    let state = (rig.m.in_port(5), rig.m.in_port(7), u8::from(rig.ei));
    let speed = rig.m.in_port(0x20);
    let mut ok = may_write(rig);
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    let before = snap(rig);
    let before_block = rig.peek(BLOCK, 255);
    let tre = word(rig, "FV_TRE");
    let out = rig.call(target, regs);
    let status = out.status();
    assert_eq!(
        (out.ix, out.iy),
        (0x1357, 0x2468),
        "{what}: index registers"
    );
    assert_eq!(
        (out.port5, out.port7, out.iff),
        state,
        "{what}: ports and interrupts"
    );
    assert_eq!(rig.m.in_port(0x20), speed, "{what}: speed");
    assert_eq!(out.af & 0x40 != 0, status == 0, "{what}: zero flag");
    let block = rig.peek(BLOCK, 255);
    if status == 0 {
        let tokens = usize::from(out.bc >> 8);
        ok.push((SPARE_PAGE, tre, 2 + usize::from(out.hl)));
        ok.push((APP_PAGE, usize::from(BLOCK), tokens));
        assert_eq!(
            block[tokens..],
            before_block[tokens..],
            "{what}: past the tokens"
        );
        assert_ne!(
            block[..tokens],
            before_block[..tokens],
            "{what}: the tokens"
        );
    } else {
        assert_eq!(block, before_block, "{what}: the buffer");
    }
    if watch {
        let stray = ranges(&strays(rig, &before, &ok));
        assert_eq!(
            stray,
            Vec::<String>::new(),
            "{what}: stray writes, status {status}"
        );
    }
    out
}

/// Every call of a build of goal `g` cut at `budget`, watched; the status of the last.
fn built_watched(rig: &mut Rig, g: u8, budget: u16, what: &str) -> (u8, usize) {
    let mut out = watched(rig, GOAL, goal_regs(g, budget), what);
    let mut slices = 0;
    while out.status() == MORE {
        counted(&mut slices, &out, what);
        out = watched(rig, GOAL_MORE, more_regs(budget), what);
    }
    (out.status(), slices)
}

#[test]
fn every_exit_writes_only_the_ranges_the_header_names_and_keeps_the_callers_state() {
    let mut classes = std::collections::BTreeSet::new();
    for (name, want) in FAULTS {
        let (mut rig, g) = fault(name);
        let out = watched(&mut rig, GOAL, goal_regs(g, 0), name);
        assert_eq!(out.status(), want, "{name}");
        classes.insert(want);
    }
    let f = faulty(|_, _| {});
    let table = mirror(&decode(&f.bytes).unwrap(), &f.bytes, f.n).unwrap();
    for budget in [0, 1] {
        for g in 0..table.rows.len() as u8 {
            let mut rig = f.rig();
            let (status, slices) = built_watched(&mut rig, g, budget, "the fixture");
            assert_eq!(status, 0);
            assert!(budget == 1 || slices == 0, "an uncut build is one call");
            classes.insert(if slices > 0 { MORE } else { 0 });
        }
    }
    let mut rig = f.rig();
    let past = table.rows.len() as u8;
    classes.insert(watched(&mut rig, GOAL, goal_regs(past, 0), "past").status());
    let tokp = rig.label("FV_TOKP");
    spare_put(&mut rig, tokp, &0xFE00u16.to_le_bytes());
    classes.insert(watched(&mut rig, GOAL, goal_regs(0, 0), "no scratch").status());
    let walk = rig.label("FV_WALK");
    spare_put(&mut rig, walk, &[0]);
    classes.insert(watched(&mut rig, GOAL, goal_regs(0, 0), "order").status());
    println!("classes: {classes:?}");
    for want in [
        0,
        MORE,
        TREE,
        VAR,
        NO_TREE,
        SAVED_NO,
        SAVED_ONE,
        STEP,
        NO_SCRATCH,
        GOAL_NUMBER,
        NO_TABLE,
    ] {
        assert!(classes.contains(&want), "no exit of status {want}");
    }
}

#[test]
fn a_continue_after_a_find_a_walk_or_a_finished_build_is_refused_and_writes_nothing_more() {
    let f = faulty(|_, _| {});
    let tc = provable(&f.bytes).unwrap();
    for stranger in ["a find", "a walk", "a finished build"] {
        let mut rig = f.rig();
        let mut out = watched(&mut rig, GOAL, goal_regs(f.goal, 1), "start");
        assert_eq!(out.status(), MORE, "the precondition: a cut build");
        match stranger {
            "a find" => assert_eq!(find_after_walk(&mut rig, 1).status(), 0),
            "a walk" => {
                assert_eq!(rig.sliced(f.n as u16, tc, 0).0, 0);
                order(&mut rig);
            }
            _ => {
                let mut calls = 0;
                while out.status() == MORE {
                    counted(&mut calls, &out, "to the end");
                    out = watched(&mut rig, GOAL_MORE, more_regs(1), "to the end");
                }
                assert_eq!(out.status(), 0);
            }
        }
        let before = rig.m.ram_page(SPARE_PAGE).to_vec();
        let out = watched(&mut rig, GOAL_MORE, more_regs(1), stranger);
        assert_eq!(out.status(), NO_TABLE, "{stranger}");
        let after = rig.m.ram_page(SPARE_PAGE).to_vec();
        let (vars, used) = (rig.label("PW_VARS"), rig.label("PW_USED"));
        let top = rig.label("PW_STACK_TOP");
        let changed: Vec<u16> = (0..before.len())
            .filter(|&i| before[i] != after[i])
            .map(|i| i as u16 + 0xC000)
            .filter(|a| !(vars..vars + used).contains(a))
            .filter(|a| !(top - PRIVATE as u16..top).contains(a))
            .collect();
        assert_eq!(changed, Vec::<u16>::new(), "{stranger}: the spare page");
    }
}

/// The trees section's reads a goal makes: the assertion and which of its trees.
fn tree_reads(
    ctx: &Context,
    bytes: &[u8],
    n: usize,
    table: &Table,
    g: usize,
) -> Vec<(usize, usize)> {
    let row = &table.rows[g];
    let items = |j: usize| ctx.trees.items[j].len();
    if row.by & 0x8000 != 0 {
        return vec![(n, usize::from(row.by & 0x7FFF) - 1)];
    }
    if g == table.rows.len() - 1 {
        return vec![(n, items(n) - 1)];
    }
    let proof = ctx.proof(bytes, n, table);
    let mut out = vec![usize::from(row.by)];
    reads(
        ctx,
        &proof,
        proof.index(row.begin),
        proof.index(row.fend),
        &mut out,
    );
    out.into_iter().map(|j| (j, items(j) - 1)).collect()
}

fn reads(ctx: &Context, p: &Proof, from: usize, to: usize, out: &mut Vec<usize>) {
    let a = &ctx.library.assertions[p.theorem];
    let (hyps, refs) = (a.hypotheses.len(), a.references.len());
    for i in from..to {
        let Step::Number(k) = p.steps[i] else {
            continue;
        };
        if k >= hyps + refs {
            let s = &p.saved[k - hyps - refs];
            reads(ctx, p, s.from, s.marker, out);
        } else if k >= hyps
            && let Reference::Assertion(j) = &a.references[k - hyps]
        {
            out.push(*j);
        }
    }
}

/// A rig with the walk done, the caller's interrupts and speed set by `variant`; the ports stay where the watch can follow.
fn walked_as(bytes: &[u8], n: usize, variant: usize) -> Rig {
    let (port5, port7, ei, speed) = [
        (0u8, 0x81u8, false, 0u8),
        (0, 0x81, true, 1),
        (0, 0x81, true, 0),
        (0, 0x81, false, 1),
    ][variant % 4];
    let mut rig = Rig::with_image(PW);
    rig.m.out_port(5, port5);
    rig.m.out_port(7, port7);
    rig.ei = ei;
    prime(&mut rig);
    rig.load(bytes);
    rig.open_ok();
    rig.m.out_port(0x20, speed);
    assert_eq!(rig.sliced(n as u16, provable(bytes).unwrap(), 0).0, 0);
    order(&mut rig);
    rig
}

/// The goal's status with the library cut to `len` bytes after the walk read it whole.
fn cut_to(bytes: &[u8], n: usize, g: u8, len: usize, variant: usize) -> u8 {
    let mut rig = walked_as(bytes, n, variant);
    let at = rig.label("PV_LEN");
    spare_put(&mut rig, at, &(len as u32).to_le_bytes()[..3]);
    reseal_walk(&mut rig);
    watched(
        &mut rig,
        GOAL,
        goal_regs(g, 0),
        &format!("goal {g} of {len} bytes"),
    )
    .status()
}

#[test]
fn a_tree_read_that_leaves_the_library_is_refused_at_its_last_byte_and_not_a_byte_before() {
    let tf = faulty(|_, _| {}).bytes;
    let fix = fixture();
    let mut cases = vec![(tf, "tf")];
    cases.extend(["mp2s", "use2", "use3", "ref1", "sv2"].map(|l| (fix.clone(), l)));
    let (mut goals, mut kinds) = (0, [0; 3]);
    for (bytes, label) in cases {
        let library = decode(&bytes).unwrap();
        let ctx = Context::new(&library);
        let n = usize::from(number_of(&bytes, label));
        let table = mirror(&library, &bytes, n).unwrap();
        for g in 0..table.rows.len() {
            let want = tree_reads(&ctx, &bytes, n, &table, g)
                .iter()
                .map(|&(j, which)| {
                    let (_, body, len) = stored_tree(&bytes, &ctx, j, which);
                    body + len
                })
                .max()
                .unwrap();
            let (mut bad, mut good) = (0, bytes.len());
            assert_eq!(cut_to(&bytes, n, g as u8, good, 0), 0, "{label} {g}: whole");
            assert_eq!(cut_to(&bytes, n, g as u8, bad, 0), 3, "{label} {g}: none");
            while good - bad > 1 {
                let mid = (bad + good) / 2;
                match cut_to(&bytes, n, g as u8, mid, mid) {
                    0 => good = mid,
                    3 => bad = mid,
                    s => panic!("{label} {g}: status {s} at {mid}"),
                }
            }
            assert_eq!(good, want, "{label} goal {g}: the last byte read");
            if label == "tf" {
                for len in 0..want {
                    assert_eq!(cut_to(&bytes, n, g as u8, len, len), 3, "tf {g} at {len}");
                }
            }
            goals += 1;
            kinds[if table.rows[g].by & 0x8000 != 0 {
                1
            } else if g == table.rows.len() - 1 {
                2
            } else {
                0
            }] += 1;
        }
    }
    println!("goals {goals}, replaced/hypothesis/root {kinds:?}");
    assert_eq!((goals, kinds), (18, [3, 9, 6]));
}

#[test]
fn ports_interrupts_and_speed_are_the_callers_after_every_kind_of_goal_call() {
    let f = faulty(|_, _| {});
    for (port5, port7, ei, speed) in [
        (0u8, 0x81u8, false, 0u8),
        (2, 0x81, true, 1),
        (7, 0x84, true, 0),
        (4, 0x87, false, 1),
    ] {
        let mut kinds = std::collections::BTreeSet::new();
        let mut rig = Rig::with_image(PW);
        rig.m.out_port(5, port5);
        rig.m.out_port(7, port7);
        rig.ei = ei;
        rig.load(&f.bytes);
        rig.open_ok();
        rig.m.out_port(0x20, speed);
        assert_eq!(rig.sliced(f.n as u16, provable(&f.bytes).unwrap(), 0).0, 0);
        order(&mut rig);
        let mut check = |rig: &mut Rig, target: &str, regs: Regs| {
            let out = call_checked(rig, target, regs, "ports", false);
            kinds.insert(out.status());
            out
        };
        check(&mut rig, GOAL_MORE, more_regs(1));
        check(&mut rig, GOAL, goal_regs(99, 0));
        let mut out = check(&mut rig, GOAL, goal_regs(f.goal, 1));
        let mut calls = 0;
        while out.status() == MORE {
            counted(&mut calls, &out, "a cut build");
            out = check(&mut rig, GOAL_MORE, more_regs(1));
        }
        check(&mut rig, GOAL, goal_regs(f.root, 0));
        let tokp = rig.label("FV_TOKP");
        spare_put(&mut rig, tokp, &0xFE00u16.to_le_bytes());
        check(&mut rig, GOAL, goal_regs(f.goal, 0));
        assert_eq!(
            kinds.into_iter().collect::<Vec<_>>(),
            [0, MORE, NO_TABLE, NO_SCRATCH, GOAL_NUMBER],
            "{port5}"
        );
    }
}
