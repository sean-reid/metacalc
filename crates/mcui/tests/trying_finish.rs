//! A saved proof whose last step leaves more unknowns than the finish may try opens without that
//! step's group and says why, where any other replay failure is damage.

mod support;

use mcedit::{Catalog, Trial};
use mcglyph::Bitmap;
use mcpack::mm::{self, Grammar};
use mcui::Key::*;
use mcui::{RestoreError, SavedProof, Ui};
use support::kit::{aply, at, forged, kept, notice, pack, says, select, try_open};
use support::{check_frame, press, ui_over};

const DAMAGED: Result<(), RestoreError> =
    Err(RestoreError::Unreadable("the saved proof is damaged"));

/// Twenty variables of `wff`, each in an axiom so the library keeps it. `ax` and `axw` have a `$d`
/// that no variable pair of a theorem without one satisfies, so the finish of two unknowns taken
/// by either tries 20, and 20 under each of those: 420, past the cap of 400. `tn` ends in an
/// apply of `axv` and `tc` in a close with its hypothesis.
fn source() -> String {
    let more: String = (0..16).map(|i| format!(" v{i}")).collect();
    let floats: String = (0..16)
        .map(|i| format!("wv{i} $f wff v{i} $.\nax{i} $a |- ( v{i} -> v{i} ) $.\n"))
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
  axw.1 $e |- ( ps -> ch ) $.
  axw.2 $e |- ( ph -> th ) $.
  axw $a |- ( ph -> ph ) $.
$}}
tn $p |- ( ph -> ph ) $= wph wph axv $.
${{
  tc.1 $e |- ( ph -> ps ) $.
  tc $p |- ( ph -> ph ) $= wph wph axv $.
$}}
"
    )
}

/// The saved form of `theorem` after `steps`, each a goal and an assertion or, for a close, a
/// hypothesis. With the finish off a step the finish would refuse is logged, as a calculator
/// that left before the finish was decided saved it.
fn saved(
    library: &[u8],
    theorem: &str,
    steps: &[(u32, &str)],
    finish: bool,
    shown: u32,
) -> SavedProof {
    let text = mcpack::library::export_accepted(library).unwrap().text;
    let db = mm::parse(text.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let crc = u32::from_le_bytes(library[4..8].try_into().unwrap());
    let mut trial =
        Trial::start(Catalog::new(&db, &grammar, crc), db.find(theorem).unwrap()).unwrap();
    trial.set_finish(finish);
    for &(goal, label) in steps {
        let id = db.find(label).unwrap();
        if db.stmt(id).kind == mm::Kind::Essential {
            trial.close(goal, id).unwrap();
        } else {
            trial.apply(goal, id).unwrap();
        }
    }
    SavedProof {
        library: 0,
        bytes: trial.save(Some(shown)),
    }
}

fn restored(library: &[u8], proof: SavedProof) -> Ui {
    let mut ui = ui_over(library.to_vec(), &[], &[]);
    assert_eq!(ui.restore_proof(proof), Ok(()));
    ui
}

#[test]
fn an_apply_whose_finish_passes_the_cap_opens_without_its_group_under_an_apply_notice() {
    let library = pack(&source());
    let proof = saved(&library, "tn", &[(0, "ax"), (1, "axv")], false, 0);
    assert_eq!(proof.steps(), Some(2));
    let mut ui = restored(&library, proof);
    support::open(&mut ui, "tn");
    let depth = ui.depth();
    ui.press_settled(F4);
    assert_eq!((notice(&ui), ui.depth()), ("Apply".into(), depth + 2));
    assert!(says(&ui.frame(), "Too many unknowns are left"));
    check_frame(&ui.frame(), "proving-cut-apply-notice");
    let want = saved(&library, "tn", &[(0, "ax")], true, 1).bytes;
    assert_eq!(kept(&ui)[0].bytes, want);

    ui.press_settled(Clear);
    assert_eq!(ui.depth(), depth + 1);
    let now = at(&ui);
    assert_eq!(
        (now.steps, now.open, now.goal, now.finished),
        (1, 1, Some(1), false)
    );
    assert_eq!(kept(&ui)[0].bytes, want);
    check_frame(&ui.frame(), "proving-cut-apply");

    let mut live = ui_over(library.clone(), &[], &[]);
    try_open(&mut live, "tn");
    aply(&mut live, "ax");
    assert!(
        ui.frame() == live.frame(),
        "the same screen as the step made by hand"
    );
    assert_eq!(kept(&live)[0].bytes, want);

    ui.press_settled(F4);
    let undone = at(&ui);
    assert_eq!((undone.steps, undone.open, undone.goal), (0, 1, Some(0)));
    assert!(
        kept(&ui).is_empty(),
        "a proof with no step left is not kept"
    );
    aply(&mut ui, "ax");
    assert_eq!(kept(&ui)[0].bytes, want);
}

#[test]
fn a_close_whose_finish_passes_the_cap_opens_without_its_group_under_a_use_notice() {
    let library = pack(&source());
    let steps = [(0, "axw"), (1, "axv"), (2, "tc.e1")];
    let proof = saved(&library, "tc", &steps, false, 0);
    assert_eq!(proof.steps(), Some(3));
    let mut ui = restored(&library, proof);
    support::open(&mut ui, "tc");
    let depth = ui.depth();
    ui.press_settled(F4);
    assert_eq!((notice(&ui), ui.depth()), ("Use".into(), depth + 2));
    assert!(says(&ui.frame(), "Too many unknowns are left"));
    check_frame(&ui.frame(), "proving-cut-use-notice");
    let want = saved(&library, "tc", &steps[..2], true, 2).bytes;
    assert_eq!(kept(&ui)[0].bytes, want);

    ui.press_settled(Clear);
    let now = at(&ui);
    assert_eq!(
        (now.steps, now.open, now.goal, now.finished),
        (2, 1, Some(2), false)
    );
    assert_eq!(kept(&ui)[0].bytes, want);
    check_frame(&ui.frame(), "proving-cut-use");

    ui.press_settled(F4);
    let undone = at(&ui);
    assert_eq!((undone.steps, undone.goal), (1, Some(1)));
}

#[test]
fn every_other_replay_failure_still_says_damaged() {
    let library = pack(&source());
    let whole = saved(&library, "tn", &[(0, "ax"), (1, "axv")], false, 0);
    let more = forged(&whole, |b| {
        b.extend([0x80, b[17], b[18]]);
        b[12] = 3;
    });
    assert_eq!(more.steps(), Some(3));
    let mut ui = ui_over(library.clone(), &[], &[]);
    assert_eq!(
        ui.restore_proof(more),
        DAMAGED,
        "the failing step is not the last"
    );

    let no_hyp = forged(&whole, |b| b[17 + 3..19 + 3].copy_from_slice(&[0, 0x40]));
    let no_goal = forged(&whole, |b| b[16 + 3] = 0x85);
    for (why, proof) in [
        ("a hypothesis the theorem lacks", no_hyp),
        ("a goal it lacks", no_goal),
    ] {
        let mut ui = ui_over(library.clone(), &[], &[]);
        assert_eq!(ui.restore_proof(proof), DAMAGED, "{why}");
    }
}

/// Presses `key` on a proof whose step is refused by the finish, and returns the screen once the notice is closed.
fn refused_by_the_finish(ui: &mut Ui, key: mcui::Key, title: &str) -> Bitmap {
    let depth = ui.depth();
    ui.press_settled(key);
    assert_eq!((notice(ui), ui.depth()), (title.into(), depth + 1));
    assert!(says(&ui.frame(), "Too many unknowns are left"));
    ui.press_settled(Clear);
    assert_eq!(ui.depth(), depth);
    ui.frame()
}

#[test]
fn an_apply_refused_by_the_finish_lands_where_undo_does() {
    let library = pack(&source());
    let mut ui = ui_over(library.clone(), &[], &[]);
    try_open(&mut ui, "tn");
    aply(&mut ui, "ax");
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "axv");
    let on = at(&ui).candidate;
    let want = {
        let mut top = ui_over(library, &[], &[]);
        try_open(&mut top, "tn");
        aply(&mut top, "ax");
        press(&mut top, &[Up; 40]);
        assert_ne!(at(&top).candidate, on, "the cursor was off the top row");
        top.frame()
    };
    let kept_before = kept(&ui);
    let frame = refused_by_the_finish(&mut ui, F1, "Apply");
    assert!(
        frame == want,
        "the Candidates view with the cursor at the top"
    );
    assert_eq!(kept(&ui), kept_before);
    assert_eq!(at(&ui).steps, 1);
}

#[test]
fn a_use_refused_by_the_finish_lands_on_the_candidates_view_with_the_cursor_at_the_top() {
    let library = pack(&source());
    let mut ui = ui_over(library.clone(), &[], &[]);
    try_open(&mut ui, "tc");
    aply(&mut ui, "axw");
    aply(&mut ui, "axv");
    let want = {
        let mut top = ui_over(library, &[], &[]);
        try_open(&mut top, "tc");
        aply(&mut top, "axw");
        aply(&mut top, "axv");
        top.frame()
    };
    ui.press_settled(F2);
    assert_eq!(at(&ui).view, mcui::View::Hyps);
    let kept_before = kept(&ui);
    assert_eq!(at(&ui).steps, 2);
    let frame = refused_by_the_finish(&mut ui, F1, "Use");
    assert_eq!(at(&ui).view, mcui::View::Candidates);
    assert_eq!(kept(&ui), kept_before, "the kept proof is as it was");
    assert_eq!(at(&ui).steps, 2, "the steps are the two before the Use");
    assert!(
        frame == want,
        "the screen after the step before, as Undo shows it"
    );
}
