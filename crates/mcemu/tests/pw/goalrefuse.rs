//! pw_goal's order checks, its refusals, its limits and the bytes it writes.

use crate::goal::*;
use crate::guard::prime;
use crate::host::mirror;
use crate::proofs::*;
use crate::rig::*;
use crate::sources::syntax_source;
use crate::statement::Context;
use crate::support::*;
use mcpack::library::decode;

/// A chain of `k` negations over `leaf`, proved from itself by one hypothesis.
pub fn chain_source(k: usize, leaf: &str, floats: u16) -> String {
    let mut src = String::from(
        "$c |- wff class setvar ( ) -> = -. $.
$v p q x y A B $.
wp $f wff p $.
wq $f wff q $.
vx $f setvar x $.
vy $f setvar y $.
cA $f class A $.
cB $f class B $.
wi $a wff ( p -> q ) $.
wn $a wff -. p $.
cv $a class x $.
wceq $a wff A = B $.
",
    );
    let statement = format!("|- {}{leaf}", "-. ".repeat(k));
    src += &theorem(
        "big",
        &[("h", &statement)],
        &statement,
        &[],
        &[Num(usize::from(floats))],
    );
    src
}

pub fn chain_goal(k: usize, leaf: &str, floats: u16) -> (Rig, Vec<u8>) {
    let bytes = packed(&chain_source(k, leaf, floats));
    let n = number_of(&bytes, "big") as usize;
    (walked(&bytes, n), bytes)
}

/// A goal call with the buffer seeded; returns the call and whether the buffer is as seeded.
fn call(rig: &mut Rig, g: u8, budget: u16) -> (Out, bool) {
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    let out = rig.call(GOAL, goal_regs(g, budget));
    let kept = rig.peek(BLOCK, 255) == [NOT_FOUND; 255];
    (out, kept)
}

fn tre(rig: &mut Rig) -> u16 {
    let at = rig.label("FV_TRE");
    u16::from_le_bytes(spare_get(rig, at, 2).try_into().unwrap())
}

/// A theorem whose second subgoal, an instance of ax-1 over a chain of `p_len` tokens and one of
/// `q_len`, is built by replacement and has 6 + 2 * p_len + q_len tokens after its typecode.
fn replaced_source(p_len: usize, q_len: usize) -> String {
    let mut src = String::from(
        "$c |- wff ( ) -> -. $.
$v p q $.
wp $f wff p $.
wq $f wff q $.
wi $a wff ( p -> q ) $.
wn $a wff -. p $.
ax-1 $a |- ( p -> ( q -> p ) ) $.
${
  min $e |- p $.
  maj $e |- ( p -> q ) $.
  ax-mp $a |- q $.
$}
",
    );
    let chain = |v: &str, len: usize| format!("{}{v}", "-. ".repeat(len - 1));
    let (pp, qq) = (chain("p", p_len), chain("q", q_len));
    let hyp = format!("|- {pp}");
    let statement = format!("|- ( {qq} -> {pp} )");
    // The stream: p, q, h are 0, 1, 2; wn, wi, ax-1, ax-mp are 3 to 6.
    let build = |float: usize, len: usize| {
        let mut steps = vec![Num(float)];
        steps.extend((1..len).map(|_| Num(3)));
        steps
    };
    let mut steps = build(0, p_len);
    steps.extend(build(1, q_len));
    steps.extend(build(0, p_len));
    steps.push(Num(4));
    steps.push(Num(2));
    steps.extend(build(0, p_len));
    steps.extend(build(1, q_len));
    steps.push(Num(5));
    steps.push(Num(6));
    src += &theorem(
        "t",
        &[("h", &hyp)],
        &statement,
        &["wn", "wi", "ax-1", "ax-mp"],
        &steps,
    );
    src
}

#[test]
fn a_replaced_goal_of_254_tokens_is_built_and_one_of_255_is_too_big_to_draw() {
    for (q_len, want) in [(48, 0), (49, BIG)] {
        let bytes = packed(&replaced_source(100, q_len));
        let n = number_of(&bytes, "t") as usize;
        let table = mirror(&decode(&bytes).unwrap(), &bytes, n).unwrap();
        let mut rig = walked(&bytes, n);
        let mut statuses = Vec::new();
        for g in 0..table.rows.len() {
            let (out, kept) = call(&mut rig, g as u8, 0);
            assert_eq!(kept, out.status() != 0, "goal {g}: the buffer");
            statuses.push((out.status(), out.bc >> 8));
        }
        let big: Vec<_> = statuses.iter().filter(|s| s.0 == BIG).collect();
        assert_eq!(big.len(), usize::from(want == BIG), "{q_len}: {statuses:?}");
        if want == 0 {
            assert!(
                statuses.iter().any(|s| s.1 == 255),
                "a goal of 255 tokens: {statuses:?}"
            );
        }
    }
}

#[test]
fn a_goal_of_255_nodes_is_built_and_one_of_256_is_too_big_to_draw() {
    for (k, want) in [(250, 0), (251, BIG)] {
        let (mut rig, _) = chain_goal(k, "x = y", 2);
        let (out, kept) = call(&mut rig, 0, 0);
        assert_eq!(out.status(), want, "{k} negations");
        assert_eq!(kept, want != 0, "{k}: the buffer");
    }
}

#[test]
fn a_tree_that_fills_the_store_exactly_is_built_and_one_byte_more_is_refused() {
    let (mut rig, _) = chain_goal(100, "p", 1);
    let (out, _) = call(&mut rig, 0, 0);
    assert_eq!(out.status(), 0);
    let need = out.hl + 2;
    let (tre_at, trees) = (rig.label("FV_TRE"), rig.label("FM_TREES"));
    let end = trees + rig.label("FM_TREES_SIZE");
    for (room, want) in [(need, 0), (need - 1, FULL)] {
        let (mut rig, _) = chain_goal(100, "p", 1);
        spare_put(&mut rig, tre_at, &(end - room).to_le_bytes());
        let before = spare_get(&mut rig, trees, usize::from(end - trees));
        let (out, kept) = call(&mut rig, 0, 0);
        assert_eq!(out.status(), want, "room {room}");
        assert_eq!(kept, want != 0);
        let after = spare_get(&mut rig, trees, usize::from(end - trees));
        if want != 0 {
            assert_eq!(
                &after[..usize::from(end - room - trees)],
                &before[..usize::from(end - room - trees)]
            );
        }
    }
}

#[test]
fn the_scratch_that_holds_a_build_exactly_is_enough_and_one_byte_less_is_refused() {
    let top = 0xFE00u16;
    let status_at = |base: u16| {
        let (mut rig, _) = chain_goal(60, "p", 1);
        let tokp = rig.label("FV_TOKP");
        spare_put(&mut rig, tokp, &base.to_le_bytes());
        call(&mut rig, 0, 0).0.status()
    };
    let (mut works, mut fails) = (0xF100u16, top - 1);
    assert_eq!(status_at(works), 0, "the most room works");
    assert_eq!(status_at(fails), NO_SCRATCH, "the least room does not");
    while fails - works > 1 {
        let mid = works + (fails - works) / 2;
        match status_at(mid) {
            0 => works = mid,
            NO_SCRATCH => fails = mid,
            s => panic!("status {s} at {mid:#x}"),
        }
    }
    assert_eq!(
        status_at(works),
        0,
        "the least scratch that holds the build"
    );
    assert_eq!(status_at(works + 1), NO_SCRATCH, "one byte less");
    println!("scratch for 60 negations: {} bytes", top - works);
}

#[test]
fn each_order_check_refuses_with_nothing_written() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s") as usize;
    for what in ["KV_READY", "FV_OPEN", "FV_WALK", "PV_MARK", "PV_SUM"] {
        let mut rig = walked(&bytes, n);
        let at = rig.label(what);
        let was = spare_get(&mut rig, at, 1)[0];
        spare_put(
            &mut rig,
            at,
            &[if what == "FV_WALK" { 0 } else { was ^ 0x5A }],
        );
        let page = rig.m.ram_page(SPARE_PAGE).to_vec();
        let (out, kept) = call(&mut rig, 0, 0);
        assert_eq!(out.status(), NO_TABLE, "{what}");
        assert!(kept, "{what}: the buffer");
        assert_eq!(
            rig.m.ram_page(SPARE_PAGE).to_vec(),
            page,
            "{what}: the spare page"
        );
        let (out, _) = {
            rig.poke(BLOCK, &[NOT_FOUND; 255]);
            (rig.call(GOAL_MORE, more_regs(4)), ())
        };
        assert_eq!(out.status(), NO_TABLE, "{what}: a continue");
    }
}

#[test]
fn a_goal_past_the_table_a_continue_with_no_build_and_a_stranger_between_slices_are_refused() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, "mp2s") as usize;
    let mut rig = walked(&bytes, n);
    let table = mirror(&decode(&bytes).unwrap(), &bytes, n).unwrap();
    let goals = table.rows.len() as u8;
    assert_eq!(call(&mut rig, goals, 0).0.status(), GOAL_NUMBER);
    assert_eq!(call(&mut rig, 0xFF, 0).0.status(), GOAL_NUMBER);
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    assert_eq!(
        rig.call(GOAL_MORE, more_regs(4)).status(),
        NO_TABLE,
        "no build"
    );
    let last = (0..goals)
        .find(|&g| call(&mut rig, g, 1).0.status() == MORE)
        .expect("a goal of two units");
    for stranger in 0..3 {
        let (out, _) = call(&mut rig, last, 1);
        assert_eq!(out.status(), MORE, "the precondition: a cut build");
        match stranger {
            0 => {
                assert_eq!(find_after_walk(&mut rig, 1).status(), 0);
                order(&mut rig);
            }
            1 => {
                let (status, _) = rig.sliced(n as u16, tc, 0);
                assert_eq!(status, 0);
                order(&mut rig);
            }
            _ => {
                let sum = rig.label("PG_SUM");
                let was = spare_get(&mut rig, sum, 1)[0];
                spare_put(&mut rig, sum, &[was ^ 1]);
            }
        }
        assert_eq!(
            rig.call(GOAL_MORE, more_regs(4)).status(),
            NO_TABLE,
            "stranger {stranger}"
        );
    }
}

/// Tables a walk never makes: the pass refuses what it cannot follow.
#[test]
fn a_table_that_leads_the_pass_astray_is_refused_with_the_status_of_the_fault() {
    let bytes = packed(&syntax_source());
    let library = decode(&bytes).unwrap();
    let ctx = Context::new(&library);
    let _ = ctx;
    let mut seen = std::collections::BTreeSet::new();
    for (n, _) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        let Some(table) = mirror(&library, &bytes, n) else {
            continue;
        };
        for g in 0..table.rows.len() {
            let row = &table.rows[g];
            if row.by & 0x8000 != 0 || g == table.rows.len() - 1 {
                continue;
            }
            for fault in 0..5 {
                let mut rig = walked(&bytes, n);
                let (begin, fend) = (rig.label("PW_BEGIN"), rig.label("PW_FEND"));
                let (at_proof, at_end) = (rig.label("PV_PROOF"), rig.label("PV_PEND"));
                let proof =
                    u16::from_le_bytes(spare_get(&mut rig, at_proof, 2).try_into().unwrap());
                let end = u16::from_le_bytes(spare_get(&mut rig, at_end, 2).try_into().unwrap());
                let at = 2 * g as u16;
                match fault {
                    0 => spare_put(&mut rig, fend + at, &(end + 1).to_le_bytes()),
                    1 => spare_put(&mut rig, begin + at, &proof.to_le_bytes()),
                    2 => spare_put(&mut rig, fend + at, &row.step.to_le_bytes()),
                    3 => spare_put(&mut rig, fend + at, &row.begin.to_le_bytes()),
                    _ => spare_put(&mut rig, begin + at, &(row.step + 1).to_le_bytes()),
                }
                let (out, kept) = call(&mut rig, g as u8, 0);
                if out.status() != 0 {
                    assert!(kept, "the buffer");
                    seen.insert(out.status());
                }
            }
        }
    }
    println!("statuses seen: {seen:?}");
    for want in [STEP, EMPTY, GOAL_IN_FLOAT, FLOATS] {
        assert!(
            seen.contains(&want),
            "no table gave status {want}: {seen:?}"
        );
    }
}

#[test]
fn a_library_without_trees_gives_no_tree_for_the_goal() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s") as usize;
    let mut rig = walked(&bytes, n);
    let have = rig.label("LS_HAVE");
    let was = rig.peek(have, 1)[0];
    rig.poke(have, &[was & !4]);
    let (out, kept) = call(&mut rig, 0, 0);
    assert_eq!(out.status(), NO_TREE);
    assert!(kept);
}

#[test]
fn a_build_writes_only_its_scratch_the_tree_store_its_variables_and_the_buffer() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s") as usize;
    let mut rig = Rig::with_image(PW);
    prime(&mut rig);
    rig.load(&bytes);
    rig.open_ok();
    let tc = provable(&bytes).unwrap();
    assert_eq!(rig.sliced(n as u16, tc, 0).0, 0);
    order(&mut rig);
    let table = mirror(&decode(&bytes).unwrap(), &bytes, n).unwrap();
    let l = |s: &str| label_in(PW, s);
    let scratch = l("FM_TOKENS");
    let scratch_end = l("PG_SCRATCH_END");
    let trees = l("FM_TREES");
    for g in 0..table.rows.len() as u8 {
        for budget in [0u16, 1] {
            let before = rig.m.ram_page(SPARE_PAGE).to_vec();
            rig.poke(BLOCK, &[NOT_FOUND; 255]);
            let mut out = rig.call(GOAL, goal_regs(g, budget));
            let mut calls = 0;
            while out.status() == MORE {
                calls += 1;
                out = rig.call(GOAL_MORE, more_regs(budget));
            }
            assert_eq!(out.status(), 0, "goal {g}");
            let _ = calls;
            let after = rig.m.ram_page(SPARE_PAGE).to_vec();
            let allowed = |a: usize| {
                let a = a as u16 + 0xC000;
                (scratch..scratch_end).contains(&a)
                    || (trees..trees + 0x300).contains(&a)
                    || (l("PW_VARS")..l("PW_VARS") + 0x80).contains(&a)
                    || (l("PW_STACK_TOP") - l("PW_STACK_ROOM")..l("PW_STACK_TOP")).contains(&a)
                    || (l("LIB_BOUNCE")..l("LIB_BOUNCE") + 0x100).contains(&a)
            };
            let stray_bytes: Vec<u16> = (0..before.len())
                .filter(|&i| before[i] != after[i] && !allowed(i))
                .map(|i| i as u16 + 0xC000)
                .collect();
            assert_eq!(stray_bytes, vec![], "goal {g} at budget {budget}");
            let tree_at = tre(&mut rig);
            assert_eq!(tree_at, trees, "the build leaves fv_tre alone");
        }
    }
}
