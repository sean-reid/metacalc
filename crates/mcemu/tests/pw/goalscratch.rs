//! The scratch's edges: how many bytes a build needs, by entries, by bytes and by nesting, and the
//! compares of a frame and of a variable's entry driven to the byte through the kept state.

use crate::goal::*;
use crate::goalfaults::faulty;
use crate::goalrefuse::chain_goal;
use crate::proofs::*;
use crate::rig::*;
use crate::support::{Rig, label_in};

fn end() -> u16 {
    let end = label_in(PW, "PG_SCRATCH_END");
    assert_eq!(end, 0xFE00, "the header puts the frames below $FE00");
    end
}

fn first() -> u16 {
    label_in(PW, "FM_TOKENS")
}

/// The theorem `tg`: floats p and q, hypothesis h; its goal, `steps` ending in ax-1, takes the
/// place between its three leading entries and ax-mp. Saved steps are numbered from 6.
fn goal_bytes(steps: &[Token]) -> (Vec<u8>, usize) {
    let mut proof = vec![Num(0), Num(1), Num(2)];
    proof.extend_from_slice(steps);
    proof.push(Num(5));
    let mut src = String::from(BASE);
    src += &theorem(
        "tg",
        &[("h", "|- p")],
        "|- q",
        &["wi", "ax-1", "ax-mp"],
        &proof,
    );
    let bytes = packed(&src);
    let n = usize::from(number_of(&bytes, "tg"));
    (bytes, n)
}

/// ax-1 over a chain of `k` entries of p joined right to left by wi, and q.
fn entries(k: usize) -> (Vec<u8>, usize) {
    let mut steps = vec![Num(0); k];
    steps.extend(vec![Num(3); k - 1]);
    steps.extend([Num(1), Num(4)]);
    goal_bytes(&steps)
}

/// ax-1 over a saved entry rebuilt from `d` saved entries, each inside the next, and q.
fn nested(d: usize) -> (Vec<u8>, usize) {
    let mut steps = vec![Num(0), Save];
    for k in 1..=d {
        steps.extend([Num(5 + k), Num(3), Save]);
    }
    steps.extend([Num(1), Num(4)]);
    goal_bytes(&steps)
}

fn goal_of(bytes: &[u8], n: usize) -> u8 {
    let library = mcpack::library::decode(bytes).unwrap();
    let table = crate::host::mirror(&library, bytes, n).unwrap();
    let ax1 = usize::from(number_of(bytes, "ax-1"));
    table
        .rows
        .iter()
        .position(|r| usize::from(r.by) == ax1)
        .unwrap() as u8
}

fn status_at(bytes: &[u8], n: usize, g: u8, base: u16) -> u8 {
    let mut rig = walked(bytes, n);
    let tokp = rig.label("FV_TOKP");
    spare_put(&mut rig, tokp, &base.to_le_bytes());
    rig.poke(BLOCK, &[NOT_FOUND; 255]);
    let out = rig.call(GOAL, goal_regs(g, 0));
    assert_eq!(
        rig.peek(BLOCK, 255) == [NOT_FOUND; 255],
        out.status() != 0,
        "base {base:#x}: the buffer"
    );
    out.status()
}

/// The fewest bytes of scratch the goal's build needs: the build works with that many and is
/// refused with one byte less.
pub fn min_room(bytes: &[u8], n: usize, g: u8) -> u16 {
    assert_eq!(status_at(bytes, n, g, first()), 0, "the whole scratch");
    assert_eq!(status_at(bytes, n, g, end() - 1), NO_SCRATCH, "one byte");
    let (mut works, mut fails) = (first(), end() - 1);
    while fails - works > 1 {
        let mid = works + (fails - works) / 2;
        match status_at(bytes, n, g, mid) {
            0 => works = mid,
            NO_SCRATCH => fails = mid,
            s => panic!("status {s} at {mid:#x}"),
        }
    }
    assert_eq!(status_at(bytes, n, g, works), 0);
    assert_eq!(status_at(bytes, n, g, works + 1), NO_SCRATCH);
    end() - works
}

#[test]
fn the_bytes_a_build_needs_are_those_of_its_entries_its_tokens_and_its_frames() {
    let room = |(bytes, n): (Vec<u8>, usize)| min_room(&bytes, n, goal_of(&bytes, n));
    let (k20, k21) = (room(entries(20)), room(entries(21)));
    println!("entries 20: {k20}, 21: {k21}");
    assert_eq!(
        (k20, k21),
        (390, 408),
        "18 bytes for each entry and its tokens"
    );
    let (n3, n4) = (room(nested(3)), room(nested(4)));
    println!("nested 3: {n3}, 4: {n4}");
    assert_eq!((n3, n4), (174, 318));
    let (_, bytes) = chain_goal(60, "p", 1);
    let n = usize::from(number_of(&bytes, "big"));
    let tokens = min_room(&bytes, n, 0);
    println!("60 negations: {tokens}");
    assert_eq!(tokens, 130);
}

fn reseal_goal(rig: &mut Rig) {
    let from = rig.label("PG_G");
    let end = rig.label("PW_VARS") + rig.label("PW_USED");
    let sum = spare_get(rig, from, usize::from(end - from))
        .iter()
        .fold(0u8, |a, &b| a.wrapping_add(b));
    let at = rig.label("PG_SUM");
    spare_put(rig, at, &[sum]);
}

/// The status of the next call of a build cut at 1, stopped before proof step `index` with the
/// entries' free end set so that `space` + `delta` bytes lie between it and the lowest frame.
fn edge(index: usize, space: u16, delta: i16) -> u8 {
    let f = faulty(|_, _| {});
    let library = mcpack::library::decode(&f.bytes).unwrap();
    let ctx = crate::statement::Context::new(&library);
    let table = crate::host::mirror(&library, &f.bytes, f.n).unwrap();
    let proof = ctx.proof(&f.bytes, f.n, &table);
    let at = *proof.at.iter().find(|&(_, &i)| i == index).unwrap().0;
    let mut rig = f.rig();
    let mut out = rig.call(GOAL, goal_regs(f.goal, 1));
    let pp = rig.label("PG_PP");
    while u16::from_le_bytes(spare_get(&mut rig, pp, 2).try_into().unwrap()) != at {
        assert_eq!(out.status(), MORE, "the build reaches step {index}");
        out = rig.call(GOAL_MORE, more_regs(1));
    }
    assert_eq!(out.status(), MORE);
    let (fp, hp) = (rig.label("PG_FP"), rig.label("PG_HP"));
    let free = u16::from_le_bytes(spare_get(&mut rig, fp, 2).try_into().unwrap());
    assert_eq!(free, end(), "no frame yet");
    spare_put(
        &mut rig,
        hp,
        &(free - space).wrapping_add_signed(delta).to_le_bytes(),
    );
    reseal_goal(&mut rig);
    rig.call(GOAL_MORE, more_regs(1)).status()
}

#[test]
fn a_frame_needs_its_6_bytes_and_a_variables_entry_its_10_to_the_byte() {
    for (what, index, space) in [("a frame", 7, 6), ("a variable's entry", 4, 10)] {
        assert_eq!(
            edge(index, space, 0),
            MORE,
            "{what} fits in exactly {space}"
        );
        assert_eq!(
            edge(index, space, 1),
            NO_SCRATCH,
            "{what} with one byte less"
        );
        assert_eq!(edge(index, space, -1), MORE, "{what} with one byte more");
    }
}

#[test]
fn the_scratch_starts_at_the_end_of_fms_tokens_and_ends_before_the_frames() {
    let (bytes, n) = entries(3);
    let g = goal_of(&bytes, n);
    for (base, want) in [
        (first() - 1, NO_SCRATCH),
        (first(), 0),
        (end(), NO_SCRATCH),
        (end() + 0x100, NO_SCRATCH),
    ] {
        assert_eq!(status_at(&bytes, n, g, base), want, "base {base:#x}");
    }
}
