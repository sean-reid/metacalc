use crate::cand::*;
use crate::caps::{apply, lib, run};
use crate::oracle::Both;
use crate::rig::*;
use mcedit::Act;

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

/// A proof the packer takes and nothing reads: the engine never looks at a theorem's proof.
fn theorem(label: &str, extra: &str, hyps: &[&str], concl: &str) -> String {
    let mut out = format!("${{\n{extra}\n");
    for (i, h) in hyps.iter().enumerate() {
        out.push_str(&format!("  {label}.{i} $e |- {h} $.\n"));
    }
    out.push_str(&format!("  {label} $p |- {concl} $= wph $.\n$}}\n"));
    out
}

/// What eg_try says for `label` on `goal`: status and E.
fn say(b: &mut Both, goal: u32, label: &str) -> (u8, u8) {
    let n = b.mirror.number(label);
    let out = b.eg.try_apply(goal as u8, n);
    (out.status(), out.de as u8)
}

fn expect(b: &mut Both, goal: u32, rows: &[(&str, u8, Option<u8>)], ctx: &str) {
    for &(label, status, e) in rows {
        let (got, k) = say(b, goal, label);
        assert_eq!(got, status, "{ctx}: {label}");
        if let Some(e) = e {
            assert_eq!(k, e, "{ctx}: {label}: E");
        }
    }
    let mut found = Found::default();
    check_goal(b, goal, &mut found, ctx);
}

fn goals_src() -> String {
    format!(
        "{HEAD}{}{}{}{}{}{}{}{}{}{}",
        many("m32", 32, "( ph -> ps )", "( ph -> ps )"),
        many("m30", 30, "( ph -> ps )", "( ph -> ps )"),
        many("m31", 31, "( ph -> ps )", "( ph -> ps )"),
        many("gpass", 0, "ph", "( ph -> ph )"),
        many("gover", 1, "( ph -> ps )", "( ph -> ph )"),
        many("gtwo", 2, "( ph -> ps )", "( ph -> ph )"),
        rule("gbad", "", &["ph", "ps"], "( -. ph -> ps )"),
        rule("gok", "", &["( ps -> ph )"], "( ph -> ps )"),
        many("gfit", 1, "( ph -> ps )", "( ph -> ps )"),
        theorem("t", "", &["( ps -> ph )"], "( ph -> ps )"),
    )
}

#[test]
fn the_goals_cap_is_answered_with_the_assertions_hypothesis_count_and_a_hit_that_closes_one_drops_it()
 {
    let l = lib(&goals_src());
    for (m, rows) in [
        (
            "m30",
            &[
                ("gpass", CONSTRUCTOR, None),
                ("gover", CONSTRUCTOR, None),
                ("gtwo", CAP_GOALS, Some(2)),
                ("gbad", CAP_GOALS, Some(2)),
                ("gok", OK, Some(0)),
                ("gfit", OK, Some(1)),
            ][..],
        ),
        (
            "m31",
            &[
                ("gpass", CONSTRUCTOR, None),
                ("gover", CAP_GOALS, Some(1)),
                ("gtwo", CAP_GOALS, Some(2)),
                ("gbad", CAP_GOALS, Some(2)),
                ("gok", CAP_GOALS, Some(1)),
                ("gfit", CAP_GOALS, Some(1)),
            ][..],
        ),
    ] {
        run(&l, "t", WS_BELOW, |b| {
            b.eg.rig.sp = STACK_TOP;
            let m32 = apply(b, "m32");
            b.taken(0, m32, "to 33 goals");
            b.taken(1, m32, "to 65 goals");
            let act = apply(b, m);
            b.taken(2, act, m);
            let goals = b.eg.var("V_NGOAL");
            assert_eq!(usize::from(goals), if m == "m30" { 95 } else { 96 });
            expect(b, 3, rows, m);
        });
    }
}

fn unknowns_src() -> String {
    let k = "( ph -> ( ps -> ch ) )";
    format!(
        "{HEAD}{}{}{}{}{}",
        many("k3", 1, k, k),
        rule("u3", "", &["ch"], "( ph -> ( ph -> ps ) )"),
        rule("u4", "", &["( th -> ch )"], "( ph -> ( ph -> ps ) )"),
        rule("ubad", "", &["( th -> ch )"], "( -. ph -> ( ps -> ch ) )"),
        theorem("t", "", &[], k),
    )
}

#[test]
fn the_unknowns_cap_is_met_on_either_side_of_its_edge() {
    let l = lib(&unknowns_src());
    run(&l, "t", WS_BELOW, |b| {
        b.eg.rig.sp = STACK_TOP;
        b.chain("k3", 84, "to 252 unknowns");
        assert_eq!(b.eg.var("V_NUNK"), 252);
        let goal = b.trial.session().goal_count() as u32 - 1;
        expect(
            b,
            goal,
            &[
                ("k3", OK, Some(1)),
                ("u3", CONSTRUCTOR, None),
                ("u4", CAP_UNKNOWNS, Some(1)),
                ("ubad", CAP_UNKNOWNS, Some(1)),
            ],
            "three below the cap",
        );
        b.chain("k3", 1, "to 255 unknowns");
        assert_eq!(b.eg.var("V_NUNK"), 255);
        let goal = b.trial.session().goal_count() as u32 - 1;
        expect(
            b,
            goal,
            &[
                ("k3", CAP_UNKNOWNS, Some(1)),
                ("u3", CAP_UNKNOWNS, Some(1)),
                ("u4", CAP_UNKNOWNS, Some(1)),
            ],
            "at the cap",
        );
    });
}

fn heap_src() -> String {
    let seven = "( ph -> ( ph -> ( ph -> ps ) ) )";
    let near = "( ph -> ( ph -> ( ph -> ph ) ) )";
    let wide = "( ph -> ( ps -> ch ) )";
    format!(
        "{HEAD}{}{}{}{}{}{}",
        many("hb", 1, seven, seven),
        rule("hpass", "", &[wide, wide, "ph"], near),
        rule("hover", "", &[wide, wide, "-. ph"], near),
        many("hbad", 3, wide, "( -. ph -> ( ph -> ( ph -> ps ) ) )"),
        rule("hnone", "", &[], "( ph -> ps )"),
        theorem("t", "", &[], seven),
    )
}

#[test]
fn the_heap_cap_is_met_with_29_bytes_of_room_and_an_assertion_one_byte_over() {
    let l = lib(&heap_src());
    run(&l, "t", WS_BELOW, |b| {
        b.eg.rig.sp = STACK_TOP;
        b.chain("hb", 62, "to 29 bytes of room");
        assert_eq!(
            1400 - (usize::from(b.eg.word(k("V_HEAP"))) - k("EG_HEAP")),
            29
        );
        let goal = b.trial.session().goal_count() as u32 - 1;
        expect(
            b,
            goal,
            &[
                ("hb", OK, Some(1)),
                ("hpass", CONSTRUCTOR, None),
                ("hover", CAP_HEAP, Some(3)),
                ("hbad", CAP_HEAP, Some(3)),
            ],
            "heap",
        );
    });
}

fn conds_src() -> String {
    let t = "( A. x A. y ph -> A. z A. w ph )";
    let all = "$d x y z w $.";
    format!(
        "{HEAD}{}{}{}{}{}",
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
        theorem("t", all, &[], t),
    )
}

#[test]
fn the_conditions_cap_is_met_with_six_of_room_and_an_assertion_that_stores_seven() {
    let l = lib(&conds_src());
    run(&l, "t", WS_BELOW, |b| {
        b.eg.rig.sp = STACK_TOP;
        b.chain("dvk", 31, "to 186 conditions");
        assert_eq!(192 - usize::from(b.eg.var("V_NCOND")), 6);
        let goal = b.trial.session().goal_count() as u32 - 1;
        expect(
            b,
            goal,
            &[
                ("dvk", OK, Some(1)),
                ("cpass", CONSTRUCTOR, None),
                ("cover", CAP_CONDS, Some(1)),
                ("cbad", CAP_CONDS, Some(1)),
            ],
            "conditions",
        );
    });
}

fn dv_src() -> String {
    let t = "( A. x ph -> ph )";
    format!(
        "{HEAD}{}{}",
        rule("dvx", "$d x ph $.", &[], t),
        theorem("t", "", &[], t)
    )
}

#[test]
fn a_candidate_that_breaks_a_distinct_variable_rule_is_listed_though_the_step_is_refused() {
    let l = lib(&dv_src());
    run(&l, "t", WS_BELOW, |b| {
        b.eg.rig.sp = STACK_TOP;
        expect(b, 0, &[("dvx", OK, Some(0))], "dv");
        let n = b.mirror.number("dvx");
        let committed = b.eg.apply(0, n);
        assert_eq!(committed.status(), DISTINCT, "the real step is refused");
    });
}

fn tower_src(big: usize, hyps: usize) -> String {
    let guarded = "( ph -> ch )";
    let t = format!("( ph -> {} )", balanced(big));
    let nots = |k: usize, inner: &str| format!("{}{inner}", "-. ".repeat(k));
    let hyp = nots(hyps, "ph");
    format!(
        "{HEAD}{}{}{}{}{}{}",
        rule("B", "", &[guarded, "( ch -> ps )"], "( ph -> ps )"),
        rule("C1", "", &[guarded], "( ph -> -. ch )"),
        rule("C2", "", &[guarded], "( ph -> ( ch -> ch ) )"),
        rule("X", "", &[], "( ph -> ps )"),
        rule("Y", "", &[&nots(hyps, "ch")], "( ph -> ps )"),
        theorem("t", "", &[&hyp], &t),
    )
}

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

/// B on the theorem and `depth` steps of `step` down its first hypothesis; goal 2 holds the tower.
fn tower(b: &mut Both, step: &str, depth: usize) {
    let act = apply(b, "B");
    b.taken(0, act, "B");
    let mut tip = 1u32;
    for _ in 0..depth {
        let act = apply(b, step);
        b.taken(tip, act, step);
        tip = b.trial.session().goal_count() as u32 - 1;
    }
}

/// The model's real apply of `label` on `goal`: the visits and frames it made, nothing kept.
fn model_real(b: &mut Both, goal: u32, label: &str) -> (usize, usize) {
    let id = b.mirror.db.find(label).unwrap();
    let mark = b.trial.mark();
    let _ = b.trial.apply(goal, id);
    let seen = (b.trial.work(), b.trial.frames());
    b.trial.rollback(mark);
    seen
}

/// Over states that grow, each (listed, the count the cap limits): every state is listed up to
/// one, the last listed has `cap` and the first not listed has `cap + 1`.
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
        let l = lib(&tower_src(1, 1));
        let listed = run(&l, "t", WS_BELOW, |b| {
            b.eg.rig.sp = STACK_TOP;
            tower(b, "C1", depth);
            let (_, frames) = model_real(b, 2, "X");
            let (status, k) = say(b, 2, "X");
            assert!(status == OK || status == TOO_LARGE, "{status}");
            let mut found = Found::default();
            check_goal(b, 2, &mut found, &format!("frames, depth {depth}"));
            ((status == OK).then_some(usize::from(k)), frames)
        });
        seen.push((listed.0.is_some(), listed.1));
    }
    edge(&seen, 32, "frames");
}

/// A theorem of `hc + 1` hypotheses, `hc` of 60 negations over ps and one of `e`, and an assertion
/// whose `qc` hypotheses of 60 negations over ph and one of 190 are each compared with all of them.
fn visits_src(qc: usize, hc: usize, e: usize) -> String {
    let chain = |n: usize, leaf: &str| format!("{}{leaf}", "-. ".repeat(n));
    let consts: Vec<String> = (0..hc).map(|_| chain(60, "ps")).collect();
    let mut thyps: Vec<&str> = consts.iter().map(String::as_str).collect();
    let varying = chain(e, "ps");
    thyps.push(&varying);
    let ys: Vec<String> = (0..qc).map(|_| chain(60, "ph")).collect();
    let long = chain(190, "ph");
    let mut yhyps: Vec<&str> = ys.iter().map(String::as_str).collect();
    yhyps.push(&long);
    format!(
        "{HEAD}{}{}",
        rule("Y", "", &yhyps, "ph"),
        theorem("t", "", &thyps, "ph")
    )
}

/// The visits the model and the engine count for Y on goal 0, and whether the engine lists it.
fn visits_at(e: usize) -> (usize, usize, u8) {
    let l = lib(&visits_src(3, 7, e));
    run(&l, "t", WS_BELOW, |b| {
        b.eg.rig.sp = STACK_TOP;
        let (visits, _) = model_real(b, 0, "Y");
        let (status, _) = say(b, 0, "Y");
        let z80 = usize::from(b.eg.word(k("V_VISITS")));
        let mut found = Found::default();
        check_goal(b, 0, &mut found, &format!("visits, e = {e}"));
        (visits, z80, status)
    })
}

#[test]
fn the_visits_cap_lists_a_candidate_at_2048_and_not_at_2049() {
    let (mut lo, mut hi) = (61usize, 189usize);
    assert_eq!(visits_at(lo).2, OK, "the shortest is inside the cap");
    assert_eq!(visits_at(hi).2, TOO_LARGE, "the longest is over it");
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if visits_at(mid).2 == OK {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    for e in lo - 3..=hi + 3 {
        let (model, z80, status) = visits_at(e);
        println!("e = {e}: the model counts {model}, the engine {z80}, status {status}");
        let listed = status == OK;
        assert_eq!(listed, model <= 2048, "e = {e}");
        assert_eq!(z80, model.min(2049), "e = {e}");
        if e == lo {
            assert_eq!((status, z80), (OK, 2048), "the last one listed");
        }
        if e == hi {
            assert_eq!((status, z80), (TOO_LARGE, 2049), "the first one not");
        }
    }
}

#[test]
fn an_assertion_that_does_not_fit_is_a_cap_answer_with_its_count_when_the_cap_is_met_first() {
    let l = lib(&goals_src());
    run(&l, "t", WS_BELOW, |b| {
        let m32 = apply(b, "m32");
        b.taken(0, m32, "to 33 goals");
        b.taken(1, m32, "to 65 goals");
        let m31 = apply(b, "m31");
        b.taken(2, m31, "to 96 goals");
        let n = b.mirror.number("gbad");
        let out = b.eg.try_apply(3, n);
        assert_eq!(
            (out.status(), out.de as u8),
            (CAP_GOALS, 2),
            "gbad is over the cap before it is looked at"
        );
        let _: Act = apply(b, "gbad");
    });
}
