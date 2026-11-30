//! Screen 5: proving a theorem backwards, driven by keys only, against the real editor.

mod support;

use mcedit::oracle::verify_spliced;
use mcedit::{Catalog, Trial};
use mcpack::library;
use mcpack::mm::{self, Grammar};
use mcui::Key::{self, *};
use mcui::{SavedProof, State, Ui, View};
use support::{bare_bytes, check_frame, index_of, open, press, proving_bytes, ui_over};

/// The checksum in a library's header.
fn library_crc(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[4..8].try_into().unwrap())
}

fn check(ui: &Ui, name: &str) {
    check_frame(&ui.frame(), name);
}

struct Where {
    open: usize,
    finished: bool,
    view: View,
    steps: usize,
    candidate: Option<String>,
    goal: Option<u32>,
}

fn at(ui: &Ui) -> Where {
    match ui.state() {
        State::Proving {
            open,
            finished,
            view,
            steps,
            candidate,
            goal,
            ..
        } => Where {
            open,
            finished,
            view,
            steps,
            candidate,
            goal,
        },
        other => panic!("not the proving screen: {other:?}"),
    }
}

fn replayed(ui: &Ui) -> usize {
    match ui.state() {
        State::Proving { replayed, .. } => replayed,
        other => panic!("not the proving screen: {other:?}"),
    }
}

fn undone(ui: &Ui) -> usize {
    match ui.state() {
        State::Proving { undone, .. } => undone,
        other => panic!("not the proving screen: {other:?}"),
    }
}

fn notice(ui: &Ui) -> String {
    match ui.state() {
        State::Notice { title } => title,
        other => panic!("not a notice: {other:?}"),
    }
}

/// Opens theorem `label` of `bytes` and presses Try.
fn prove(bytes: &[u8], label: &str) -> Ui {
    let mut ui = ui_over(bytes.to_vec(), &[], &[]);
    open(&mut ui, label);
    ui.press_settled(F4);
    ui
}

/// Moves the highlight to candidate `label`.
fn select(ui: &mut Ui, label: &str) {
    for _ in 0..300 {
        if at(ui).candidate.as_deref() == Some(label) {
            return;
        }
        ui.press_settled(Down);
    }
    panic!("no candidate {label}");
}

/// A proof in progress. After every operation, while the candidates are showing and their
/// highlight is on the first row, a second interface over the same library, given only the saved
/// form, must open on the same frame. A restore reproduces the proof and the goal on screen; the
/// cursor and scroll of a list are not saved and start from the top.
struct Prover {
    ui: Ui,
    bytes: Vec<u8>,
    label: String,
    rounds: usize,
}

impl Prover {
    fn new(bytes: Vec<u8>, label: &str) -> Prover {
        Prover {
            ui: prove(&bytes, label),
            bytes,
            label: label.into(),
            rounds: 0,
        }
    }

    fn find_saved(&self) -> Option<SavedProof> {
        let theorem = index_of(&self.bytes, &self.label);
        self.ui
            .saved_proofs()
            .find(|p| p.theorem() == Some(theorem))
            .cloned()
    }

    fn saved(&self) -> SavedProof {
        self.find_saved().expect("the proof is saved")
    }

    fn round_trip(&mut self) {
        let saved = self.find_saved();
        let mut fresh = ui_over(self.bytes.clone(), &[], &[]);
        if let Some(saved) = &saved {
            fresh
                .restore_proof(saved.clone())
                .expect("the form restores");
        }
        open(&mut fresh, &self.label);
        fresh.press(F4);
        assert!(
            fresh.frame() == self.ui.frame(),
            "{} after {:?}\n{}\n{}",
            self.label,
            saved.as_ref().map(|s| s.steps()),
            self.ui.frame(),
            fresh.frame()
        );
        assert_eq!(fresh.saved_proofs().next(), saved.as_ref());
        self.rounds += 1;
    }

    /// Presses `keys`, and when the screen is back on its candidates checks the round trip.
    fn keys(&mut self, keys: &[Key]) {
        press(&mut self.ui, keys);
        if at(&self.ui).view == View::Candidates {
            self.round_trip();
        }
    }

    fn aply(&mut self, label: &str) {
        select(&mut self.ui, label);
        self.keys(&[F1]);
    }

    /// Closes the goal by hypothesis `n`, counting from one.
    fn hyp(&mut self, n: usize) {
        press(&mut self.ui, &[F2]);
        press(&mut self.ui, &vec![Down; n - 1]);
        self.keys(&[F1]);
    }

    /// Jumps to row `row` of the outline.
    fn tree(&mut self, row: usize) {
        press(&mut self.ui, &[F5]);
        press(&mut self.ui, &vec![Down; row]);
        self.keys(&[Enter]);
    }

    fn finished(&self) {
        let now = at(&self.ui);
        assert!(now.finished, "{} is not finished", self.label);
        assert_eq!(now.open, 0);
        assert_eq!(now.goal, None);
        self.verify();
    }

    /// The exported proof, spliced in place of the original, passes the reference verifier.
    fn verify(&self) {
        let text = library::export(&self.bytes).expect("the library exports");
        let db = mm::parse(text.clone().into_bytes()).expect("the export parses");
        let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("the grammar builds");
        let catalog = Catalog::new(&db, &grammar, library_crc(&self.bytes));
        let (trial, _) = Trial::open(catalog, &self.saved().bytes).expect("the saved form opens");
        let finished = trial.export().expect("the session exports");
        assert_eq!(finished.theorem, db.find(&self.label).unwrap());
        assert_eq!(
            verify_spliced(&text, &db, &finished),
            Ok(()),
            "{}",
            self.label
        );
    }
}

#[test]
fn try_opens_the_proving_screen_from_the_list_and_the_theorem() {
    let bytes = proving_bytes();
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    press(&mut ui, &[Enter, F2]);
    support::typed(&mut ui, "a1i");
    ui.press_settled(F4);
    assert!(matches!(ui.state(), State::Proving { ref label, .. } if label == "a1i"));
    assert_eq!(ui.depth(), 3);
    ui.press_settled(Clear);
    ui.press_settled(Enter);
    assert!(matches!(ui.state(), State::Theorem { .. }));
    ui.press_settled(F4);
    assert!(matches!(ui.state(), State::Proving { ref label, .. } if label == "a1i"));
    assert_eq!(ui.depth(), 4);
}

#[test]
fn an_axiom_and_a_syntax_theorem_cannot_be_proved() {
    let mut ui = ui_over(proving_bytes(), &[], &[]);
    open(&mut ui, "ax-1");
    ui.press_settled(F4);
    assert_eq!(notice(&ui), "Prove");
    check(&ui, "proving-notice-axiom");
    home(&mut ui);
    open(&mut ui, "wtwice");
    ui.press_settled(F4);
    assert_eq!(notice(&ui), "Prove");
    check(&ui, "proving-notice-syntax");
}

/// A theorem that negates `ph` 130 times, one level past the depth the editor accepts.
fn deep_bytes() -> Vec<u8> {
    let statement = format!("{}ph", "-. ".repeat(130));
    let proof = format!("wph {}axn", "wn ".repeat(129));
    let src = format!(
        "$c -. wff |- $. $v ph $. wph $f wff ph $. wn $a wff -. ph $. axn $a |- -. ph $.
         deep $p |- {statement} $= {proof} $."
    );
    let bytes = support::pack_all(&support::db(&src)).expect("the deep library packs");
    library::check(&bytes).expect("the kernel accepts the deep library");
    bytes
}

#[test]
fn a_theorem_whose_statement_is_past_the_term_bound_says_so() {
    let mut ui = ui_over(deep_bytes(), &[], &[]);
    open(&mut ui, "deep");
    ui.press_settled(F4);
    assert_eq!(notice(&ui), "Prove");
    check(&ui, "proving-notice-too-large");
}

#[test]
fn proving_a1i_with_aply_and_hyp() {
    let mut p = Prover::new(proving_bytes(), "a1i");
    check(&p.ui, "proving-root");
    assert_eq!(at(&p.ui).open, 1);
    assert_eq!(at(&p.ui).candidate.as_deref(), Some("ax-mp"));
    p.aply("ax-mp");
    check(&p.ui, "proving-after-apply");
    assert_eq!(at(&p.ui).open, 2);
    assert_eq!(at(&p.ui).candidate.as_deref(), Some("ax-1"));
    p.aply("ax-1");
    assert_eq!(at(&p.ui).open, 1);
    press(&mut p.ui, &[F2]);
    assert_eq!(at(&p.ui).view, View::Hyps);
    check(&p.ui, "proving-hyps");
    p.keys(&[F1]);
    check(&p.ui, "proving-finished");
    p.finished();
    assert!(p.rounds >= 3);
}

#[test]
fn proving_mpd_with_the_tree_and_undo() {
    let mut p = Prover::new(proving_bytes(), "mpd");
    p.aply("ax-mp");
    assert_eq!(at(&p.ui).open, 2);
    p.aply("a2i");
    assert_eq!(at(&p.ui).open, 2);
    p.keys(&[F5]);
    assert_eq!(at(&p.ui).view, View::Tree);
    check(&p.ui, "proving-tree");
    p.keys(&[Clear]);
    p.hyp(2);
    assert_eq!(at(&p.ui).open, 1);
    p.keys(&[F4]);
    assert_eq!(at(&p.ui).open, 2);
    p.hyp(2);
    p.hyp(1);
    p.finished();
    p.keys(&[F4]);
    assert!(!at(&p.ui).finished);
    assert_eq!(at(&p.ui).open, 1);
    p.hyp(1);
    p.finished();
}

#[test]
fn the_tree_jumps_to_an_open_goal_that_is_not_next() {
    let mut p = Prover::new(proving_bytes(), "syl");
    p.aply("mpd");
    assert_eq!(at(&p.ui).open, 2);
    let first = at(&p.ui).goal;
    p.tree(2);
    assert_ne!(at(&p.ui).goal, first);
    assert_eq!(at(&p.ui).view, View::Candidates);
    check(&p.ui, "proving-after-jump");
    p.aply("a1i");
    p.hyp(2);
    assert_eq!(at(&p.ui).open, 1);
    p.hyp(1);
    p.finished();
}

#[test]
fn auto_proves_a_goal_that_one_assertion_settles() {
    let mut p = Prover::new(proving_bytes(), "alid");
    p.keys(&[F3]);
    p.finished();
    p.keys(&[F4]);
    assert_eq!(at(&p.ui).open, 1);
    p.keys(&[F3]);
    p.finished();
    let mut p = Prover::new(proving_bytes(), "foo");
    p.keys(&[F3]);
    p.finished();
}

#[test]
fn a_goal_with_no_candidate_is_closed_by_its_hypothesis() {
    let mut p = Prover::new(bare_bytes(), "th");
    check(&p.ui, "proving-no-candidates");
    p.hyp(1);
    p.finished();
}

#[test]
fn candidates_scroll_in_the_order_the_editor_returns_them() {
    let mut ui = prove(&proving_bytes(), "tmany");
    check(&ui, "proving-candidates-top");
    let mut seen = Vec::new();
    for _ in 0..30 {
        let now = at(&ui).candidate.expect("a candidate");
        if seen.last() != Some(&now) {
            seen.push(now);
        }
        ui.press_settled(Down);
    }
    assert_eq!(
        seen,
        [
            "a1i", "mpd", "syl", "id", "axa1", "axa2", "axa3", "axa4", "axa5", "axa6", "ax-mp",
            "foo"
        ]
    );
    check(&ui, "proving-candidates-scrolled");
    press(&mut ui, &[Left, Left, Left]);
    assert_eq!(at(&ui).candidate.as_deref(), Some("a1i"));
    press(&mut ui, &[Right]);
    assert_eq!(at(&ui).candidate.as_deref(), Some("axa1"));
}

#[test]
fn a_long_goal_folds_to_two_rows() {
    let ui = prove(&proving_bytes(), "tlong");
    check(&ui, "proving-long-goal");
}

#[test]
fn a_hypothesis_that_does_not_match_is_refused() {
    let mut ui = prove(&proving_bytes(), "a1i");
    press(&mut ui, &[F2, F1]);
    assert_eq!(notice(&ui), "Use");
    check(&ui, "proving-notice-no-match");
    ui.press_settled(Clear);
    assert_eq!(at(&ui).steps, 0);
    assert_eq!(ui.saved_proofs().count(), 0);
}

#[test]
fn undo_with_nothing_done_is_refused() {
    let mut ui = prove(&proving_bytes(), "a1i");
    ui.press_settled(F4);
    assert_eq!(notice(&ui), "Undo");
    check(&ui, "proving-notice-nothing-to-undo");
}

#[test]
fn auto_that_finds_nothing_or_meets_unknowns_is_refused() {
    let mut ui = prove(&proving_bytes(), "a1i");
    ui.press_settled(F3);
    assert_eq!(notice(&ui), "Auto");
    check(&ui, "proving-notice-auto-nothing");
    ui.press_settled(Clear);
    select(&mut ui, "ax-mp");
    press(&mut ui, &[F1, F3]);
    assert_eq!(notice(&ui), "Auto");
    press(&mut ui, &[Clear, F4, F3]);
    assert_eq!(notice(&ui), "Auto");
}

#[test]
fn auto_on_a_goal_with_unknowns_says_so() {
    let mut ui = prove(&proving_bytes(), "mpd");
    select(&mut ui, "ax-mp");
    ui.press_settled(F1);
    select(&mut ui, "a2i");
    ui.press_settled(F1);
    ui.press_settled(F3);
    assert_eq!(notice(&ui), "Auto");
    check(&ui, "proving-notice-auto-unknowns");
}

#[test]
fn an_application_that_breaks_a_distinct_variable_rule_is_refused() {
    let mut ui = prove(&proving_bytes(), "tq");
    select(&mut ui, "ax-5");
    ui.press_settled(F1);
    assert_eq!(notice(&ui), "Apply");
    check(&ui, "proving-notice-distinct");
    ui.press_settled(Clear);
    assert_eq!(at(&ui).steps, 0);
    assert_eq!(at(&ui).open, 1);
}

#[test]
fn a_goal_that_is_still_unknown_waits_and_cannot_be_applied_to() {
    let mut ui = prove(&proving_bytes(), "a1i");
    select(&mut ui, "ax-mp");
    ui.press_settled(F1);
    press(&mut ui, &[F5, Up, Up]);
    ui.press_settled(Down);
    ui.press_settled(Enter);
    assert_eq!(at(&ui).goal, Some(1));
    check(&ui, "proving-unknown");
    ui.press_settled(F1);
    assert_eq!(notice(&ui), "Apply");
    check(&ui, "proving-notice-unknown");
}

#[test]
fn unknowns_of_a_goal_are_spaced_like_variables() {
    let mut ui = prove(&proving_bytes(), "tdv2");
    select(&mut ui, "axu");
    ui.press_settled(F1);
    assert_eq!(at(&ui).open, 1);
    check(&ui, "proving-unknowns-spaced");
}

#[test]
fn the_tree_marks_open_and_closed_goals() {
    let mut p = Prover::new(proving_bytes(), "syl");
    p.aply("mpd");
    p.hyp(1);
    p.keys(&[F5]);
    assert_eq!(at(&p.ui).view, View::Tree);
    check(&p.ui, "proving-tree-marks");
    let before = (at(&p.ui).goal, at(&p.ui).steps);
    press(&mut p.ui, &[Up, Enter]);
    assert_eq!(at(&p.ui).view, View::Tree);
    assert_eq!((at(&p.ui).goal, at(&p.ui).steps), before);
    check(&p.ui, "proving-tree-closed-row");
    press(&mut p.ui, &[Down, Enter]);
    assert_eq!(at(&p.ui).view, View::Candidates);
    assert_eq!(at(&p.ui).goal, before.0);
    assert_eq!(at(&p.ui).steps, before.1);
}

#[test]
fn clear_leaves_each_list_before_it_leaves_the_screen() {
    let mut ui = prove(&proving_bytes(), "syl");
    press(&mut ui, &[F2]);
    assert_eq!(at(&ui).view, View::Hyps);
    check(&ui, "proving-hyps-two");
    ui.press_settled(Clear);
    assert_eq!(at(&ui).view, View::Candidates);
    press(&mut ui, &[F5, Clear]);
    assert_eq!(at(&ui).view, View::Candidates);
    ui.press_settled(Clear);
    assert_eq!(ui.depth(), 3);
}

#[test]
fn the_hyp_key_collapses_the_list_again() {
    let mut ui = prove(&proving_bytes(), "syl");
    let before = ui.frame();
    press(&mut ui, &[F2, F2]);
    assert!(ui.frame() == before);
}

#[test]
fn a_finished_proof_names_itself_and_only_undo_and_tree_remain() {
    let mut p = Prover::new(proving_bytes(), "alid");
    p.keys(&[F3]);
    p.keys(&[F1, F2, F3]);
    p.finished();
    p.keys(&[F5]);
    assert_eq!(at(&p.ui).view, View::Tree);
    check(&p.ui, "proving-finished-tree");
}

/// The libraries screen of an interface whose status table counts `count` proofs.
fn libraries_with(bytes: &[u8], count: usize) -> mcglyph::Bitmap {
    let table = support::statuses(bytes, &[], &[]);
    Ui::new(
        vec![mcui::Installed {
            name: "logic".into(),
            bytes: bytes.to_vec(),
        }],
        mcui::Statuses {
            libraries: vec![table],
            my_proofs: count,
        },
    )
    .unwrap()
    .frame()
}

fn home(ui: &mut Ui) -> mcglyph::Bitmap {
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
    ui.frame()
}

#[test]
fn my_proofs_follows_the_proofs_in_progress() {
    let bytes = proving_bytes();
    let mut p = Prover::new(bytes.clone(), "a1i");
    assert!(home(&mut p.ui) == libraries_with(&bytes, 2));
    open(&mut p.ui, "a1i");
    p.keys(&[F4]);
    p.aply("ax-mp");
    assert!(home(&mut p.ui) == libraries_with(&bytes, 3));
    open(&mut p.ui, "a1i");
    p.keys(&[F4, F4]);
    assert_eq!(p.ui.saved_proofs().count(), 0);
    assert!(home(&mut p.ui) == libraries_with(&bytes, 2));
}

#[test]
fn a_restored_proof_is_already_in_the_count() {
    let bytes = proving_bytes();
    let mut p = Prover::new(bytes.clone(), "a1i");
    p.aply("ax-mp");
    let saved = p.saved();
    let mut fresh = ui_over(bytes.clone(), &[], &[]);
    fresh.restore_proof(saved).unwrap();
    assert!(home(&mut fresh) == libraries_with(&bytes, 2));
    open(&mut fresh, "a1i");
    press(&mut fresh, &[F4, F4, F4]);
    assert!(home(&mut fresh) == libraries_with(&bytes, 2));
    assert_eq!(fresh.saved_proofs().count(), 1);
}

#[test]
fn a_saved_form_that_does_not_fit_is_refused() {
    let bytes = proving_bytes();
    let mut p = Prover::new(bytes.clone(), "a1i");
    p.aply("ax-mp");
    let saved = p.saved();
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    let wrong = |f: &dyn Fn(&mut Vec<u8>)| support::forged(&saved, f);
    let number = |label: &str| (index_of(&bytes, label) as u16).to_le_bytes();
    use mcui::RestoreError::*;
    let mut elsewhere = saved.clone();
    elsewhere.library = 4;
    assert_eq!(ui.restore_proof(elsewhere), Err(NoSuchLibrary));
    assert_eq!(
        ui.restore_proof(wrong(&|b| b[9..11].copy_from_slice(&9999u16.to_le_bytes()))),
        Err(NoSuchTheorem)
    );
    assert!(matches!(
        ui.restore_proof(wrong(&|b| b[0] = 9)),
        Err(Unreadable(_))
    ));
    assert!(matches!(
        ui.restore_proof(wrong(&|b| b[9..11].copy_from_slice(&number("ax-1")))),
        Err(Unreadable(_))
    ));
    assert_eq!(ui.saved_proofs().count(), 0);
}

#[test]
fn proving_id_binds_the_unknown_left_over_and_one_undo_takes_it_back() {
    let mut p = Prover::new(proving_bytes(), "id");
    p.aply("mpd");
    p.aply("ax-1");
    assert_eq!(at(&p.ui).open, 1);
    let steps = at(&p.ui).steps;
    p.aply("ax-1");
    assert_eq!(at(&p.ui).steps, steps + 1, "the binding is not a step");
    check(&p.ui, "proving-finished-bound");
    p.finished();
    p.keys(&[F4]);
    assert_eq!(at(&p.ui).steps, steps);
    assert_eq!(at(&p.ui).open, 1);
    p.aply("ax-1");
    p.finished();
}

#[test]
fn a_variable_a_distinct_variable_rule_refuses_is_passed_over() {
    let mut p = Prover::new(proving_bytes(), "tdv2");
    p.aply("axu");
    p.aply("ax-5");
    p.finished();
    let saved = p.saved();
    assert_eq!(
        saved.steps(),
        Some(2),
        "two applications, the binding is no step"
    );
    let text = library::export(&p.bytes).unwrap();
    let db = mm::parse(text.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, library_crc(&p.bytes));
    let (trial, _) = Trial::open(catalog, &saved.bytes).unwrap();
    let bound = trial.session().ops().iter().find_map(|op| match op {
        mcedit::Op::Assign { var, .. } => Some(db.syms[*var as usize].name.clone()),
        _ => None,
    });
    assert_eq!(
        bound.as_deref(),
        Some("z"),
        "x and y are refused, z is declared disjoint"
    );
}

/// A saved proof built straight from mcedit: goal 0 of `label` gets each of `apply` in turn.
fn crafted(bytes: &[u8], label: &str, apply: &[&str]) -> SavedProof {
    let text = library::export_accepted(bytes).unwrap().text;
    let db = mm::parse(text.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, library_crc(bytes));
    let mut trial = Trial::start(catalog, db.find(label).unwrap()).unwrap();
    for (goal, name) in apply.iter().enumerate() {
        trial.apply(goal as u32, db.find(name).unwrap()).unwrap();
    }
    SavedProof {
        library: 0,
        bytes: trial.save(Some(0)),
    }
}

type Change = fn(&mut Vec<u8>);

#[test]
fn groups_that_do_not_describe_the_steps_are_refused() {
    let bytes = proving_bytes();
    let saved = crafted(&bytes, "ta1", &["a1i"]);
    assert_eq!(saved.steps(), Some(1));
    let cases: [(&str, Change); 2] = [
        ("first step not marked as a group's first", |b| {
            b[16] &= 0x7f
        }),
        ("a count that does not match the bytes", |b| b[12] = 2),
    ];
    for (name, change) in cases {
        let mut ui = ui_over(bytes.clone(), &[], &[]);
        assert_eq!(
            ui.restore_proof(support::forged(&saved, change)),
            Err(mcui::RestoreError::Unreadable("the saved proof is damaged")),
            "{name}"
        );
        open(&mut ui, "ta1");
        ui.press_settled(F4);
        ui.press_settled(F4);
        assert_eq!(notice(&ui), "Undo", "{name}");
    }
}

#[test]
fn a_saved_proof_with_a_broken_distinct_variable_rule_is_refused() {
    let bytes = proving_bytes();
    let saved = crafted(&bytes, "tq", &["axq"]);
    let ax5 = (index_of(&bytes, "ax-5") as u16).to_le_bytes();
    let bad = support::forged(&saved, |b| b[17..19].copy_from_slice(&ax5));
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    assert_eq!(
        ui.restore_proof(bad),
        Err(mcui::RestoreError::Unreadable("the saved proof is damaged"))
    );
    assert_eq!(ui.restore_proof(saved), Ok(()));
}

#[test]
fn a_goal_that_no_longer_exists_falls_back_to_the_first_open_goal() {
    let mut p = Prover::new(proving_bytes(), "a1i");
    p.aply("ax-mp");
    for goal in [200u8, 0, 0xff] {
        let saved = support::forged(&p.saved(), |b| b[11] = goal);
        let mut fresh = ui_over(p.bytes.clone(), &[], &[]);
        fresh.restore_proof(saved).unwrap();
        open(&mut fresh, "a1i");
        fresh.press(F4);
        assert_eq!(at(&fresh).goal, Some(2), "{goal}");
    }
}

#[test]
fn a_saved_proof_from_another_version_of_the_library_is_refused() {
    let mut p = Prover::new(proving_bytes(), "a1i");
    p.aply("ax-mp");
    let saved = p.saved();
    let mut older = ui_over(support::logic_bytes(), &[], &[]);
    assert_eq!(
        older.restore_proof(saved.clone()),
        Err(mcui::RestoreError::Unreadable("the library has changed"))
    );
    let mut same = ui_over(proving_bytes(), &[], &[]);
    assert_eq!(same.restore_proof(saved.clone()), Ok(()));
    let damaged = support::forged(&saved, |b| b[12] = 5);
    assert!(matches!(
        same.restore_proof(damaged),
        Err(mcui::RestoreError::Unreadable("the saved proof is damaged"))
    ));
}

#[test]
fn a_saved_proof_that_is_cut_short_or_changed_is_refused_on_the_way_back_in() {
    let mut p = Prover::new(proving_bytes(), "a1i");
    p.aply("ax-mp");
    let saved = p.saved();
    let mut same = ui_over(proving_bytes(), &[], &[]);
    let damaged = Err(mcui::RestoreError::Unreadable("the saved proof is damaged"));
    let library = Err(mcui::RestoreError::Unreadable("the library has changed"));
    assert_eq!(saved.bytes.len(), 19);
    for cut in 0..saved.bytes.len() {
        let mut short = saved.clone();
        short.bytes.truncate(cut);
        assert_eq!(same.restore_proof(short), damaged, "cut at {cut}");
    }
    for at in 0..saved.bytes.len() {
        let mut changed = saved.clone();
        changed.bytes[at] ^= 0x01;
        match (at, same.restore_proof(changed)) {
            (5..9, got) => assert_eq!(got, library, "byte {at} changed"),
            (9 | 10, got) => assert!(got.is_err(), "byte {at} changed"),
            (_, got) => assert_eq!(got, damaged, "byte {at} changed"),
        }
    }
    assert_eq!(same.restore_proof(saved), Ok(()));
}

#[test]
fn a_save_of_another_version_is_refused_as_damaged() {
    let mut p = Prover::new(proving_bytes(), "a1i");
    p.aply("ax-mp");
    let saved = p.saved();
    assert_eq!(saved.bytes[4], 1);
    let mut same = ui_over(proving_bytes(), &[], &[]);
    for version in [0, 2] {
        assert_eq!(
            same.restore_proof(support::forged(&saved, |b| b[4] = version)),
            Err(mcui::RestoreError::Unreadable("the saved proof is damaged"))
        );
    }
}

#[test]
fn a_hypothesis_list_longer_than_the_screen_scrolls_and_pages() {
    let mut ui = prove(&proving_bytes(), "many2");
    ui.press_settled(F2);
    check(&ui, "proving-many-hyps-top");
    let selected = |ui: &Ui| match ui.state() {
        State::Proving { selected, .. } => selected,
        other => panic!("{other:?}"),
    };
    press(&mut ui, &[Down, Down, Down, Down, Down]);
    assert_eq!(selected(&ui), 5);
    check(&ui, "proving-many-hyps-scrolled");
    press(&mut ui, &[Down, Down, Down, Down, Down]);
    assert_eq!(selected(&ui), 7, "stops at the last hypothesis");
    press(&mut ui, &[Left]);
    assert_eq!(selected(&ui), 7 - at_rows(&ui));
    press(&mut ui, &[Left, Left, Left]);
    assert_eq!(selected(&ui), 0);
    ui.press_settled(Right);
    assert_eq!(selected(&ui), at_rows(&ui));
    press(&mut ui, &[Down, Down, Down, Down, Down, Down]);
    ui.press_settled(F1);
    assert_eq!(notice(&ui), "Use");
}

/// The rows a list under the goal has on the proving screen of the hypothesis test.
fn at_rows(_ui: &Ui) -> usize {
    4
}

#[test]
fn a_deep_tree_scrolls_and_its_indent_stops_at_the_maximum_depth() {
    let bytes = support::chain_bytes(13);
    let mut p = Prover::new(bytes, "chain");
    for _ in 0..12 {
        p.aply("axs");
    }
    assert_eq!(at(&p.ui).open, 1);
    press(&mut p.ui, &[F5]);
    let selected = |ui: &Ui| match ui.state() {
        State::Proving { selected, .. } => selected,
        other => panic!("{other:?}"),
    };
    assert_eq!(selected(&p.ui), 12);
    check(&p.ui, "proving-tree-deep-bottom");
    press(&mut p.ui, &[Up, Up, Up]);
    assert_eq!(selected(&p.ui), 9);
    ui_press_n(&mut p.ui, Up, 20);
    assert_eq!(selected(&p.ui), 0);
    check(&p.ui, "proving-tree-deep-top");
    p.ui.press_settled(Right);
    assert_eq!(selected(&p.ui), 6);
    p.ui.press_settled(Right);
    p.ui.press_settled(Right);
    assert_eq!(selected(&p.ui), 12, "stops at the last goal");
    p.ui.press_settled(Left);
    assert_eq!(selected(&p.ui), 6);
    p.ui.press_settled(Enter);
    assert_eq!(
        at(&p.ui).view,
        View::Tree,
        "a goal that was applied is not jumped to"
    );
}

fn ui_press_n(ui: &mut Ui, key: Key, n: usize) {
    for _ in 0..n {
        ui.press_settled(key);
    }
}

#[test]
fn no_key_press_replays_the_steps_before_it_but_undo() {
    use std::time::Instant;
    let depth = 45;
    let bytes = support::chain_bytes(depth);
    let mut ui = prove(&bytes, "chain");
    let mut times = Vec::new();
    for _ in 0..depth {
        let started = Instant::now();
        ui.press_settled(F1);
        times.push(started.elapsed());
        assert_eq!((replayed(&ui), undone(&ui)), (0, 0));
    }
    assert_eq!(at(&ui).steps, depth, "the last goal equals the hypothesis");
    assert!(at(&ui).finished);
    for keys in [[F5, Clear], [F2, F2], [F3, F3]] {
        press(&mut ui, &keys);
        assert_eq!((replayed(&ui), undone(&ui)), (0, 0), "{keys:?}");
    }
    let started = Instant::now();
    press(&mut ui, &[F4]);
    times.push(started.elapsed());
    assert_eq!(at(&ui).steps, depth - 1);
    assert_eq!((replayed(&ui), undone(&ui)), (0, depth - 1));
    press(&mut ui, &[F1]);
    assert_eq!(at(&ui).steps, depth);
    assert_eq!((replayed(&ui), undone(&ui)), (0, depth - 1));
    let saved = ui.saved_proofs().next().unwrap().clone();
    let mut fresh = ui_over(bytes.clone(), &[], &[]);
    fresh.restore_proof(saved).unwrap();
    open(&mut fresh, "chain");
    fresh.press(F4);
    assert_eq!(
        replayed(&fresh),
        depth,
        "the proof is replayed once, on opening"
    );
    press(&mut fresh, &[F4, F1]);
    assert_eq!((replayed(&fresh), undone(&fresh)), (depth, depth - 1));
    let ms = |d: &std::time::Duration| d.as_secs_f64() * 1e3;
    let total: f64 = times.iter().map(ms).sum();
    let max = times.iter().map(ms).fold(0.0, f64::max);
    let (first, last): (f64, f64) = (
        times[..10].iter().map(ms).sum(),
        times[depth - 10..depth].iter().map(ms).sum(),
    );
    println!(
        "{} keys: total {total:.1} ms, worst {max:.1} ms, first ten {first:.1} ms, last ten {last:.1} ms",
        times.len()
    );
}

/// The labels of the candidates the screen lists for its open goal, top to bottom.
fn offered(ui: &mut Ui) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..400 {
        match at(ui).candidate {
            Some(label) if !seen.contains(&label) => seen.push(label),
            _ => break,
        }
        ui.press_settled(Down);
    }
    seen
}

#[test]
fn a_rejected_theorem_is_listed_for_a_goal_it_matches_and_refused_on_aply() {
    for (bytes, refused) in [
        (proving_bytes(), false),
        (support::rejected_proving_bytes(), true),
    ] {
        let mut ui = prove(&bytes, "syl");
        select(&mut ui, "mpd");
        press(&mut ui, &[F1]);
        press(&mut ui, &[F5, Down, Down, Enter]);
        let listed = offered(&mut ui);
        assert!(listed.iter().any(|l| l == "a1i"), "{listed:?}");
        assert!(listed.iter().any(|l| l == "ax-mp"), "{listed:?}");
        ui_press_n(&mut ui, Up, listed.len());
        select(&mut ui, "a1i");
        ui.press_settled(F1);
        assert_eq!(matches!(ui.state(), State::Notice { .. }), refused);
    }
}

#[test]
fn auto_does_not_use_a_rejected_theorem() {
    let mut sound = prove(&proving_bytes(), "ta1");
    press(&mut sound, &[F3]);
    assert!(at(&sound).finished);
    let mut ui = prove(&support::rejected_proving_bytes(), "ta1");
    press(&mut ui, &[F3]);
    assert!(matches!(ui.state(), State::Notice { .. }));
    press(&mut ui, &[Clear]);
    assert_eq!(
        (at(&ui).finished, at(&ui).steps, at(&ui).open),
        (false, 0, 1)
    );
    press(&mut ui, &[F4]);
    assert!(
        matches!(ui.state(), State::Notice { .. }),
        "nothing to undo"
    );
    press(&mut ui, &[Clear]);
    assert_eq!(at(&ui).steps, 0);
}

const TWO_ROUTES: &str = "
${ a1b.1 $e |- ph $. a1b $p |- ( ps -> ph ) $= wph wps a1b.1 a1i $. $}
${ tb.1 $e |- ph $. tb $p |- ( ps -> ph ) $= wph wps tb.1 a1i $. $}
";

#[test]
fn auto_finds_the_route_that_avoids_a_rejected_theorem() {
    let src = format!("{}{TWO_ROUTES}", support::LOGIC);
    let sound = support::pack_all(&support::db(&src)).unwrap();
    let alid = index_of(&sound, "alid") as u16;
    let bytes = support::refreshed(support::patch_reference(&sound, "a1i", 0, alid));
    let mut ui = prove(&bytes, "tb");
    press(&mut ui, &[F3]);
    assert!(at(&ui).finished);
    let saved = ui.saved_proofs().next().unwrap().clone();
    let mut again = ui_over(bytes, &[], &[]);
    assert_eq!(again.restore_proof(saved), Ok(()));
}

#[test]
fn a_saved_proof_that_applies_a_rejected_theorem_is_refused() {
    let sound = proving_bytes();
    let alid = index_of(&sound, "alid") as u16;
    let bytes = support::refreshed(support::patch_reference(&sound, "a1i", 0, alid));
    let saved = crafted(&bytes, "ta1", &["a1i"]);
    let mut ui = ui_over(bytes.clone(), &[], &[]);
    let refused = "the saved proof uses a theorem that failed its check";
    assert_eq!(
        ui.restore_proof(saved.clone()),
        Err(mcui::RestoreError::Unreadable(refused))
    );
    assert_eq!(ui.saved_proofs().count(), 0);
    let clean = crafted(&sound, "ta1", &["a1i"]);
    let mut ui = ui_over(sound, &[], &[]);
    assert_eq!(ui.restore_proof(clean), Ok(()));
}

#[test]
fn a_theorem_the_library_proves_through_a_rejected_one_still_opens_in_try() {
    let bytes = support::rejected_proving_bytes();
    for label in ["syl", "ta1", "a1i"] {
        let ui = prove(&bytes, label);
        assert!(
            matches!(ui.state(), State::Proving { label: ref l, .. } if l == label),
            "{label}"
        );
    }
}
