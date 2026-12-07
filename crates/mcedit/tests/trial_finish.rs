mod support;

use mcedit::oracle::verify_spliced;
use mcedit::{Catalog, Counts, Error, Finish, MAX_ASSIGNS, Trial};
use std::rc::Rc;
use support::{catalog, forge, id, snapshot, start};

/// Variables of `wff` and the three theorems the finish is tried on. `ax` has two essential
/// variables joined by a distinct pair, and `axv` closes its hypothesis leaving two unknowns.
fn src(extra: usize) -> String {
    let more: String = (0..extra).map(|i| format!(" v{i}")).collect();
    let floats: String = (0..extra)
        .map(|i| format!("wv{i} $f wff v{i} $.\n"))
        .collect();
    format!(
        "
$c ( ) -> wff |- $.
$v ph ps ch th{more} $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
{floats}wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${{
  $d ps ch $.
  ax.1 $e |- ( ps -> ch ) $.
  ax $a |- ( ph -> ph ) $.
$}}
${{
  $d ps ch $.
  t $p |- ( ph -> ph ) $= wph wps wch wps wch axv ax $.
$}}
tn $p |- ( ph -> ph ) $= wph wps wch wps wch axv ax $.
${{
  cut.1 $e |- ( ph -> ps ) $.
  cut $a |- ( ph -> ch ) $.
$}}
to $p |- ( th -> th ) $= wth wth wth wth wth axv cut $.
"
    )
}

/// What each unknown of the session stands for, in id order.
fn assignments(t: &Trial) -> Vec<String> {
    let s = t.session();
    (0..s.store().meta_count() as u32)
        .map(|m| {
            let term = s.store().meta_term(m).unwrap();
            s.show(term).unwrap_or_else(|| "?".into())
        })
        .collect()
}

/// `theorem` after `first` is applied to its goal, one step short of the one that finishes.
fn before_the_finish<'a>(
    cat: &std::rc::Rc<mcedit::Catalog<'a>>,
    theorem: &str,
    first: &str,
) -> Trial<'a> {
    let mut t = start(cat, theorem);
    t.apply(0, id(cat, first)).unwrap();
    t
}

const BACKED_UP: Finish = Finish {
    assigns: 9,
    backups: 1,
};

/// `t` finished: the first unknown's first variable leaves the second none.
fn finished_t(cat: &Rc<Catalog<'static>>) -> Trial<'static> {
    let mut t = before_the_finish(cat, "t", "ax");
    t.apply(1, id(cat, "axv")).unwrap();
    t
}

#[test]
fn an_unknown_none_fits_takes_the_earlier_one_back_and_the_next_choice_finishes() {
    let source = src(0);
    let cat = catalog(&source);
    let t = finished_t(&cat);
    // ph for the first, then ph, ps, ch, th refused for the second; back up; ps, then ph, ps, ch
    assert_eq!(t.finish(), BACKED_UP);
    assert_eq!(assignments(&t), ["ph", "ps", "ch", "ps", "ch"]);
    assert_eq!(t.session().store().unbound().count(), 0);
    assert!(t.finished());
    assert_eq!(
        t.counts(),
        Counts {
            goals: 2,
            unknowns: 5,
            heap: 18,
            conditions: 1
        }
    );
    let done = t.export().unwrap();
    assert_eq!(done.added_dv, []);
    assert_eq!(verify_spliced(&source, cat.db, &done), Ok(()));
}

#[test]
fn where_the_first_choices_fit_the_finish_makes_no_back_up() {
    let cat = catalog(&src(0));
    let mut t = before_the_finish(&cat, "to", "cut");
    t.apply(1, id(&cat, "axv")).unwrap();
    assert_eq!(
        t.finish(),
        Finish {
            assigns: 1,
            backups: 0
        }
    );
    assert!(t.finished());
}

#[test]
fn the_theorems_own_variable_is_tried_before_the_others() {
    let cat = catalog(&src(0));
    let mut t = before_the_finish(&cat, "to", "cut");
    t.apply(1, id(&cat, "axv")).unwrap();
    // th is declared last; ph, ps and ch would fit as well
    assert_eq!(assignments(&t), ["th", "th", "th", "th", "th"]);
}

#[test]
fn a_search_with_no_assignment_ends_with_the_unknowns_unbound() {
    let cat = catalog(&src(0));
    let mut t = before_the_finish(&cat, "tn", "ax");
    t.apply(1, id(&cat, "axv")).unwrap();
    // each of the four variables for the first, and the four for the second refused under it
    assert_eq!(
        t.finish(),
        Finish {
            assigns: 20,
            backups: 4
        }
    );
    assert_eq!(t.session().store().unbound().collect::<Vec<_>>(), [3, 4]);
    assert!(!t.finished());
    assert_eq!(t.save(None)[11], 0xff);
    assert_eq!(t.log().len(), 2);
    assert!(t.export().is_err());
}

#[test]
fn a_search_needing_exactly_the_cap_finishes_and_one_more_is_refused() {
    let cat = catalog(&src(0));
    for (cap, tried) in [(9, Some(BACKED_UP)), (8, None)] {
        let mut t = before_the_finish(&cat, "t", "ax");
        t.set_finish_cap(cap);
        let kept = snapshot(&t);
        let done = t.apply(1, id(&cat, "axv"));
        match tried {
            Some(finish) => {
                assert_eq!(done, Ok(2..2));
                assert_eq!(t.finish(), finish);
            }
            None => {
                assert_eq!(done, Err(Error::Search));
                assert_eq!(snapshot(&t), kept);
                assert_eq!(t.finish(), Finish::default());
                assert_eq!(t.log().len(), 1);
                assert_eq!(t.session().store().unbound().count(), 2);
                t.set_finish_cap(9);
                t.apply(1, id(&cat, "axv")).unwrap();
                assert_eq!(t.finish(), BACKED_UP);
            }
        }
    }
    for (cap, refused) in [(20, false), (19, true)] {
        let mut t = before_the_finish(&cat, "tn", "ax");
        t.set_finish_cap(cap);
        let done = t.apply(1, id(&cat, "axv"));
        assert_eq!(done == Err(Error::Search), refused, "cap {cap}");
    }
}

#[test]
fn the_cap_is_400_assigns_and_undo_and_group_keep_to_it() {
    assert_eq!(MAX_ASSIGNS, 400);
    // 19 variables of wff: the first unknown's 19 choices each leave 19 for the second
    for (extra, refused) in [(15, false), (16, true)] {
        let cat = catalog(&src(extra));
        let mut t = before_the_finish(&cat, "tn", "ax");
        let done = t.apply(1, id(&cat, "axv"));
        assert_eq!(done == Err(Error::Search), refused, "{extra}");
        if !refused {
            assert_eq!(
                t.finish(),
                Finish {
                    assigns: 380,
                    backups: 19
                }
            );
        }
    }
    let cat = catalog(&src(0));
    let mut t = before_the_finish(&cat, "t", "ax");
    t.set_finish_cap(8);
    t.undo().unwrap();
    let step = mcedit::Step {
        goal: 1,
        act: mcedit::Act::Apply(id(&cat, "axv")),
    };
    t.apply(0, id(&cat, "ax")).unwrap();
    assert_eq!(t.group(&[step]), Err(Error::Search));
}

#[test]
fn saved_bytes_replay_the_same_assignments_and_undo_takes_them_away() {
    let cat = catalog(&src(0));
    let mut t = before_the_finish(&cat, "t", "ax");
    let before = snapshot(&t);
    t.apply(1, id(&cat, "axv")).unwrap();
    let bytes = t.save(None);
    assert_eq!(bytes.len(), 16 + 2 * 3);
    let (opened, _) = Trial::open(cat.clone(), &bytes).unwrap();
    assert_eq!(assignments(&opened), ["ph", "ps", "ch", "ps", "ch"]);
    assert_eq!(opened.finish(), BACKED_UP);
    assert_eq!(snapshot(&opened), snapshot(&t));
    assert_eq!(t.undo(), Ok(1));
    assert_eq!(t.session().store().unbound().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(t.finish(), Finish::default());
    assert_eq!(snapshot(&t), before);
}

#[test]
fn a_step_can_stop_before_its_finish_and_leaves_the_unknowns_it_would_bind() {
    let source = src(0);
    let cat = catalog(&source);
    let mut t = before_the_finish(&cat, "t", "ax");
    t.set_finish(false);
    t.apply(1, id(&cat, "axv")).unwrap();
    assert_eq!(t.finish(), Finish::default());
    assert_eq!(t.session().store().unbound().count(), 2);
    assert!(!t.finished());
    assert_eq!(finished_t(&cat).session().store().unbound().count(), 0);
}

#[test]
fn the_last_group_is_cut_off_the_saved_bytes_and_the_goal_it_began_on_comes_back() {
    let cat = catalog(&src(0));
    let t = finished_t(&cat);
    let bytes = t.save(None);
    assert_eq!(bytes[11], 0xfe);
    let cut = Trial::saved_cut(&bytes).unwrap();
    let kept = before_the_finish(&cat, "t", "ax");
    assert_eq!(cut.bytes, kept.save(None));
    assert_eq!(cut.bytes[11], 0xff);
    assert_eq!((cut.goal, cut.close), (1, false));
    let (opened, _) = Trial::open(cat.clone(), &cut.bytes).unwrap();
    assert_eq!(snapshot(&opened), snapshot(&kept));
}

#[test]
fn a_cut_names_a_close_by_its_last_step_and_refuses_bytes_with_no_group() {
    let cat = catalog(&src(0));
    let bytes = forge(&cat, "t", &[(0x80, 0x4000)]);
    let cut = Trial::saved_cut(&bytes).unwrap();
    assert_eq!((cut.bytes.len(), cut.goal, cut.close), (16, 0, true));
    let mut nothing = bytes.clone();
    nothing[12] = 0;
    assert_eq!(Trial::saved_cut(&nothing), None);
    assert_eq!(Trial::saved_cut(&bytes[..bytes.len() - 1]), None);
    assert_eq!(Trial::saved_cut(&bytes[..15]), None);
    let mut unmarked = bytes.clone();
    unmarked[16] = 0;
    assert_eq!(Trial::saved_cut(&unmarked), None);
}
