//! The model's caps on a goal tree and the walk's, on the same databases: each case is read by
//! `Lib::goals` and by the Z80, and the tree the model's outline builds is counted to put the case
//! on the boundary.

use crate::caps::{Case, at_the_boundary, doubling, fanout};
use crate::limits::{chain, hypotheses, one, peak_entries};
use crate::proofs::*;
use crate::rig::*;
use crate::shape::model_of;
use crate::support::*;
use mcpack::library::decode;
use mcui::caps;

const TOO_LARGE: &str = "its proof is too large";

/// What the model's outline holds for the case before any cap: distinct goals, links, the most
/// subgoals of one goal, and nodes.
struct Tree {
    goals: usize,
    links: usize,
    widest: usize,
    total: u64,
}

fn tree(case: &Case) -> Tree {
    let root = outline_of(&case.bytes, usize::from(case.n)).expect("the outline has a tree");
    let (goals, links, widest) = tree_counts(&root);
    Tree {
        goals,
        links,
        widest,
        total: nodes_under(&root, &mut Default::default()),
    }
}

/// The model's answer and the Z80's status for `case`: Ok and 0, or the model's error and the
/// status of the cap the case is one past.
fn compare(case: &Case, status: Option<u8>) {
    let answer = model_of("case", &case.bytes)
        .goals(usize::from(case.n))
        .map(|_| ());
    match status {
        None => assert_eq!(answer, Ok(())),
        Some(_) => assert_eq!(answer, Err(TOO_LARGE)),
    }
    at_the_boundary(case, status.unwrap_or(ST_OK));
}

#[test]
fn the_models_caps_are_the_walks() {
    let rig = Rig::with_image(PW);
    assert_eq!(usize::from(rig.label("PW_MAX_GOALS")), caps::MAX_GOALS);
    assert_eq!(
        usize::from(rig.label("PW_MAX_SUBGOALS")),
        caps::MAX_SUBGOALS
    );
    assert_eq!(usize::from(rig.label("PW_MAX_LINKS")), caps::MAX_LINKS);
    assert_eq!(usize::from(rig.label("PW_MAX_REFS")), caps::MAX_REFS);
    assert_eq!(
        usize::from(rig.label("PW_MAX_ENTRIES")),
        caps::MAX_STACK_ENTRIES
    );
    assert_eq!(
        usize::from(rig.label("PW_MAX_SAVED")),
        caps::MAX_SAVED_STEPS
    );
    assert_eq!(
        usize::from(rig.label("PW_MAX_HYPS")),
        caps::MAX_THEOREM_HYPOTHESES
    );
    assert_eq!(caps::MAX_PROOF_NODES, (1 << 24) - 1);
}

#[test]
fn a_goal_with_31_subgoals_is_read_by_both_and_one_with_32_by_neither() {
    let at = fanout(&[31]);
    assert_eq!(tree(&at).widest, caps::MAX_SUBGOALS, "the precondition");
    compare(&at, None);
    let past = fanout(&[32]);
    assert_eq!(
        tree(&past).widest,
        caps::MAX_SUBGOALS + 1,
        "the precondition"
    );
    compare(&past, Some(SUBGOALS));
}

#[test]
fn a_tree_of_255_distinct_goals_is_read_by_both_and_one_of_256_by_neither() {
    let (bytes, n) = chain(127, false);
    let at = Case { bytes, n };
    assert_eq!(tree(&at).goals, caps::MAX_GOALS, "the precondition");
    compare(&at, None);
    let (bytes, n) = chain(128, true);
    let past = Case { bytes, n };
    assert_eq!(tree(&past).goals, caps::MAX_GOALS + 1, "the precondition");
    compare(&past, Some(GOALS));
}

#[test]
fn a_tree_of_360_links_is_read_by_both_and_one_of_361_by_neither() {
    let links = |total: usize| {
        let full = total / caps::MAX_SUBGOALS;
        let mut arities = vec![caps::MAX_SUBGOALS; full];
        arities.insert(0, total - caps::MAX_SUBGOALS * full);
        fanout(&arities)
    };
    let at = links(caps::MAX_LINKS);
    let t = tree(&at);
    assert_eq!((t.links, t.widest), (caps::MAX_LINKS, caps::MAX_SUBGOALS));
    assert!(t.goals < caps::MAX_GOALS && t.total < caps::MAX_PROOF_NODES);
    compare(&at, None);
    let past = links(caps::MAX_LINKS + 1);
    let t = tree(&past);
    assert_eq!(
        (t.links, t.widest),
        (caps::MAX_LINKS + 1, caps::MAX_SUBGOALS)
    );
    assert!(t.goals < caps::MAX_GOALS && t.total < caps::MAX_PROOF_NODES);
    compare(&past, Some(LINKS));
}

#[test]
fn a_total_of_16777215_is_read_by_both_and_one_of_16777216_by_neither() {
    let at = doubling(false);
    let t = tree(&at);
    assert_eq!(t.total, caps::MAX_PROOF_NODES, "the precondition");
    assert!(t.goals < caps::MAX_GOALS && t.links < caps::MAX_LINKS);
    compare(&at, None);
    let past = doubling(true);
    let t = tree(&past);
    assert_eq!(t.total, caps::MAX_PROOF_NODES + 1, "the precondition");
    assert!(t.goals < caps::MAX_GOALS && t.links < caps::MAX_LINKS);
    compare(&past, Some(TOTAL));
}

/// The postfix of a balanced wff of `n` nodes over `wp`, each node a syntax axiom `wb<i>` of its
/// own, as proof tokens: `wb<i>` is number `2 + i`.
fn balanced(n: usize, next: &mut usize, out: &mut Vec<Token>) {
    if n == 0 {
        out.push(Num(0));
        return;
    }
    let left = (n - 1) / 2;
    balanced(left, next, out);
    balanced(n - 1 - left, next, out);
    out.push(Num(2 + *next));
    *next += 1;
}

/// A theorem of `|- p` through `|- F` and `|- ( F -> p )`, `F` a wff of `k` distinct syntax axioms
/// built once and saved: `k + 3` references.
fn references(k: usize) -> Case {
    let mut src = String::from(BASE);
    src += "ax-top $a |- p $.\n";
    for i in 0..k {
        src += &format!("wb{i} $a wff ( p -> q ) $.\n");
    }
    let mut names: Vec<String> = (0..k).map(|i| format!("wb{i}")).collect();
    names.extend(["wi", "ax-top", "ax-mp"].map(String::from));
    let (wi, top, mp, phi) = (2 + k, 3 + k, 4 + k, 5 + k);
    let mut proof = Vec::new();
    balanced(k, &mut 0, &mut proof);
    proof.push(Save);
    proof.extend([Num(0), Num(phi), Num(top), Num(phi), Num(0), Num(wi)]);
    proof.extend([Num(top), Num(mp)]);
    let list: Vec<&str> = names.iter().map(String::as_str).collect();
    src += &theorem("tgt", &[("h", "|- p")], "|- p", &list, &proof);
    let bytes = packed(&src);
    let n = number_of(&bytes, "tgt");
    Case { bytes, n }
}

fn stored_refs(case: &Case) -> usize {
    decode(&case.bytes).unwrap().assertions[usize::from(case.n)]
        .references
        .len()
}

#[test]
fn a_reference_list_of_192_is_read_by_both_and_one_of_193_by_neither() {
    let at = references(caps::MAX_REFS - 3);
    assert_eq!(stored_refs(&at), caps::MAX_REFS, "the precondition");
    compare(&at, None);
    let past = references(caps::MAX_REFS - 2);
    assert_eq!(stored_refs(&past), caps::MAX_REFS + 1, "the precondition");
    compare(&past, Some(REFS));
}

/// A theorem whose stack holds `entries` at its peak, the last of them pushed by a saved step:
/// they fold into one wff `F` that is used three times, as in `references`.
fn stack(entries: usize) -> Case {
    let mut proof = vec![Num(0), Save];
    proof.extend(vec![Num(0); entries - 2]);
    proof.push(Num(5));
    proof.extend(vec![Num(2); entries - 1]);
    proof.push(Save);
    proof.extend([
        Num(0),
        Num(6),
        Num(3),
        Num(6),
        Num(0),
        Num(2),
        Num(3),
        Num(4),
    ]);
    let (bytes, n) = one(&["wi", "ax-top", "ax-mp"], &proof);
    Case { bytes, n }
}

#[test]
fn a_stack_of_256_entries_is_read_by_both_and_one_of_257_by_neither() {
    let at = stack(caps::MAX_STACK_ENTRIES);
    assert_eq!(peak_entries(&at.bytes, at.n), 256, "the precondition");
    compare(&at, None);
    let past = stack(caps::MAX_STACK_ENTRIES + 1);
    assert_eq!(peak_entries(&past.bytes, past.n), 257, "the precondition");
    compare(&past, Some(STACK));
}

/// A theorem that saves its one hypothesis `saves` times.
fn saves(saves: usize) -> Case {
    let mut proof = vec![Num(1)];
    proof.extend(vec![Save; saves]);
    let (bytes, n) = one(&[], &proof);
    Case { bytes, n }
}

fn save_markers(case: &Case) -> usize {
    use mcpack::library::Step;
    decode(&case.bytes).unwrap().assertions[usize::from(case.n)]
        .proof
        .iter()
        .filter(|s| matches!(s, Step::Save))
        .count()
}

#[test]
fn a_proof_of_256_save_markers_is_read_by_both_and_one_of_257_by_neither() {
    let at = saves(caps::MAX_SAVED_STEPS);
    assert_eq!(save_markers(&at), 256, "the precondition");
    compare(&at, None);
    let past = saves(caps::MAX_SAVED_STEPS + 1);
    assert_eq!(save_markers(&past), 257, "the precondition");
    compare(&past, Some(SAVED));
}

fn stored_hyps(case: &Case) -> usize {
    decode(&case.bytes).unwrap().assertions[usize::from(case.n)]
        .hypotheses
        .len()
}

#[test]
fn a_theorem_of_112_hypotheses_is_read_by_both_and_one_of_113_by_neither() {
    let case = |floats: usize| {
        let (bytes, n) = hypotheses(floats);
        Case { bytes, n }
    };
    let at = case(caps::MAX_THEOREM_HYPOTHESES - 28);
    assert_eq!(
        stored_hyps(&at),
        caps::MAX_THEOREM_HYPOTHESES,
        "the precondition"
    );
    compare(&at, None);
    let past = case(caps::MAX_THEOREM_HYPOTHESES - 27);
    assert_eq!(
        stored_hyps(&past),
        caps::MAX_THEOREM_HYPOTHESES + 1,
        "the precondition"
    );
    compare(&past, Some(HYPS));
}
