mod support;

use mcedit::{
    AutoOrder, Candidates, Cap, Catalog, Error, GoalId, MAX_CONDITIONS, MAX_FRAMES, MAX_GOALS,
    MAX_HEAP, MAX_UNKNOWNS, MAX_VISITS, Trial, fits,
};
use std::rc::Rc;
use support::{catalog, id, snapshot, start};

const HEAD: &str = "
$c ( ) -> -. wff |- setvar A. $.
$v ph ps ch th x y z w $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
vx $f setvar x $.
vy $f setvar y $.
vz $f setvar z $.
vw $f setvar w $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
wal $a wff A. x ph $.
";

/// An assertion with the hypotheses `hyps` and the conclusion `concl`, scoped with `extra`.
fn rule(label: &str, extra: &str, hyps: &[&str], concl: &str) -> String {
    let mut out = format!("${{\n{extra}\n");
    for (i, h) in hyps.iter().enumerate() {
        out.push_str(&format!("  {label}.{i} $e |- {h} $.\n"));
    }
    out.push_str(&format!("  {label} $a |- {concl} $.\n$}}\n"));
    out
}

fn many(label: &str, hyps: usize, hyp: &str, concl: &str) -> String {
    rule(label, "", &vec![hyp; hyps], concl)
}

type Listed = Vec<(String, usize)>;

/// The candidates for `goal` among `labels`, with their goal counts, in the order given.
fn listed(t: &mut Trial, goal: GoalId, labels: &[&str]) -> Listed {
    let Ok(Candidates::List(found)) = t.candidates(goal, usize::MAX) else {
        panic!("no list");
    };
    let all: Listed = found
        .iter()
        .map(|c| (t.catalog().db.stmt(c.assertion).label.clone(), c.new_goals))
        .collect();
    labels
        .iter()
        .filter_map(|l| all.iter().find(|(label, _)| label == l).cloned())
        .collect()
}

/// `listed` in the section order and again in database order, which must agree on the set.
fn listed_both(t: &mut Trial, goal: GoalId, labels: &[&str]) -> Listed {
    let section = listed(t, goal, labels);
    t.set_candidate_order(AutoOrder::Database);
    let database = listed(t, goal, labels);
    t.set_candidate_order(AutoOrder::Candidates);
    assert_eq!(section, database);
    section
}

fn entry(label: &str, goals: usize) -> (String, usize) {
    (label.to_string(), goals)
}

/// What a real apply of `label` on `goal` says, with the visits and frames it made, and nothing
/// changed after.
fn real(t: &mut Trial, goal: GoalId, label: &str) -> (Result<(), Error>, usize, usize) {
    let mark = t.mark();
    let done = t.apply(goal, id(t.catalog(), label)).map(drop);
    let seen = (done, t.work(), t.frames());
    t.rollback(mark);
    seen
}

fn newest(t: &Trial) -> GoalId {
    t.session().goal_count() as GoalId - 1
}

fn chain(t: &mut Trial, label: &str, times: usize) {
    for _ in 0..times {
        let goal = newest(t);
        t.apply(goal, id(t.catalog(), label)).unwrap();
    }
}

/// At the edge of `cap`: `apply` answers the cap error and changes nothing.
fn refused(t: &mut Trial, goal: GoalId, label: &str, cap: Cap) {
    let before = snapshot(t);
    assert_eq!(
        t.apply(goal, id(t.catalog(), label)),
        Err(Error::Cap(cap)),
        "{label}"
    );
    assert_eq!(snapshot(t), before);
}

fn goals_db() -> String {
    let t = "${ t.1 $e |- ( ps -> ph ) $. t $p |- ( ph -> ps ) $= ? $. $}\n";
    format!(
        "{HEAD}{}{}{}{}{}{}{}{}{t}",
        many("m94", 94, "( ph -> ps )", "( ph -> ps )"),
        many("m95", 95, "( ph -> ps )", "( ph -> ps )"),
        many("gpass", 0, "ph", "( ph -> ph )"),
        many("gover", 1, "( ph -> ps )", "( ph -> ph )"),
        many("gtwo", 2, "( ph -> ps )", "( ph -> ph )"),
        rule("gbad", "", &["ph", "ps"], "( -. ph -> ps )"),
        rule("gok", "", &["( ps -> ph )"], "( ph -> ps )"),
        many("gfit", 1, "( ph -> ps )", "( ph -> ps )"),
    )
}

const GOALS_SET: [&str; 6] = ["gpass", "gover", "gtwo", "gbad", "gok", "gfit"];

#[test]
fn the_goals_cap_is_met_before_unification_and_listed_by_shape() {
    let cat = catalog(&goals_db());
    // 95 goals made: one more fits, two do not
    let mut t = start(&cat, "t");
    t.apply(0, id(&cat, "m94")).unwrap();
    assert_eq!(t.counts().goals, MAX_GOALS - 1);
    let under = listed_both(&mut t, 1, &GOALS_SET);
    // gpass and gover pass the cap and do not unify, gbad does not fit, gok leaves its
    // hypothesis equal to the theorem's, gtwo is over by one and fits
    assert_eq!(under, [entry("gtwo", 2), entry("gok", 0), entry("gfit", 1)]);
    t.apply(1, id(&cat, "gover")).unwrap_err();
    assert_eq!(t.counts().goals, MAX_GOALS - 1);
    refused(&mut t, 1, "gtwo", Cap::Goals);
    t.apply(1, id(&cat, "gok")).unwrap();
    assert_eq!(t.counts().goals, MAX_GOALS);

    // 96 goals made: one more is over, and its count is every hypothesis
    let mut t = start(&cat, "t");
    t.apply(0, id(&cat, "m95")).unwrap();
    assert_eq!(t.counts().goals, MAX_GOALS);
    let at = listed_both(&mut t, 1, &GOALS_SET);
    assert_eq!(
        at,
        [
            entry("gover", 1),
            entry("gtwo", 2),
            entry("gok", 1),
            entry("gfit", 1)
        ]
    );
    for label in ["gover", "gtwo", "gok", "gfit", "gbad"] {
        refused(&mut t, 1, label, Cap::Goals);
    }
    // gpass adds no goal, so it passes, does not unify and is not listed
    assert!(at.iter().all(|(l, _)| l != "gpass"));
    t.apply(1, id(&cat, "gpass")).unwrap_err();
}

fn unknowns_db() -> String {
    let k = "( ph -> ( ps -> ch ) )";
    format!(
        "{HEAD}{}{}{}{}${{ t $p |- {k} $= ? $. $}}\n",
        many("k3", 1, k, k),
        rule("u3", "", &["ch"], "( ph -> ( ph -> ps ) )"),
        rule("u4", "", &["( th -> ch )"], "( ph -> ( ph -> ps ) )"),
        rule("ubad", "", &["( th -> ch )"], "( -. ph -> ( ps -> ch ) )"),
    )
}

#[test]
fn the_unknowns_cap_is_met_before_unification_and_listed_by_shape() {
    let cat = catalog(&unknowns_db());
    let mut t = start(&cat, "t");
    chain(&mut t, "k3", 84);
    assert_eq!(t.counts().unknowns, MAX_UNKNOWNS - 3);
    let goal = newest(&t);
    // k3 unifies and adds 3; u3 adds 3 and does not unify; u4 adds 4 and ubad does not fit
    let found = listed_both(&mut t, goal, &["k3", "u3", "u4", "ubad"]);
    assert_eq!(found, [entry("k3", 1), entry("u4", 1)]);
    t.apply(goal, id(&cat, "u3")).unwrap_err();
    refused(&mut t, goal, "u4", Cap::Unknowns);
    refused(&mut t, goal, "ubad", Cap::Unknowns);
    // one more unknown and u3 is over too
    chain(&mut t, "k3", 1);
    assert_eq!(t.counts().unknowns, MAX_UNKNOWNS);
    let goal = newest(&t);
    let found = listed_both(&mut t, goal, &["k3", "u3", "u4", "ubad"]);
    assert_eq!(found, [entry("k3", 1), entry("u3", 1), entry("u4", 1)]);
    refused(&mut t, goal, "k3", Cap::Unknowns);
}

fn heap_db() -> String {
    let seven = "( ph -> ( ph -> ( ph -> ps ) ) )";
    let near = "( ph -> ( ph -> ( ph -> ph ) ) )";
    let wide = "( ph -> ( ps -> ch ) )";
    format!(
        "{HEAD}{}{}{}{}{}${{ t $p |- {seven} $= ? $. $}}\n",
        many("hb", 1, seven, seven),
        rule("hpass", "", &[wide, wide, "ph"], near),
        rule("hover", "", &[wide, wide, "-. ph"], near),
        many("hbad", 3, wide, "( -. ph -> ( ph -> ( ph -> ps ) ) )"),
        rule("hnone", "", &[], "( ph -> ps )"),
    )
}

#[test]
fn the_heap_cap_is_met_before_unification_and_listed_by_shape() {
    let cat = catalog(&heap_db());
    let mut t = start(&cat, "t");
    chain(&mut t, "hb", 62);
    // 29 bytes of room: hpass costs 11 + 8 + 8 + 2, hover one more
    assert_eq!(MAX_HEAP - t.counts().heap, 29);
    let goal = newest(&t);
    let found = listed_both(&mut t, goal, &["hb", "hpass", "hover", "hbad"]);
    assert_eq!(found, [entry("hb", 1), entry("hover", 3)]);
    t.apply(goal, id(&cat, "hpass")).unwrap_err();
    refused(&mut t, goal, "hover", Cap::Heap);
    refused(&mut t, goal, "hbad", Cap::Heap);
}

fn conditions_db() -> String {
    let t = "( A. x A. y ph -> A. z A. w ph )";
    let all = "$d x y z w $.";
    format!(
        "{HEAD}{}{}{}{}${{ $d x y z w $. t $p |- {t} $= ? $. $}}\n",
        rule("dvk", all, &[t], t),
        rule(
            "cpass",
            all,
            &["( A. z A. w ph -> ph )"],
            "( A. x A. y ph -> A. y A. x ph )"
        ),
        rule(
            "cover",
            &format!("{all} $d x ph $."),
            &["( A. z A. w ph -> ph )"],
            "( A. x A. y ph -> A. y A. x ph )"
        ),
        rule(
            "cbad",
            &format!("{all} $d x ph $."),
            &["( A. x A. y ph -> A. z A. w ph )"],
            "( -. ph -> A. z A. w ph )"
        ),
    )
}

#[test]
fn the_conditions_cap_is_met_before_unification_and_listed_by_shape() {
    let cat = catalog(&conditions_db());
    let mut t = start(&cat, "t");
    chain(&mut t, "dvk", 31);
    // 6 of room: cpass stores 6 pairs, cover 7
    assert_eq!(MAX_CONDITIONS - t.counts().conditions, 6);
    let goal = newest(&t);
    let found = listed_both(&mut t, goal, &["dvk", "cpass", "cover", "cbad"]);
    assert_eq!(found, [entry("dvk", 1), entry("cover", 1)]);
    t.apply(goal, id(&cat, "cpass")).unwrap_err();
    refused(&mut t, goal, "cover", Cap::Conditions);
    refused(&mut t, goal, "cbad", Cap::Conditions);
}

fn dv_db() -> String {
    let t = "( A. x ph -> ph )";
    format!(
        "{HEAD}{}${{ t $p |- {t} $= ? $. $}}\n${{ $d x ph $. s $p |- {t} $= ? $. $}}\n",
        rule("dvx", "$d x ph $.", &[], t)
    )
}

#[test]
fn a_candidate_that_breaks_a_distinct_variable_rule_is_listed_and_refused_by_apply() {
    let cat = catalog(&dv_db());
    let mut t = start(&cat, "t");
    assert_eq!(listed_both(&mut t, 0, &["dvx"]), [entry("dvx", 0)]);
    let before = snapshot(&t);
    assert!(matches!(
        t.apply(0, id(&cat, "dvx")),
        Err(Error::Distinct(v)) if !v.is_empty()
    ));
    assert_eq!(snapshot(&t), before);
    // the same assertion under a theorem that declares the pair applies
    let mut s = start(&cat, "s");
    assert_eq!(listed_both(&mut s, 0, &["dvx"]), [entry("dvx", 0)]);
    s.apply(0, id(&cat, "dvx")).unwrap();
}

/// A theorem `t` of `( ph -> BIG )` of `big` nodes; B splits its goal at an unknown, and each
/// step of `chain` binds the unknown the goal before it left, so goal 2 holds a tower.
fn tower_db(big: usize, hyps: usize) -> String {
    let guarded = "( ph -> ch )";
    let t = format!("( ph -> {} )", balanced(big));
    let mut src = format!(
        "{HEAD}{}{}{}{}{}",
        rule("B", "", &[guarded, "( ch -> ps )"], "( ph -> ps )"),
        rule("C1", "", &[guarded], "( ph -> -. ch )"),
        rule("C2", "", &[guarded], "( ph -> ( ch -> ch ) )"),
        rule("X", "", &[], "( ph -> ps )"),
        rule("Y", "", &[&nots(hyps, "ch")], "( ph -> ps )"),
    );
    let hyp = format!("  t.0 $e |- {} $.\n", nots(hyps, "ph"));
    src.push_str(&format!("${{\n{hyp}  t $p |- {t} $= ? $.\n$}}\n"));
    src
}

fn nots(k: usize, inner: &str) -> String {
    format!("{}{inner}", "-. ".repeat(k))
}

/// A wff of `nodes` nodes over `ps`.
fn balanced(nodes: usize) -> String {
    match nodes {
        0 | 1 => "ps".into(),
        2 => "-. ps".into(),
        n => format!(
            "( {} -> {} )",
            balanced((n - 1) / 2),
            balanced(n - 1 - (n - 1) / 2)
        ),
    }
}

/// B on the theorem, then `depth` applications of `step` down the first hypothesis. Goal 2 is
/// `( tower -> BIG )`.
fn tower(cat: &Rc<Catalog<'static>>, step: &str, depth: usize) -> Trial<'static> {
    let mut t = start(cat, "t");
    t.apply(0, id(cat, "B")).unwrap();
    let mut tip = 1;
    for _ in 0..depth {
        t.apply(tip, id(cat, step)).unwrap();
        tip = newest(&t);
    }
    t
}

/// For each of `labels` the real apply's outcome and whether the dry step lists it, which agree.
fn agree(
    t: &mut Trial,
    goal: GoalId,
    labels: &[&str],
) -> Vec<(Result<(), Error>, usize, usize, bool)> {
    let found = listed(t, goal, labels);
    labels
        .iter()
        .map(|&label| {
            let (done, visits, frames) = real(t, goal, label);
            let is_listed = found.iter().any(|(l, _)| l == label);
            assert_eq!(
                done.is_ok(),
                is_listed,
                "{label}: apply says {done:?} after {visits} visits and {frames} frames"
            );
            (done, visits, frames, is_listed)
        })
        .collect()
}

/// Over states that grow, each a listing flag and the count the cap limits: every state is
/// listed up to one, the last listed has `cap` of the count, and the first one not has `cap + 1`.
fn edge(seen: &[(bool, usize)], cap: usize, what: &str) {
    let first_out = seen
        .iter()
        .position(|s| !s.0)
        .expect("a state past the cap");
    assert!(first_out > 0, "{what}: a state inside the cap");
    assert_eq!(seen[first_out - 1], (true, cap), "{what}");
    assert_eq!(seen[first_out].1, cap + 1, "{what}");
    assert!(seen[first_out..].iter().all(|s| !s.0), "{what}");
}

#[test]
fn the_frames_cap_lists_a_candidate_at_32_and_not_at_33() {
    let mut seen = Vec::new();
    for depth in 24..40 {
        let cat = catalog(&tower_db(1, 1));
        let mut t = tower(&cat, "C1", depth);
        let (_, _, frames, is_listed) = agree(&mut t, 2, &["X"]).remove(0);
        seen.push((is_listed, frames));
    }
    edge(&seen, MAX_FRAMES, "frames");
}

const BIG_AT: usize = 1021;

#[test]
fn the_visits_cap_lists_a_candidate_at_2048_and_not_at_2049() {
    // X unifies a tower of 1,023 nodes and BIG; Y also tests its hypothesis against the
    // theorem's, a visit a node of its chain of nots
    let (mut x, mut y) = (Vec::new(), Vec::new());
    for big in BIG_AT - 8..BIG_AT + 6 {
        let cat = catalog(&tower_db(big, 3));
        let mut t = tower(&cat, "C2", 9);
        let seen = agree(&mut t, 2, &["X", "Y"]);
        x.push((seen[0].3, seen[0].1));
        y.push((seen[1].3, seen[1].1));
    }
    edge(&x, MAX_VISITS, "X");
    edge(&y, MAX_VISITS, "Y");
}

const RULE_SRC: &str = "
$c ( ) -> -. wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
fa $a |- ( ph -> ( ps -> ph ) ) $.
frep $a |- ( ph -> ( ps -> ps ) ) $.
fnot $a |- ( ph -> ( -. ps -> -. ph ) ) $.
fsyn $a |- -. ph $.
fvar $a |- ph $.
fmid $a |- ( ph -> ( ps -> ( ch -> ph ) ) ) $.
fneg $a |- ( -. ph -> ( -. ps -> ph ) ) $.
fwi $a |- ( ( ph -> ps ) -> ( -. ps -> ph ) ) $.
${ b.1 $e |- ( ph -> ch ) $. b.2 $e |- ( ch -> ps ) $. b $a |- ( ph -> ps ) $. $}
${ c.1 $e |- ( ph -> ch ) $. c $a |- ( ph -> -. ch ) $. $}
${ t $p |- ( ph -> ( -. ps -> ph ) ) $= ? $. $}
";

fn shape(t: &Trial, goal: GoalId, label: &str) -> bool {
    let cat = t.catalog();
    let parsed = cat.parsed(id(cat, label)).unwrap();
    let term = t.session().goal(goal).unwrap().term;
    fits(t.session().store(), cat.db, term, &parsed.conclusion)
}

#[test]
fn the_structural_rule_reads_the_two_trees_in_preorder() {
    let cat = catalog(RULE_SRC);
    let mut t = start(&cat, "t");
    // ( ph -> ( -. ps -> ph ) ) with every variable fixed
    for (label, expected) in [
        // a variable of the assertion matches any subterm
        ("fa", true),
        // a repeated variable need not get the same term
        ("frep", true),
        ("fvar", true),
        // a fixed variable of the goal matches only a variable of the assertion
        ("fnot", false),
        // two syntax nodes are the same axiom or the rule fails
        ("fsyn", false),
        // a node deeper than the goal's tree
        ("fmid", false),
    ] {
        assert_eq!(shape(&t, 0, label), expected, "{label}");
    }
    // the rule is not unification: frep fits and does not unify
    let found = listed(&mut t, 0, &["fa", "frep"]);
    assert_eq!(found, [entry("fa", 0)]);

    // goal 1 is ( ph -> ?c ): an unknown matches any subtree
    t.apply(0, id(&cat, "b")).unwrap();
    for (label, expected) in [
        ("fa", true),
        ("frep", true),
        ("fnot", true),
        ("fsyn", false),
        ("fmid", true),
    ] {
        assert_eq!(shape(&t, 1, label), expected, "?c {label}");
    }
    // goal 2 is ( ?c -> ( -. ps -> ph ) ) and ?c is free: any first child fits
    assert!(shape(&t, 2, "fneg") && shape(&t, 2, "fwi"));
    // bound to -. ?d, the unknown is followed: a negation fits and a conditional does not
    t.apply(1, id(&cat, "c")).unwrap();
    assert!(shape(&t, 2, "fneg"));
    assert!(!shape(&t, 2, "fwi"));
    assert_eq!(listed(&mut t, 2, &["fneg", "fwi"]), [entry("fneg", 0)]);
}

const ORDER_SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
a1 $a |- ( ph -> ph ) $.
${ b1.1 $e |- ph $. b1 $a |- ps $. $}
a2 $a |- ( ph -> ( ps -> ph ) ) $.
a3 $a |- ( ph -> ps ) $.
a4 $a |- ( ph -> ( ps -> ch ) ) $.
a5 $a |- ( ph -> ( ps -> ps ) ) $.
a6 $a |- ( ph -> ph ) $.
${ c1.1 $e |- ( ph -> ph ) $. c1 $a |- ( ph -> ( ph -> ph ) ) $. $}
${ t $p |- ( ph -> ( ph -> ph ) ) $= ? $. $}
a7 $a |- ( ph -> ph ) $.
";

#[test]
fn database_order_lists_the_sections_set_by_rising_statement_number() {
    let cat = catalog(ORDER_SRC);
    let mut t = start(&cat, "t");
    let all = |t: &mut Trial, limit| match t.candidates(0, limit).unwrap() {
        Candidates::List(l) => l,
        other => panic!("{other:?}"),
    };
    let section = all(&mut t, usize::MAX);
    t.set_candidate_order(AutoOrder::Database);
    let database = all(&mut t, usize::MAX);
    let mut sorted = section.clone();
    sorted.sort_by_key(|c| c.assertion);
    assert_eq!(database, sorted);
    assert_eq!(database.len(), 6);
    // the section order puts the larger conclusions first, so it is not the database's
    assert_ne!(section, database);
    assert!(database.iter().all(|c| c.assertion < id(&cat, "t")));
    for limit in [0, 1, 3, database.len(), database.len() + 5] {
        let cut = all(&mut t, limit);
        assert_eq!(cut, database[..limit.min(database.len())], "{limit}");
    }
    // under a limit the two orders keep different assertions
    let few = all(&mut t, 2);
    t.set_candidate_order(AutoOrder::Candidates);
    assert_ne!(all(&mut t, 2), few);
}

#[test]
fn the_order_survives_undo() {
    let cat = catalog(ORDER_SRC);
    let mut t = start(&cat, "t");
    t.set_candidate_order(AutoOrder::Database);
    let Ok(Candidates::List(first)) = t.candidates(0, usize::MAX) else {
        panic!("no list");
    };
    t.apply(0, id(&cat, "c1")).unwrap();
    let Ok(Candidates::List(inner)) = t.candidates(1, usize::MAX) else {
        panic!("no list");
    };
    assert!(inner.len() >= 2 && inner.windows(2).all(|w| w[0].assertion < w[1].assertion));
    assert_eq!(t.undo(), Ok(0));
    let Ok(Candidates::List(again)) = t.candidates(0, usize::MAX) else {
        panic!("no list");
    };
    assert_eq!(again, first);
}
