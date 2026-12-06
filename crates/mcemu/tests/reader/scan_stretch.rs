//! lib_scan keeps the bound in IX inside its window and walks entries that are not compared in
//! stretches, mapping the section's page once for each. IX and IY are the caller's on every exit,
//! and a stretch ends where the run, the budget or the chunk does.

use crate::damaged::with;
use crate::scan::primed;
use crate::scan_edges::row_at;
use crate::scan_order::*;
use crate::scanlib::*;
use crate::support::*;
use mcpack::library::CHUNK;

const IX: u16 = 0x1357;
const IY: u16 = 0x2468;

fn seeded(goal: &[u8]) -> Regs {
    Regs {
        a: 0xA5,
        bc: goal.len() as u16,
        de: READER.goal,
        hl: READER.block,
        ix: IX,
        iy: IY,
    }
}

/// One call with IX and IY seeded: the status, and whether both came back.
fn call(rig: &mut Rig, f: &Fixture, goal: &[u8], block: [u16; 3]) -> (u8, bool) {
    let block = [block[0], block[1], block[2], READER.arities];
    let s = rig.scan_call(
        READER,
        block,
        goal,
        Some(&f.host.arities),
        Some(seeded(goal)),
    );
    (s.status, (s.out.ix, s.out.iy) == (IX, IY))
}

#[test]
fn ix_and_iy_are_the_callers_on_every_status_of_a_scan() {
    let f = fixture(WALK);
    let goal = vec![WI, P, Q];
    let walk = f.walk(&goal);
    let at = row_at(&f.bytes, &f.host);
    let place = walk.iter().position(|&n| n == 5).unwrap() as u16;
    let broken = with(&f.bytes, |b| b[at + 4 * 5 + 3] = 1);
    let end = walk.len() as u16;
    let mut seen = Vec::new();
    for (what, bytes, goal, block, status) in [
        ("a hit", &f.bytes, &goal, [0, 16, 100], ST_OK),
        ("the budget spent", &f.bytes, &goal, [0, 16, 2], ST_MORE),
        (
            "an entry to compare with too little budget left",
            &f.bytes,
            &goal,
            [place - 1, 16, 3],
            ST_MORE,
        ),
        (
            "the end of the last run",
            &f.bytes,
            &goal,
            [end - 1, 16, 9],
            ST_END,
        ),
        (
            "the end of the walk at once",
            &f.bytes,
            &goal,
            [end, 16, 9],
            ST_END,
        ),
        (
            "bad bytes met in the loop",
            &broken,
            &goal,
            [place, 16, 9],
            ST_BAD,
        ),
        ("a bound past the count", &f.bytes, &goal, [0, 17, 9], 5),
        ("no budget", &f.bytes, &goal, [0, 16, 0], ST_ARG),
    ] {
        let mut rig = primed(bytes);
        let (got, kept) = call(&mut rig, &f, goal, block);
        assert_eq!(got, status, "{what}");
        assert!(kept, "{what}: IX and IY");
        seen.push(got);
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, [ST_OK, ST_ARG, ST_BAD, 5, ST_MORE, ST_END]);
}

/// `count` assertions all of the form ( A -> B ), A and B each one of four shapes, so the run of wi is the whole section and a
/// goal refuses the entries whose children differ from its own by their first bytes. `extra` syntax axioms move the section.
fn implications(count: usize, extra: usize) -> String {
    let shapes = ["p", "-. p", "( p & q )", "( p -> q )"];
    let mut src =
        String::from("$c wff |- ( ) -> & -. Z $.\n$v p q $.\nwp $f wff p $.\nwq $f wff q $.\n");
    src += "wn $a wff -. p $.\nwi $a wff ( p -> q ) $.\nwa $a wff ( p & q ) $.\n";
    for k in 0..extra {
        src += &format!("wz{k} $a wff Z $.\n");
    }
    let mut seed = 99u64;
    let mut pick = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % 4
    };
    for i in 0..count {
        let (a, b) = (pick(), pick());
        src += &format!("ax{i} $a |- ( {} -> {} ) $.\n", shapes[a], shapes[b]);
    }
    src
}

/// Scanned from the last whole entry before the end of a chunk with goals of every pair of shapes, the first hit lies at that entry,
/// at the first entry after the end, or further on, so a stretch has to run over the end to find it.
#[test]
fn a_hit_just_before_and_just_after_a_chunks_end_is_found_at_its_place() {
    let kinds_of = [vec![P], vec![WN, P], vec![WA, P, Q], vec![WI, P, Q]];
    let mut seen = Vec::new();
    let mut totals = [[0usize; 3]; 2];
    for extra in 0..6usize {
        let f = fixture(&implications(4300, extra));
        let first = f.entry_at(0);
        let count = f.host.order.len();
        let bound = (f.host.conclusions.len() - 1) as u16;
        let mut rig = primed(&f.bytes);
        let ends: Vec<usize> = (first / CHUNK + 1..)
            .map(|k| k * CHUNK)
            .take_while(|&e| e < first + 4 * count)
            .collect();
        assert!(
            !ends.is_empty(),
            "extra {extra}: a chunk ends in the entries"
        );
        for end in ends {
            let whole = (end - first) / 4;
            let mid = !(end - first).is_multiple_of(4);
            let (before, after) = (whole - 1, whole + usize::from(mid));
            assert!(
                f.entry_at(before) + 4 <= end
                    && f.entry_at(after) >= end
                    && f.entry_at(after - 1) < end,
                "extra {extra}: the entries either side of {end}"
            );
            let run = usize::from(f.host.starts[WI as usize]);
            assert!(run <= before && after < usize::from(f.host.starts[WI as usize + 1]));
            let mut kinds = [0usize; 3];
            for a in &kinds_of {
                for b in &kinds_of {
                    let mut goal = vec![WI];
                    goal.extend(a);
                    goal.extend(b);
                    if !goal_ok(&f.host, &goal) {
                        continue;
                    }
                    let walk = f.walk(&goal);
                    let want = model_hits(&f.catalog, &f.syntax, &goal, usize::from(bound));
                    for place in before - run - 24..=before - run {
                        let hit = want
                            .iter()
                            .map(|&h| (walk.iter().position(|&w| w == h).unwrap(), h))
                            .find(|&(pos, _)| pos >= place);
                        let s = rig.scan_call(
                            READER,
                            [place as u16, bound, 4000, READER.arities],
                            &goal,
                            Some(&f.host.arities),
                            None,
                        );
                        match hit {
                            Some((pos, h)) => {
                                assert_eq!(
                                    (s.status, s.hl, usize::from(s.next)),
                                    (ST_OK, h, pos + 1),
                                    "extra {extra}, end {end}, goal {goal:?}, place {place}"
                                );
                                kinds[match pos + run {
                                    at if at <= before => 0,
                                    at if at <= after => 1,
                                    _ => 2,
                                }] += 1;
                            }
                            None => assert_eq!(s.status, ST_END),
                        }
                    }
                }
            }
            for (total, k) in totals[usize::from(mid)].iter_mut().zip(kinds) {
                *total += k;
            }
            seen.push((extra, mid, kinds));
        }
    }
    println!("{seen:?}");
    for (mid, total) in totals.iter().enumerate() {
        assert!(
            total.iter().all(|&k| k > 0),
            "end in the middle of an entry {mid}: first hits before, at the first after, and beyond, {total:?}"
        );
    }
}
