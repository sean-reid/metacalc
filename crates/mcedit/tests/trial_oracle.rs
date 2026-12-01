mod support;

use mcedit::oracle::{End, drive};
use mcedit::{Cap, Counts, GoalState};
use support::{catalog, id};

fn src() -> String {
    // m95 and m96 take that many copies of one hypothesis; the theorems prove them from it
    let assertion = |name: &str, n: usize| {
        let mut s = String::from("${\n");
        for i in 0..n {
            s.push_str(&format!("  {name}.{i} $e |- ( ph -> ps ) $.\n"));
        }
        s.push_str(&format!("  {name} $a |- ( ph -> ps ) $.\n$}}\n"));
        s
    };
    let theorem = |name: &str, assertion: &str, n: usize| {
        let uses = format!("{name}.1 ").repeat(n);
        format!(
            "${{\n  {name}.1 $e |- ( ph -> ps ) $.\n  {name} $p |- ( ph -> ps ) $= wph wps {uses}{assertion} $.\n$}}\n"
        )
    };
    format!(
        "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
ax-id $a |- ( ph -> ph ) $.
${{
  min $e |- ph $.
  maj $e |- ( ph -> ps ) $.
  ax-mp $a |- ps $.
$}}
${{
  cx.1 $e |- ph $.
  cx $a |- ps $.
$}}
${{
  a1i.1 $e |- ph $.
  a1i $p |- ( ps -> ph ) $= wph wps wph wi a1i.1 wph wps ax-1 ax-mp $.
$}}
${{ st $p |- ( ps -> ps ) $= wps wps wi wps wps wi wps ax-id cx $. $}}
{}{}{}{}",
        assertion("m95", 95),
        assertion("m96", 96),
        theorem("t95", "m95", 95),
        theorem("t96", "m96", 96)
    )
}

fn counts(goals: usize, unknowns: usize, heap: usize) -> Counts {
    Counts {
        goals,
        unknowns,
        heap,
        conditions: 0,
    }
}

#[test]
fn the_oracle_replays_a_proof_in_the_order_the_screen_offers_goals() {
    let cat = catalog(&src());
    let driven = drive(&cat, id(&cat, "a1i")).unwrap();
    assert_eq!(driven.end, End::Finished);
    // ax-mp on the goal, ax-1 on the second new goal because the first is a bare unknown, then
    // the hypothesis on the first
    let steps: Vec<(u32, String)> = driven
        .trial
        .log()
        .iter()
        .map(|l| (l.step.goal, format!("{:?}", l.step.act)))
        .collect();
    let (mp, ax1, hyp) = (id(&cat, "ax-mp"), id(&cat, "ax-1"), id(&cat, "a1i.1"));
    assert_eq!(
        steps,
        [
            (0, format!("Apply({mp})")),
            (2, format!("Apply({ax1})")),
            (1, format!("Close({hyp})")),
        ]
    );
    assert_eq!(
        driven.counts,
        [counts(3, 2, 13), counts(3, 4, 21), counts(3, 4, 21)]
    );
    assert!(driven.trial.finished());
}

#[test]
fn the_oracle_ends_stuck_when_only_a_bare_unknown_is_open() {
    let cat = catalog(&src());
    let driven = drive(&cat, id(&cat, "st")).unwrap();
    assert_eq!(driven.end, End::Stuck { step: 1, goal: 1 });
    assert_eq!(driven.trial.log().len(), 1);
    // the goal is 3 nodes; cx adds its conclusion ps and its hypothesis ph, 2 bytes each
    assert_eq!(driven.counts, [counts(2, 2, 7)]);
}

#[test]
fn the_oracle_reports_which_cap_refused_which_step() {
    let cat = catalog(&src());
    let fits = drive(&cat, id(&cat, "t95")).unwrap();
    assert_eq!(fits.end, End::Finished);
    assert_eq!(fits.counts, [counts(96, 2, 6 + 5 + 95 * 5)]);
    assert_eq!((fits.closed_by_hypothesis, fits.closed_otherwise), (95, 0));
    let over = drive(&cat, id(&cat, "t96")).unwrap();
    assert_eq!(
        over.end,
        End::Refused {
            cap: Cap::Goals,
            step: 0
        }
    );
    assert_eq!(over.counts, []);
    assert_eq!(over.trial.log(), []);
}

/// Two equal hypotheses; the trial closes a goal with the first, and the library's proof uses the
/// first in `tfirst` and the second in `tsecond`.
const EQUAL: &str = "
${
  tfirst.1 $e |- ph $.
  tfirst.2 $e |- ph $.
  tfirst $p |- ( ps -> ph ) $= wph wps tfirst.1 a1i $.
$}
${
  tsecond.1 $e |- ph $.
  tsecond.2 $e |- ph $.
  tsecond $p |- ( ps -> ph ) $= wph wps tsecond.2 a1i $.
$}
";

#[test]
fn a_goal_closed_by_another_equal_hypothesis_counts_as_otherwise() {
    let cat = catalog(&format!("{}{EQUAL}", src()));
    for (theorem, by_hypothesis, otherwise) in [("tfirst", 1, 0), ("tsecond", 0, 1)] {
        let driven = drive(&cat, id(&cat, theorem)).unwrap();
        assert_eq!(driven.end, End::Finished, "{theorem}");
        assert_eq!(driven.trial.log().len(), 1, "{theorem}");
        let closed = driven.trial.session().goal(1).unwrap().state;
        assert_eq!(
            closed,
            GoalState::Closed {
                hyp: id(&cat, &format!("{theorem}.1"))
            },
            "the trial uses the first hypothesis of {theorem}"
        );
        assert_eq!(
            (driven.closed_by_hypothesis, driven.closed_otherwise),
            (by_hypothesis, otherwise),
            "{theorem}"
        );
    }
}
