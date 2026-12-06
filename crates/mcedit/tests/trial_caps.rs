mod support;

use mcedit::Catalog;
use mcedit::{
    AutoOutcome, Cap, Counts, Error, GoalId, MAX_GOALS, MAX_HEAP, MAX_UNKNOWNS, Saved, Step, Trial,
};
use std::rc::Rc;
use support::{catalog, forge, id, number, snapshot, start};

const HEAD: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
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

fn goals_db() -> String {
    format!(
        "{HEAD}{}{}{}{}${{ t $p |- ( ph -> ps ) $= ? $. $}}\n",
        many("m95", 95),
        many("m96", 96),
        many("one", 1),
        many("zero", 0)
    )
}

fn unknowns_db() -> String {
    format!(
        "{HEAD}
${{ s3.1 $e |- ( ph -> ps ) $. s3 $a |- ( ph -> ch ) $. $}}
s1 $a |- ( ph -> ph ) $.
${{ t $p |- ( ph -> ps ) $= ? $. $}}
"
    )
}

const SEVEN: &str = "( ph -> ( ph -> ( ph -> ph ) ) )";

fn heap_db() -> String {
    format!(
        "{HEAD}
${{ hb.1 $e |- {SEVEN} $. hb $a |- {SEVEN} $. $}}
${{ hd.1 $e |- ph $. hd.2 $e |- ( ph -> ps ) $. hd.3 $e |- ( ph -> ps ) $. hd $a |- {SEVEN} $. $}}
${{ t.1 $e |- ( ps -> ( ps -> ( ps -> ps ) ) ) $. t $p |- {SEVEN} $= ? $. $}}
"
    )
}

/// Applies `label` to the newest goal `times` times.
fn chain(t: &mut Trial, cat: &Rc<mcedit::Catalog>, label: &str, times: usize) {
    for _ in 0..times {
        let goal = t.session().goal_count() as GoalId - 1;
        t.apply(goal, id(cat, label)).unwrap();
    }
}

/// The step is refused with `cap`, nothing changes, and Undo takes back the group before it.
fn refused_and_unchanged(t: &mut Trial, goal: GoalId, label: &str, cap: Cap) {
    let assertion = id(t.catalog(), label);
    let before = snapshot(t);
    assert_eq!(t.apply(goal, assertion), Err(Error::Cap(cap)));
    assert_eq!(snapshot(t), before);
    let last = t.log().iter().rposition(|l| l.first).unwrap();
    assert_eq!(t.undo(), Ok(t_goal(&before, last)));
}

/// The goal of the last group, read back from the saved bytes in the snapshot.
fn t_goal(snapshot: &str, group: usize) -> GoalId {
    let bytes: Vec<u8> = snapshot
        .split("bytes [")
        .nth(1)
        .and_then(|s| s.split(']').next())
        .unwrap()
        .split(", ")
        .map(|b| b.parse().unwrap())
        .collect();
    GoalId::from(bytes[16 + 3 * group] & 0x7f)
}

#[test]
fn the_goal_table_holds_96_and_refuses_the_97th() {
    let cat = catalog(&goals_db());
    let mut t = start(&cat, "t");
    t.apply(0, id(&cat, "m95")).unwrap();
    assert_eq!(t.session().goal_count(), MAX_GOALS);
    assert_eq!(t.counts().goals, MAX_GOALS);
    // a step that adds no goal still passes at the limit
    t.apply(95, id(&cat, "zero")).unwrap();
    assert_eq!(t.counts().goals, MAX_GOALS);
    // candidates are listed whatever the caps say
    let Ok(mcedit::Candidates::List(found)) = t.candidates(94, 10) else {
        panic!("no list");
    };
    assert!(found.iter().any(|c| c.assertion == id(&cat, "one")));
    refused_and_unchanged(&mut t, 94, "one", Cap::Goals);
    assert_eq!(t.counts().goals, MAX_GOALS);

    let mut over = start(&cat, "t");
    assert_eq!(over.apply(0, id(&cat, "m96")), Err(Error::Cap(Cap::Goals)));
    assert_eq!(over.counts().goals, 1);
}

#[test]
fn the_unknowns_hold_255_and_refuse_the_256th() {
    let cat = catalog(&unknowns_db());
    let mut t = start(&cat, "t");
    chain(&mut t, &cat, "s3", 84);
    assert_eq!(t.counts().unknowns, 252);
    chain(&mut t, &cat, "s3", 1);
    assert_eq!(t.counts().unknowns, MAX_UNKNOWNS);
    assert_eq!(t.session().store().meta_count(), MAX_UNKNOWNS);
    let newest = t.session().goal_count() as GoalId - 1;
    let before = snapshot(&t);
    assert_eq!(
        t.apply(newest, id(&cat, "s3")),
        Err(Error::Cap(Cap::Unknowns))
    );
    assert_eq!(snapshot(&t), before);
    refused_and_unchanged(&mut t, newest, "s1", Cap::Unknowns);
    assert_eq!(t.counts().unknowns, 252);
}

#[test]
fn the_heap_holds_1400_bytes_and_refuses_the_next_step() {
    let cat = catalog(&heap_db());
    let mut t = start(&cat, "t");
    // the goal and the hypothesis are 7 nodes each
    assert_eq!(t.counts().heap, 14);
    chain(&mut t, &cat, "hb", 62);
    // each application adds 11 bytes for the conclusion and 11 for the hypothesis
    assert_eq!(t.counts().heap, 14 + 62 * 22);
    assert_eq!(t.counts().heap, 1378);
    chain(&mut t, &cat, "hb", 1);
    assert_eq!(t.counts().heap, MAX_HEAP);
    let newest = t.session().goal_count() as GoalId - 1;
    refused_and_unchanged(&mut t, newest, "hb", Cap::Heap);
    assert_eq!(t.counts().heap, 1378);
    assert!(t.counts().unknowns < MAX_UNKNOWNS && t.counts().goals < MAX_GOALS);
}

#[test]
fn a_theorem_whose_statement_passes_a_cap_is_not_started() {
    let mut src = String::from(HEAD);
    // a balanced tree of 2,047 nodes, more than the heap holds
    let mut wide = String::from("ph");
    for _ in 0..10 {
        wide = format!("( {wide} -> {wide} )");
    }
    src.push_str(&format!("${{ big $p |- {wide} $= ? $. $}}\n"));
    let cat = catalog(&src);
    assert!(matches!(
        Trial::start(cat.clone(), id(&cat, "big")),
        Err(Error::Cap(Cap::Heap))
    ));
}

#[test]
fn the_counts_follow_the_session_after_every_step() {
    let cat = catalog(&unknowns_db());
    let mut t = start(&cat, "t");
    for _ in 0..10 {
        let goal = t.session().goal_count() as GoalId - 1;
        t.apply(goal, id(&cat, "s3")).unwrap();
        let Counts {
            goals, unknowns, ..
        } = t.counts();
        assert_eq!(goals, t.session().goal_count());
        assert_eq!(unknowns, t.session().store().meta_count());
    }
    assert_eq!(t.counts().unknowns, 30);
    assert_eq!(t.counts().goals, 11);
}

#[test]
fn the_heap_passes_at_1400_and_is_refused_at_1401() {
    let cat = catalog(&heap_db());
    let cost = |label: &str| {
        let mut t = start(&cat, "t");
        t.apply(0, id(&cat, label)).unwrap();
        t.counts().heap - 14
    };
    assert_eq!((cost("hb"), cost("hd")), (22, 23));
    let mut t = start(&cat, "t");
    chain(&mut t, &cat, "hb", 62);
    assert_eq!(t.counts().heap, MAX_HEAP - 22);
    let newest = t.session().goal_count() as GoalId - 1;
    let before = snapshot(&t);
    assert_eq!(t.apply(newest, id(&cat, "hd")), Err(Error::Cap(Cap::Heap)));
    assert_eq!(snapshot(&t), before);
    t.apply(newest, id(&cat, "hb")).unwrap();
    assert_eq!(t.counts().heap, MAX_HEAP);
}

/// `times` applications of `label`, each to the goal the one before made.
fn chained(cat: &Catalog, label: &str, times: usize) -> Vec<(u8, u16)> {
    (0..times)
        .map(|i| (0x80 | i as u8, number(cat, label)))
        .collect()
}

/// The counts after the steps replay, or the position of the step that passes a cap and why.
fn replay(
    cat: &Rc<Catalog<'static>>,
    theorem: &str,
    steps: &[(u8, u16)],
) -> Result<Counts, (usize, Error)> {
    match Trial::open(cat.clone(), &forge(cat, theorem, steps)) {
        Ok((t, _)) => Ok(t.counts()),
        Err(Error::Saved(Saved::Replay(at, why))) => Err((at, *why)),
        Err(Error::Saved(other)) => panic!("{other:?}"),
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn saved_bytes_whose_replay_passes_a_cap_are_refused_at_that_step() {
    let cat = catalog(&heap_db());
    let hb = number(&cat, "hb");
    let mut steps = chained(&cat, "hb", 63);
    assert_eq!(replay(&cat, "t", &steps).map(|c| c.heap), Ok(MAX_HEAP));
    steps.push((0xbf, hb));
    assert_eq!(replay(&cat, "t", &steps), Err((63, Error::Cap(Cap::Heap))));
    let mut steps = chained(&cat, "hb", 62);
    steps.push((0x80 | 62, number(&cat, "hd")));
    assert_eq!(replay(&cat, "t", &steps), Err((62, Error::Cap(Cap::Heap))));

    let cat = catalog(&unknowns_db());
    let mut steps = chained(&cat, "s3", 85);
    assert_eq!(
        replay(&cat, "t", &steps).map(|c| c.unknowns),
        Ok(MAX_UNKNOWNS)
    );
    steps.push((0x80 | 85, number(&cat, "s3")));
    assert_eq!(
        replay(&cat, "t", &steps),
        Err((85, Error::Cap(Cap::Unknowns)))
    );

    let cat = catalog(&goals_db());
    let (m95, one) = (number(&cat, "m95"), number(&cat, "one"));
    assert_eq!(
        replay(&cat, "t", &[(0x80, m95)]).map(|c| c.goals),
        Ok(MAX_GOALS)
    );
    assert_eq!(
        replay(&cat, "t", &[(0x80, m95), (0x80 | 94, one)]),
        Err((1, Error::Cap(Cap::Goals)))
    );
}

fn auto_db(zero: bool) -> String {
    format!(
        "{HEAD}{}{}{}${{ t $p |- ( ph -> ps ) $= ? $. $}}\n",
        many("m94", 94),
        many("two", 2),
        if zero { many("zero", 0) } else { String::new() }
    )
}

#[test]
fn auto_goes_on_past_a_step_that_would_pass_a_cap_and_leaves_the_trial_as_it_was() {
    let cat = catalog(&auto_db(true));
    let mut t = start(&cat, "t");
    t.apply(0, id(&cat, "m94")).unwrap();
    assert_eq!(t.counts().goals, MAX_GOALS - 1);
    assert_eq!(t.apply(1, id(&cat, "two")), Err(Error::Cap(Cap::Goals)));
    let before = snapshot(&t);
    let run = t.auto(1, || false).unwrap();
    // m94 and two would pass the goal table and are refused; zero closes the goal
    let zero = Step {
        goal: 1,
        act: mcedit::Act::Apply(id(&cat, "zero")),
    };
    assert_eq!(
        (run.outcome, run.attempts),
        (AutoOutcome::Found(vec![zero]), 3)
    );
    assert_eq!(snapshot(&t), before);

    let cat = catalog(&auto_db(false));
    let mut t = start(&cat, "t");
    t.apply(0, id(&cat, "m94")).unwrap();
    let before = snapshot(&t);
    let run = t.auto(1, || false).unwrap();
    assert_eq!((run.outcome, run.attempts), (AutoOutcome::Nothing, 2));
    assert_eq!(snapshot(&t), before);
}
