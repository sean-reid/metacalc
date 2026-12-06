//! lib_scan keeps the bound in IX inside its window and walks entries that are not compared in
//! stretches, mapping the section's page once for each. IX and IY are the caller's on every exit,
//! and a stretch ends where the run, the budget or the chunk does.

use crate::damaged::with;
use crate::scan::primed;
use crate::scan_edges::row_at;
use crate::scan_order::*;
use crate::scanlib::*;
use crate::support::*;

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
