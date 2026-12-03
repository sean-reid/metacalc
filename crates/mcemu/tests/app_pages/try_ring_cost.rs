//! What the proving screen's keys cost on the reference OS at 6 MHz over ring's own proofs: for every 13th close of a
//! theorem's proof, the saved proof up to it is planted and Try on it, the Hyps key, the cursor moves down to the
//! hypothesis, Use and Undo are timed from the key's entry to scr_key to the end of the frame's blit, and Try on the
//! same theorem with no saved proof first. Printed as median, 99th percentile and worst, and pinned within `within`.

use crate::list_rig::within;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_sweeps::*;
use crate::try_views::timed_key;
use mcui::Key;

const MS: f64 = 6000.0;
const EVERY: usize = 13;

/// The median, the 99th percentile and the worst of `all`, printed.
fn figures(what: &str, mut all: Vec<u32>) -> [u32; 3] {
    all.sort_unstable();
    let at = |p: usize| all[(all.len() - 1) * p / 100];
    let got = [at(50), at(99), all[all.len() - 1]];
    println!(
        "{what}: {} samples, median {} p99 {} worst {} T-states ({:.1} / {:.1} / {:.1} ms)",
        all.len(),
        got[0],
        got[1],
        got[2],
        f64::from(got[0]) / MS,
        f64::from(got[1]) / MS,
        f64::from(got[2]) / MS
    );
    got
}

#[derive(Default)]
struct Series {
    fresh: Vec<u32>,
    saved: Vec<u32>,
    frame: Vec<u32>,
    hyp: Vec<u32>,
    moves: Vec<u32>,
    used: Vec<u32>,
    undone: Vec<u32>,
    leave: Vec<u32>,
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn the_keys_of_the_proving_screen_cost_what_they_print_over_ring_s_own_proofs() {
    let sweep = Sweep::shipped("ring");
    let mut s = Series::default();
    let taken = visit(
        &sweep,
        true,
        0..sweep.len(),
        &|i| i % EVERY == 0,
        &mut |w, _, c| {
            let n = c.theorem;
            s.fresh.push(timed_try(w));
            assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves a new proof");
            plant_prefix(w, c);
            let r = timed_replay(w, F4, Key::F4);
            s.saved.push(r.total);
            s.frame.push(r.total - r.settled);
            s.hyp.push(timed_key(w, F2, Key::F2, "the Hyps key"));
            for _ in 0..c.hyp {
                s.moves.push(timed_key(w, DOWN, Key::Down, "a move"));
            }
            s.used.push(timed_key(w, ENTER, Key::Enter, "Use"));
            s.undone.push(timed_key(w, F4, Key::F4, "Undo"));
            s.leave.push(timed_key(w, CLEAR, Key::Clear, "CLEAR"));
            assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
            delete_log(w, n);
        },
    );
    assert_eq!(
        taken,
        Taken {
            steps: 162,
            theorems: 160,
            leading: 0
        }
    );
    let got = [
        figures("Try on a new proof", s.fresh),
        figures("Try on a saved proof", s.saved),
        figures("the final draw of Try on a saved proof", s.frame),
        figures("the Hyps key", s.hyp),
        figures("a move in the Hyps list", s.moves),
        figures("Use", s.used),
        figures("Undo by restore", s.undone),
        figures("CLEAR with a step", s.leave),
    ];
    for (i, (what, pin)) in PINS.iter().enumerate() {
        for (k, part) in ["median", "p99", "worst"].iter().enumerate() {
            within(&format!("{what} {part}"), got[i][k], pin[k]);
        }
    }
}

/// The measured median, p99 and worst, in the order of `got` above.
const PINS: [(&str, [u32; 3]); 8] = [
    ("Try on a new proof", [530679, 1021179, 1970063]),
    ("Try on a saved proof", [806165, 7581281, 13436408]),
    ("the final draw", [100486, 333552, 428063]),
    ("the Hyps key", [438276, 1622014, 2014344]),
    ("a move in the Hyps list", [22199, 209236, 470532]),
    ("Use", [303877, 872917, 1109759]),
    ("Undo by restore", [199320, 422551, 510839]),
    ("CLEAR with a step", [420171, 1652077, 1806744]),
];
