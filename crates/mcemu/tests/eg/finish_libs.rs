use crate::finish_sweep::{CALL_CEILING, Totals, finish_library};
use crate::rig::*;

/// What the finish of every theorem of a library must come to: the counts are the model's (they
/// are asserted theorem by theorem against it), the call figures the Z80's own.
struct Expect {
    library: &'static str,
    base: u16,
    theorems: usize,
    /// Theorems whose own proof the caps or a bare unknown stop before its end.
    stopped: usize,
    binders: usize,
    assigns: usize,
    /// Theorems with a back-up: name, assigns, back-ups.
    backed_up: &'static [(&'static str, usize, usize)],
    /// The dearest call at a budget of 128: T-states and theorem.
    dearest: (u32, &'static str),
    /// The most visits one condition made, with its theorem.
    condition: (u16, &'static str),
    /// The calls of the finishes at 128 and at 1, floors a little under what was measured.
    calls: (usize, usize),
}

const PROP: Expect = Expect {
    library: "prop",
    base: WS_BELOW,
    theorems: 756,
    stopped: 0,
    binders: 2,
    assigns: 2,
    backed_up: &[],
    dearest: (41_856, "id"),
    condition: (0, ""),
    calls: (756, 756),
};

const PRED: Expect = Expect {
    library: "pred",
    base: WS_ACROSS,
    theorems: 1127,
    stopped: 0,
    binders: 42,
    assigns: 268,
    backed_up: &[("aev", 53, 5), ("aev2", 63, 6)],
    dearest: (465_385, "aevlem"),
    condition: (39, "ax7"),
    calls: (1_150, 1_950),
};

const RING: Expect = Expect {
    library: "ring",
    base: WS_ABOVE,
    theorems: 3051,
    stopped: 14,
    binders: 477,
    assigns: 3910,
    backed_up: &[
        ("aev", 118, 5),
        ("aev2", 148, 6),
        ("uniprg", 24, 1),
        ("unissb", 70, 3),
        ("solin", 324, 15),
        ("dmsnopg", 24, 1),
        ("fo2nd", 27, 1),
        ("tfrlem9a", 116, 4),
        ("rdgseg", 158, 6),
        ("domtr", 48, 1),
        ("sbth", 281, 12),
        ("peano5nni", 124, 5),
        ("reldmsets", 170, 7),
    ],
    dearest: (605_982, "grpinva"),
    condition: (137, "isrng"),
    calls: (4_150, 26_000),
};

fn check(e: &Expect) {
    let t = finish_library(e.library, e.base);
    println!("{}: {t:?}", e.library);
    let mut dear = t.dearest.clone();
    dear.sort_by_key(|c| std::cmp::Reverse(c.0));
    println!(
        "{}: the five dearest calls at 128 (T-states, visits counted, theorem): {dear:?}",
        e.library
    );
    println!(
        "{}: the most visits one condition made: {:?}, one call counted: {:?}",
        e.library, t.condition, t.counted
    );
    report(e, &t);
}

fn report(e: &Expect, t: &Totals) {
    let name = e.library;
    assert_eq!(t.theorems, e.theorems, "{name}: theorems");
    assert_eq!(
        t.stopped, e.stopped,
        "{name}: proofs that stop before their end"
    );
    assert_eq!(t.finished, e.theorems - e.stopped, "{name}: finishes made");
    assert_eq!(t.binders, e.binders, "{name}: finishes that bind something");
    assert_eq!(t.assigns, e.assigns, "{name}: assigns");
    let want: Vec<(String, usize, usize)> = e
        .backed_up
        .iter()
        .map(|&(l, a, b)| (l.to_string(), a, b))
        .collect();
    let mut got = t.backed_up.clone();
    let mut sorted = want.clone();
    got.sort();
    sorted.sort();
    assert_eq!(got, sorted, "{name}: the theorems with a back-up");
    assert_eq!(
        t.backups,
        e.backed_up.iter().map(|b| b.2).sum::<usize>(),
        "{name}: back-ups"
    );
    let (tstates, theorem) = e.dearest;
    let (dearest, _, label) = &t.dearest[0];
    assert_eq!(label, theorem, "{name}: the dearest call");
    assert!(
        *dearest < CALL_CEILING,
        "{name}: a call of {dearest} T-states passes {CALL_CEILING}"
    );
    assert!(
        (tstates - tstates / 50..=tstates + tstates / 50).contains(dearest),
        "{name}: the dearest call is {dearest}, was {tstates}"
    );
    assert_eq!(
        (t.condition.0, t.condition.1.as_str()),
        e.condition,
        "{name}: the dearest condition"
    );
    assert!(
        t.calls.0 >= e.calls.0,
        "{name}: calls at 128: {}",
        t.calls.0
    );
    assert!(t.calls.1 >= e.calls.1, "{name}: calls at 1: {}", t.calls.1);
    if e.binders > 2 {
        assert!(
            t.calls.1 > t.calls.0,
            "{name}: a budget of 1 makes more calls"
        );
        assert!(
            t.binder_calls.1 > t.binder_calls.0,
            "{name}: and so do the finishes that bind"
        );
    } else {
        assert_eq!(
            t.calls.1, t.calls.0,
            "{name}: with no condition to cut at, one call each"
        );
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_finish_of_prop_takes_the_models_assigns_and_leaves_the_rest_of_the_session() {
    check(&PROP);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_finish_of_pred_takes_the_models_assigns_and_leaves_the_rest_of_the_session() {
    check(&PRED);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn every_finish_of_ring_takes_the_models_assigns_and_leaves_the_rest_of_the_session() {
    check(&RING);
}

/// The totals the tables above must make: 2, 42 and 477 finishes that bind and 754, 1,085 and
/// 2,560 that bind nothing, 268 and 3,910 assigns, and the 13 theorems with a back-up.
#[test]
fn the_expected_finishes_are_the_ones_the_host_measured() {
    let finished = |e: &Expect| e.theorems - e.stopped;
    assert_eq!(
        [PROP, PRED, RING].map(|e| (e.binders, finished(&e) - e.binders)),
        [(2, 754), (42, 1085), (477, 2560)]
    );
    assert_eq!((PRED.assigns, RING.assigns), (268, 3910));
    let mut names: Vec<&str> = [PRED.backed_up, RING.backed_up]
        .concat()
        .iter()
        .map(|b| b.0)
        .collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 13);
    let backups = |e: &Expect| e.backed_up.iter().map(|b| b.2).collect::<Vec<_>>();
    assert_eq!(backups(&PRED), [5, 6]);
    assert_eq!(backups(&RING), [5, 6, 1, 3, 15, 1, 1, 4, 6, 1, 12, 5, 7]);
}
