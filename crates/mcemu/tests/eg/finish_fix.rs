use crate::finish::resolve_unknown;
use crate::finish_case::{Shape, kept};
use crate::finish_fx::*;
use crate::finish_probe::done_when_reached;
use crate::model_state::same_session;
use crate::rig::*;
use crate::state::State;
use mcedit::{Error, Finish, Trial};

pub const STEPS: [(u32, &str); 2] = [(0, "ax"), (1, "axv")];

/// The unknowns' terms, in id order, as the Z80's eg_resolve gives them.
pub fn unknowns(eg: &mut Eg, count: usize) -> Vec<Vec<u8>> {
    (0..count).map(|m| resolve_unknown(eg, m as u8)).collect()
}

/// A variable's name as the engine encodes a leaf, or `?n` for the unbound unknown n.
pub fn leaf(f: &Fx, name: &str) -> Vec<u8> {
    if let Some(id) = name.strip_prefix('?') {
        return vec![0xFF, id.parse().unwrap()];
    }
    let at = f.mirror.variables.iter().position(|v| v == name).unwrap();
    vec![0x80 + at as u8]
}

/// The three fixtures of the model's own test, finished by the Z80 at both budgets: the numbers
/// are the ones crates/mcedit's trial_finish pins.
#[test]
fn the_three_fixtures_finish_as_the_model_pins_them() {
    let f = fx(&src(0));
    both_interrupt_states(|| fixtures_finish(&f));
}

/// A fixture's steps, what the model's finish makes of them and the unknowns' terms after it.
struct Pin {
    theorem: &'static str,
    steps: [(u32, &'static str); 2],
    assigns: usize,
    backups: usize,
    left: usize,
    terms: &'static [&'static str],
}

fn fixtures_finish(f: &Fx) {
    assert_eq!(f.mirror.variables[..4], ["ph", "ps", "ch", "th"]);
    let pin = |theorem, steps, (assigns, backups), left, terms| Pin {
        theorem,
        steps,
        assigns,
        backups,
        left,
        terms,
    };
    let cases = [
        pin("t", STEPS, (9, 1), 0, &["ph", "ps", "ch", "ps", "ch"][..]),
        pin("tn", STEPS, (20, 4), 2, &["ph", "?3", "?4", "?3", "?4"][..]),
        pin("to", [(0, "cut"), (1, "axv")], (1, 0), 0, &["th"; 5][..]),
    ];
    for Pin {
        theorem,
        steps,
        assigns,
        backups,
        left,
        terms,
    } in cases
    {
        for budget in [128, 1] {
            let mut case = f.ended(f.eg(WS_ABOVE), theorem, &steps);
            let label = format!("{theorem} at {budget}");
            assert_eq!(
                (case.model.assigns, case.model.backups),
                (assigns, backups),
                "{label}: the model's search"
            );
            assert_eq!(
                case.opened.finished(),
                left == 0,
                "{label}: the model's verdict"
            );
            let done = case.run(&f.mirror, budget);
            assert_eq!(
                (done.assigns, done.backups, done.left, done.verdict),
                (assigns, backups, left, u8::from(left == 0)),
                "{label}"
            );
            let want: Vec<Vec<u8>> = terms.iter().map(|t| leaf(f, t)).collect();
            let eg = &mut case.eg;
            assert_eq!(unknowns(eg, 5), want, "{label}: the unknowns' terms");
            assert_eq!(
                (eg.var("V_FIN"), eg.var("V_FSTATE")),
                (u8::from(left == 0), 0),
                "{label}"
            );
            let done_bits = eg.bytes(k("EG_DONE"), k("EG_DONE_SIZE"));
            if left == 0 {
                assert_eq!(
                    done_bits,
                    vec![0; done_bits.len()],
                    "{label}: the recheck emptied EG_DONE"
                );
            } else {
                assert_eq!(
                    done_bits.last(),
                    Some(&0x80),
                    "{label}: no recheck ran, the mark stays"
                );
            }
        }
    }
}

/// `theorem` with the cap of assigns at `cap` in the image (or the engine's own 400 when `cap`
/// is None): the model's answer and the engine's, on a session that is a step short of its finish.
fn capped(
    f: &Fx,
    theorem: &str,
    steps: [(u32, &str); 2],
    cap: Option<u16>,
) -> (Result<Finish, Error>, u8, u16) {
    let mut eg = f.eg(WS_ABOVE);
    if let Some(cap) = cap {
        patch_cap(&mut eg, cap);
    }
    let mut both = f.both(eg, theorem, &steps[..1]);
    let model = {
        let mut trial =
            Trial::start(f.mirror.catalog.clone(), f.db.find(theorem).unwrap()).unwrap();
        if let Some(cap) = cap {
            trial.set_finish_cap(usize::from(cap));
        }
        trial
            .apply(steps[0].0, f.db.find(steps[0].1).unwrap())
            .unwrap();
        trial
    };
    let before_step = (
        State::read(&mut both.eg).session(),
        both.eg.log_bytes(LOG_AT),
    );
    assert_eq!(both.eg.save().status(), OK);
    both.trial.set_finish(false);
    let last = f.db.find(steps[1].1).unwrap();
    let (status, error) = both.step(steps[1].0, mcedit::Act::Apply(last));
    assert_eq!((status, error), (OK, None));
    seed_done(&mut both.eg);
    let before = both.eg.workspace();
    let unbound = usize::from(both.eg.unbound().1.bc >> 8);
    let mut model_after = model;
    let applied = model_after.apply(steps[1].0, last);
    let (out, _) = finish_end(&mut both.eg, 128);
    let after = both.eg.workspace();
    let assigns = both.eg.word(k("V_FASSIGN"));
    match applied {
        Ok(_) => {
            assert_eq!(out.status(), OK, "{theorem}: the model finishes");
            let left = usize::from(out.bc >> 8);
            assert_eq!(left, model_after.session().store().unbound().count());
            let shape = Shape {
                unbound,
                left,
                leaves: true,
                rechecked: left == 0,
            };
            kept(theorem, &before, &after, shape);
            (Ok(model_after.finish()), OK, assigns)
        }
        Err(error) => {
            assert_eq!(
                out.status(),
                SEARCH,
                "{theorem}: the model refuses with {error:?}"
            );
            let shape = Shape {
                unbound,
                left: unbound,
                leaves: true,
                rechecked: false,
            };
            kept(theorem, &before, &after, shape);
            assert_eq!(
                (out.bc, both.eg.var("V_FSTATE"), both.eg.var("V_FACT")),
                (out.bc, 0, 0)
            );
            let restored = both.eg.restore(LOG_AT);
            assert_eq!(
                (restored.status(), restored.de),
                (OK, 1),
                "{theorem}: eg_restore"
            );
            assert_eq!(
                State::read(&mut both.eg).session(),
                before_step.0,
                "{theorem}: the session as before the step"
            );
            let log = both.eg.log_bytes(LOG_AT);
            assert_eq!(
                (&log[..11], &log[12..14], &log[16..]),
                (
                    &before_step.1[..11],
                    &before_step.1[12..14],
                    &before_step.1[16..]
                ),
                "{theorem}: the log's steps as before the step"
            );
            same_session(&State::read(&mut both.eg), &model_after, &f.mirror, theorem);
            (Err(error), restored.status(), assigns)
        }
    }
}

/// The cap, in the image: 9 assigns finish `t` and 8 refuse it, 20 finish `tn` and 19 refuse it,
/// the engine's own 400 finishes 19 variables at 380 assigns and refuses 20 variables.
#[test]
fn the_cap_of_assigns_accepts_the_search_that_needs_it_and_refuses_one_more() {
    let backed = Finish {
        assigns: 9,
        backups: 1,
    };
    let cases = [
        ("t", 0, Some(9), Ok(backed), 9),
        ("t", 0, Some(8), Err(Error::Search), 8),
        (
            "tn",
            0,
            Some(20),
            Ok(Finish {
                assigns: 20,
                backups: 4,
            }),
            20,
        ),
        ("tn", 0, Some(19), Err(Error::Search), 19),
        (
            "tn",
            15,
            None,
            Ok(Finish {
                assigns: 380,
                backups: 19,
            }),
            380,
        ),
        ("tn", 16, None, Err(Error::Search), 400),
    ];
    for (theorem, extra, cap, model, assigns) in cases {
        let (got, status, counted) = capped(&fx(&src(extra)), theorem, STEPS, cap);
        assert_eq!(
            got, model,
            "{theorem} with {extra} more variables, cap {cap:?}"
        );
        assert_eq!(status, OK);
        assert_eq!(
            counted, assigns,
            "{theorem}, cap {cap:?}: the assigns made when it ended"
        );
    }
}

/// The marks at a refusal: `tm` needs 14 assigns, and at 13 the finish has marked the condition its
/// last assign made ground when the cap refuses it. EG_DONE must be what it was, and was not
/// when the refusal came.
#[test]
fn a_refusal_by_the_cap_takes_back_the_marks_its_assigns_made() {
    let f = fx(MARKS);
    let steps = [(0, "mk"), (1, "axv")];
    let (got, status, counted) = capped(&f, "tm", steps, Some(13));
    assert_eq!((got, status, counted), (Err(Error::Search), OK, 13));
    let mut case = f.ended(f.eg(WS_ABOVE), "tm", &steps);
    case.restore();
    patch_cap(&mut case.eg, 13);
    let at_start = case.eg.bytes(k("EG_DONE"), k("EG_DONE_SIZE"));
    let marks = done_when_reached(&mut case.eg, 128, "FIN_REFUSE").expect("the cap refuses");
    assert!(
        marks != at_start,
        "the refusal comes with a mark made: {marks:?}"
    );
    assert_eq!(marks[..3], [1, 0, 0], "the mark of the condition (ph, u)");
}

/// `t` takes the dummy pair `ps ch` from the theorem's second list: its first list is empty, so
/// with the second list left out no variable is declared and the unknowns stay unbound.
#[test]
fn a_finish_that_needs_a_dummy_pair_reads_the_second_list() {
    let f = fx(&src(0));
    let mut case = f.ended(f.eg(WS_ABOVE), "t", &STEPS);
    let done = case.run(&f.mirror, 128);
    assert_eq!((done.assigns, done.backups, done.left), (9, 1, 0));
    let eg = &mut case.eg;
    assert_eq!(
        (eg.var("V_NPAIR"), eg.var("V_FDUM")),
        (0, 1),
        "no pair of the first list, one of the second"
    );
    let pair = eg.bytes(k("EG_RANK"), 2);
    let (ps, ch) = (leaf(&f, "ps")[0] - 0x80, leaf(&f, "ch")[0] - 0x80);
    assert_eq!(
        pair,
        [ps, ch],
        "the second list holds ps and ch, the lower first"
    );
    assert_eq!(unknowns(eg, 5)[1..3], [leaf(&f, "ps"), leaf(&f, "ch")]);
}

/// A finish whose first unknown takes `ps`, which marks the condition it makes ground, and then
/// finds no variable for the second: the back-up must take the mark away. `mk` has the
/// conditions (ph, u), (u, w) and (ph, w) for its two unknowns, and `tm` declares the pairs
/// (ph, ps), (ph, th), (ph, et) and (th, et), all with a dummy variable.
pub const MARKS: &str = "
$c ( ) -> wff |- $.
$v ph ps ch th et $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
wet $f wff et $.
wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${
  $d ph ps $.
  $d ps ch $.
  $d ph ch $.
  mk.1 $e |- ( ps -> ch ) $.
  mk $a |- ( ph -> ph ) $.
$}
${
  $d ph ps $.
  $d ph th $.
  $d ph et $.
  $d th et $.
  tm $p |- ( ph -> ph ) $= wph wps wth wi wet wet wi wps wth wi wet wet wi axv mk $.
$}
";

/// The model's finish of `tm` takes 14 assigns and one back-up and ends finished: the first
/// unknown goes ph (shares a variable), ps (fits and marks the condition (ph, u)), the second
/// finds none of ph, ps, ch, th, et (five assigns), the back-up empties the mark, the first goes
/// ch (not declared with ph, refused) and th (fits), and the second takes et.
#[test]
fn a_back_up_takes_back_the_mark_of_the_assign_it_undoes() {
    let f = fx(MARKS);
    for budget in [128, 1] {
        let mut case = f.ended(f.eg(WS_ABOVE), "tm", &[(0, "mk"), (1, "axv")]);
        assert_eq!(
            (case.model.assigns, case.model.backups),
            (14, 1),
            "the model's finish"
        );
        let done = case.run(&f.mirror, budget);
        assert_eq!(
            (done.assigns, done.backups, done.left, done.verdict),
            (14, 1, 0, 1)
        );
        let eg = &mut case.eg;
        assert_eq!((eg.var("V_NPAIR"), eg.var("V_FDUM")), (0, 4));
        let terms = unknowns(eg, 5);
        assert_eq!(
            terms[1..3],
            [leaf(&f, "th"), leaf(&f, "et")],
            "the unknowns' terms"
        );
    }
}

/// A finished `t` whose two unknowns are then both set to `ph`, the distinct pair they stand
/// for broken. The model cannot reach such a session, so the values are stated: the recheck of
/// a second finish empties EG_DONE before it looks, finds the pair broken whatever the mark
/// says, and answers no unknown left and verdict 0, where the untouched session answers 1.
#[test]
fn the_recheck_trusts_no_mark_and_answers_verdict_zero_for_a_broken_rule() {
    let f = fx(&src(0));
    let ph = leaf(&f, "ph");
    for budget in [128, 1] {
        for (broken, marked) in [(false, false), (false, true), (true, false), (true, true)] {
            let ctx = format!("broken {broken}, marked {marked}, budget {budget}");
            let mut case = f.ended(f.eg(WS_ABOVE), "t", &STEPS);
            case.run(&f.mirror, 128);
            let eg = &mut case.eg;
            if broken {
                for id in [1, 2] {
                    let at = eg.base + (k("EG_UNK") + 3 * id) as u16;
                    eg.rig.poke(at, &(k("EG_LENS") as u16).to_le_bytes());
                }
            }
            eg.rig
                .poke(eg.base + k("EG_DONE") as u16, &[u8::from(marked)]);
            let st = State::read(eg);
            assert_eq!(st.condition_done(0), marked, "{ctx}: the mark");
            let (a, b) = st.condition(0);
            let (mut left, mut right) = (Vec::new(), Vec::new());
            st.resolve(st.unknown(usize::from(a)).0, &mut left);
            st.resolve(st.unknown(usize::from(b)).0, &mut right);
            assert_eq!(
                left == right,
                broken,
                "{ctx}: both sides of the pair are one variable"
            );
            if broken {
                assert_eq!((left, right), (ph.clone(), ph.clone()), "{ctx}");
            }
            let (out, calls) = finish_end(eg, budget);
            assert_eq!(out.status(), OK, "{ctx}");
            assert_eq!(
                (out.bc >> 8, out.bc as u8, eg.var("V_FIN")),
                (0, u8::from(!broken), u8::from(!broken)),
                "{ctx}: no unknown left, and the verdict"
            );
            assert_eq!(
                (eg.word(k("V_FASSIGN")), eg.word(k("V_FBACK"))),
                (0, 0),
                "{ctx}: nothing was assigned"
            );
            assert_eq!(
                eg.bytes(k("EG_DONE"), k("EG_DONE_SIZE")),
                vec![0; k("EG_DONE_SIZE")],
                "{ctx}: the recheck emptied EG_DONE and marked nothing it did not find held"
            );
            assert!(calls >= 1);
        }
    }
}

/// A first call with 0 in A and no finish in progress starts one, and a budget of 0 is a budget of 1:
/// the same calls and the same session as the ones that say so.
#[test]
fn a_zero_in_a_with_no_finish_starts_one_and_a_budget_of_zero_is_one() {
    let f = fx(&src(0));
    let mut case = f.ended(f.eg(WS_ABOVE), "t", &STEPS);
    let wide = case.run(&f.mirror, 128);
    let one = case.run(&f.mirror, 1);
    assert!(one.run.calls > wide.run.calls);
    for (first, budget, calls) in [
        (0, 128, wide.run.calls),
        (0, 1, one.run.calls),
        (1, 0, one.run.calls),
        (0, 0, one.run.calls),
    ] {
        case.restore();
        let eg = &mut case.eg;
        let (out, made) = finish_from(eg, first, budget);
        let ctx = format!("A = {first}, budget {budget}");
        assert_eq!((out.status(), out.bc), (OK, 1), "{ctx}");
        assert_eq!(made, calls, "{ctx}: the calls");
        assert_eq!(
            (eg.word(k("V_FASSIGN")), eg.word(k("V_FBACK"))),
            (9, 1),
            "{ctx}"
        );
        assert_eq!(
            unknowns(eg, 5)[1..3],
            [leaf(&f, "ps"), leaf(&f, "ch")],
            "{ctx}"
        );
    }
}
