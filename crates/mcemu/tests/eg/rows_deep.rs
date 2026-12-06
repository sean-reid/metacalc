use crate::oracle::Both;
use crate::rig::*;
use crate::rows::{Seen, check_tree};

const HEAD: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
";

/// An assertion with `hyps` essential hypotheses, each `|- ( ph -> ps )`.
fn many(label: &str, hyps: usize) -> String {
    let mut out = String::from("${\n");
    for i in 0..hyps {
        out.push_str(&format!("  {label}.{i} $e |- ( ph -> ps ) $.\n"));
    }
    out.push_str(&format!("  {label} $a |- ( ph -> ps ) $.\n$}}\n"));
    out
}

/// Assertions of 0, 1, 2 and 3 hypotheses all concluding what the theorem does.
pub fn shapes() -> crate::caps::Lib {
    let src = format!(
        "{HEAD}{}{}{}{}${{ t $p |- ( ph -> ps ) $= wph wps zero $. $}}\n",
        many("zero", 0),
        many("m1", 1),
        many("m2", 2),
        many("m3", 3)
    );
    crate::caps::lib(&src)
}

/// Applies `label` to `goal` and compares both sides.
pub fn grow(b: &mut Both, label: &str, goal: u32, ctx: &str) {
    let act = crate::caps::apply(b, label);
    b.taken(goal, act, ctx);
}

/// A tree 47 levels deep whose every level keeps a sibling to come, so the walk's stack is as full as 96 goals let it,
/// then leaves closed in places.
fn deep(b: &mut Both) {
    grow(b, "m2", 0, "root");
    for level in 1..=46 {
        grow(b, "m2", 2 * level - 1, &format!("level {level}"));
    }
    assert_eq!(b.eg.var("V_NGOAL"), 95);
    grow(b, "m1", 94, "the 96th goal");
    assert_eq!(b.eg.var("V_NGOAL"), 96);
}

#[test]
fn a_tree_of_96_goals_47_levels_deep_fills_the_walks_stack_and_every_row_is_the_models() {
    let l = shapes();
    let seen = crate::caps::run(&l, "t", WS_BELOW, |b| {
        deep(b);
        let open = check_tree(b, "deep and open");
        for goal in [93, 95, 90] {
            assert!(b.trial.session().is_open(goal), "goal {goal} is open");
            let zero = crate::caps::apply(b, "zero");
            b.taken(goal, zero, &format!("zero on {goal}"));
        }
        let mixed = check_tree(b, "deep and partly closed");
        (open, mixed)
    });
    println!("deep: {seen:?}");
    assert_eq!(seen, DEEP_SEEN);
}

const DEEP_SEEN: (Seen, Seen) = (
    Seen {
        rows: 96,
        by_standing: [48, 48, 0],
        deep: 79,
        trees: 1,
        calls: 198,
        trail: 141,
        max_goals: 96,
    },
    Seen {
        rows: 96,
        by_standing: [45, 46, 5],
        deep: 79,
        trees: 1,
        calls: 198,
        trail: 141,
        max_goals: 96,
    },
);
