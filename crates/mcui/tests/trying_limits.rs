//! Where the proving screen stops a step or a search: the goals cap, the attempt budget, a refused
//! step that must leave everything as it was, and the 16 proofs kept.

mod support;

use mcui::Key::*;
use mcui::{Statuses, Ui};
use support::kit::{
    CAP, HEAP, UNKNOWNS, aply, at, junk, kept, marked, notice, pack, refused, says, select,
    try_open,
};
use support::{LOGIC, check_frame, open, press, ui_over};

/// A trial of `tcap` with 31 applications of a three-hypothesis assertion and one of a
/// two-hypothesis assertion made: 96 goals, the most the calculator's table holds.
fn at_the_goals_cap() -> Ui {
    let mut ui = ui_over(pack(&format!("{LOGIC}{CAP}")), &[], &[]);
    try_open(&mut ui, "tcap");
    for _ in 0..31 {
        aply(&mut ui, "axk");
    }
    aply(&mut ui, "axj");
    let now = at(&ui);
    assert_eq!((now.steps, now.open), (32, 64));
    ui
}

#[test]
fn a_step_past_the_goals_cap_says_so_and_undo_still_works() {
    let mut ui = at_the_goals_cap();
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "axi");
    refused(&mut ui, &[F1], "Apply", "Its proof is too large", None);
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "axk");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "Its proof is too large",
        Some("proving-notice-cap"),
    );
    assert_eq!(at(&ui).steps, 32);
    press(&mut ui, &[F4]);
    assert_eq!((at(&ui).steps, at(&ui).open), (31, 63));
    aply(&mut ui, "axi");
    assert_eq!((at(&ui).steps, at(&ui).open), (32, 63));
    let saved = kept(&ui).remove(0);
    let mut fresh = ui_over(pack(&format!("{LOGIC}{CAP}")), &[], &[]);
    assert_eq!(fresh.restore_proof(saved), Ok(()));
    try_open(&mut fresh, "tcap");
    assert_eq!((at(&fresh).steps, at(&fresh).open), (32, 63));
}

#[test]
fn auto_stops_at_the_501st_attempt_and_finds_what_the_500th_gives() {
    // ax-1 fits the top symbol, is larger and so comes first: the solving assertion is attempt
    // 500 behind 498 junk axioms and attempt 501 behind 499.
    let mut ui = ui_over(junk(499), &[], &[]);
    try_open(&mut ui, "tj");
    refused(
        &mut ui,
        &[F3],
        "Auto",
        "Auto stopped",
        Some("proving-notice-auto-stopped"),
    );
    assert_eq!(at(&ui).steps, 0);

    let mut ui = ui_over(junk(498), &[], &[]);
    try_open(&mut ui, "tj");
    press(&mut ui, &[F3]);
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.finished), (1, 0, true));
}

#[test]
fn each_refusal_leaves_the_screen_and_the_kept_proof_as_they_were() {
    let mut ui = ui_over(support::proving_bytes(), &[], &[]);
    try_open(&mut ui, "a1i");
    select(&mut ui, "ax-mp");
    ui.press_settled(F1);
    assert_eq!(kept(&ui).len(), 1);
    press(&mut ui, &[F5, Up, Up, Down, Enter]);
    assert_eq!(at(&ui).goal, Some(1));
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "Not known yet",
        Some("proving-notice-unknown"),
    );
    refused(
        &mut ui,
        &[F3],
        "Auto",
        "The goal is not known yet",
        Some("proving-notice-auto-unknown"),
    );

    let mut ui = marked();
    try_open(&mut ui, "tg2");
    aply(&mut ui, "a1k");
    press(&mut ui, &[F2]);
    refused(
        &mut ui,
        &[F1],
        "Use",
        "No match",
        Some("proving-notice-no-match"),
    );
    assert_eq!(at(&ui).view, mcui::View::Hyps);

    let mut ui = ui_over(support::proving_bytes(), &[], &[]);
    try_open(&mut ui, "tq");
    select(&mut ui, "ax-5");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "It breaks a distinct variable rule",
        Some("proving-notice-distinct"),
    );
}

/// Twenty-one variables of `wff` in all and a theorem whose proof leaves two unknowns that only
/// the last two variables can stand for: the finish tries 440 assignments before it fits them.
fn searching() -> Vec<u8> {
    let names: Vec<String> = (0..18).map(|i| format!("v{i}")).collect();
    let floats: String = names
        .iter()
        .map(|n| format!("w{n} $f wff {n} $.\n"))
        .collect();
    let chain = names
        .iter()
        .rev()
        .skip(1)
        .fold(names[17].clone(), |rest, n| format!("( {n} -> {rest} )"));
    pack(&format!(
        "{LOGIC}
$v {} $.
{floats}axsv $a |- ( ph -> ps ) $.
axsall $a |- {chain} $.
${{ $d ps ch $. axsd.1 $e |- ( ps -> ch ) $. axsd $a |- ( ph -> ph ) $. $}}
${{ $d v16 v17 $. tsearch $p |- ( ph -> ph ) $= wph wv16 wv17 wv16 wv17 axsv axsd $. $}}
",
        names.join(" ")
    ))
}

#[test]
fn a_finish_that_would_try_too_many_assignments_is_refused_and_changes_nothing() {
    let mut ui = ui_over(searching(), &[], &[]);
    try_open(&mut ui, "tsearch");
    aply(&mut ui, "axsd");
    let now = at(&ui);
    assert_eq!((now.steps, now.open), (1, 1));
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "axsv");
    refused(
        &mut ui,
        &[F1],
        "Apply",
        "Too many unknowns are left",
        Some("proving-notice-search"),
    );
    let now = at(&ui);
    assert_eq!((now.steps, now.open, now.finished), (1, 1, false));
}

/// A library of 17 theorems, each proved by one application of `a1i`.
fn seventeen() -> Vec<u8> {
    let theorems: String = (1..=17)
        .map(|n| {
            format!(
                "${{ tp{n}.1 $e |- ph $. tp{n} $p |- ( ps -> ph ) $= wph wps tp{n}.1 a1i $. $}}\n"
            )
        })
        .collect();
    pack(&format!("{LOGIC}{theorems}"))
}

/// An interface over `bytes` whose status table already counts `known` proofs.
fn counting(bytes: &[u8], known: usize) -> Ui {
    let table = support::statuses(bytes, &[], &[]);
    Ui::new(
        vec![mcui::Installed {
            name: "logic".into(),
            bytes: bytes.to_vec(),
        }],
        Statuses {
            libraries: vec![table],
            my_proofs: known,
        },
    )
    .unwrap()
}

/// Begins the proof of `label` with one step.
fn begin(ui: &mut Ui, label: &str) {
    try_open(ui, label);
    assert_eq!(at(ui).steps, 0, "{label}");
    aply(ui, "a1i");
    assert_eq!(at(ui).steps, 1, "{label}");
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
}

const FULL: &str = "Sixteen proofs are kept, delete one to start another";

#[test]
fn the_17th_theorem_is_refused_each_of_the_16_opens_and_a_kept_one_is_not_counted_twice() {
    let bytes = seventeen();
    let mut ui = counting(&bytes, 0);
    for n in 1..=16 {
        begin(&mut ui, &format!("tp{n}"));
    }
    assert_eq!(kept(&ui).len(), 16);
    let before = kept(&ui);
    open(&mut ui, "tp17");
    ui.press_settled(F4);
    assert_eq!(notice(&ui), "Prove");
    assert!(says(&ui.frame(), FULL));
    check_frame(&ui.frame(), "proving-notice-full");
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
    assert_eq!(kept(&ui), before);
    for n in 1..=16 {
        try_open(&mut ui, &format!("tp{n}"));
        let now = at(&ui);
        assert_eq!((now.steps, now.finished), (1, true), "tp{n}");
        press(&mut ui, &[F4]);
        assert_eq!(at(&ui).steps, 0, "tp{n}");
        aply(&mut ui, "a1i");
        while ui.depth() > 1 {
            ui.press_settled(Clear);
        }
    }
    assert_eq!(
        kept(&ui),
        before,
        "opening and redoing a kept proof keeps 16"
    );
    typed_open_refused(&mut ui, "tp17");
    try_open(&mut ui, "tp3");
    press(&mut ui, &[F4]);
    assert_eq!(at(&ui).steps, 0);
    assert_eq!(kept(&ui).len(), 15, "a proof undone to nothing is not kept");
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
    begin(&mut ui, "tp17");
    assert_eq!(kept(&ui).len(), 16);
}

fn typed_open_refused(ui: &mut Ui, label: &str) {
    open(ui, label);
    ui.press_settled(F4);
    assert_eq!(notice(ui), "Prove");
    assert!(says(&ui.frame(), FULL));
    while ui.depth() > 1 {
        ui.press_settled(Clear);
    }
}

#[test]
fn the_proofs_the_status_table_counts_are_kept_too() {
    let bytes = seventeen();
    let mut ui = counting(&bytes, 2);
    for n in 1..=14 {
        begin(&mut ui, &format!("tp{n}"));
    }
    assert_eq!(kept(&ui).len(), 14);
    typed_open_refused(&mut ui, "tp15");

    let mut donor = counting(&bytes, 0);
    begin(&mut donor, "tp1");
    let saved = kept(&donor).remove(0);
    let mut full = counting(&bytes, 16);
    typed_open_refused(&mut full, "tp1");
    assert_eq!(full.restore_proof(saved), Ok(()));
    try_open(&mut full, "tp1");
    let now = at(&full);
    assert_eq!((now.steps, now.finished), (1, true));
}

#[test]
fn restoring_holds_the_sixteen_rule_too() {
    let bytes = seventeen();
    let mut donor = counting(&bytes, 0);
    begin(&mut donor, "tp17");
    let seventeenth = kept(&donor).remove(0);
    let mut donor = counting(&bytes, 0);
    for n in 1..=16 {
        begin(&mut donor, &format!("tp{n}"));
    }
    let sixteen = kept(&donor);
    assert_eq!(sixteen.len(), 16);

    let mut ui = counting(&bytes, 0);
    for saved in &sixteen {
        assert_eq!(ui.restore_proof(saved.clone()), Ok(()));
    }
    assert_eq!(kept(&ui), sixteen);
    assert_eq!(ui.restore_proof(seventeenth), Err(mcui::RestoreError::Full));
    assert_eq!(kept(&ui), sixteen, "the refused proof is not kept");
    assert_eq!(ui.restore_proof(sixteen[3].clone()), Ok(()));
    assert_eq!(
        kept(&ui),
        sixteen,
        "a proof held already is replaced, not added"
    );
    typed_open_refused(&mut ui, "tp17");
    for n in 1..=16 {
        try_open(&mut ui, &format!("tp{n}"));
        let now = at(&ui);
        assert_eq!((now.steps, now.finished), (1, true), "tp{n}");
        while ui.depth() > 1 {
            ui.press_settled(Clear);
        }
    }
    assert_eq!(kept(&ui), sixteen);
}

const TOO_LARGE: &str = "Its proof is too large";

#[test]
fn the_unknowns_cap_is_255_through_the_keys() {
    let mut ui = ui_over(pack(&format!("{LOGIC}{UNKNOWNS}")), &[], &[]);
    try_open(&mut ui, "tun");
    for _ in 0..85 {
        aply(&mut ui, "sa");
    }
    assert_eq!((at(&ui).steps, at(&ui).open), (85, 1));
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "sone");
    refused(&mut ui, &[F1], "Apply", TOO_LARGE, None);
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "sa");
    refused(&mut ui, &[F1], "Apply", TOO_LARGE, None);
    assert_eq!(at(&ui).steps, 85);
    press(&mut ui, &[F4]);
    assert_eq!(at(&ui).steps, 84);
    aply(&mut ui, "sone");
    assert_eq!(at(&ui).steps, 85, "one more unknown at 252 passes");
}

#[test]
fn the_heap_cap_is_1400_bytes_through_the_keys() {
    let mut ui = ui_over(pack(&format!("{LOGIC}{HEAP}")), &[], &[]);
    try_open(&mut ui, "tz");
    for _ in 0..86 {
        aply(&mut ui, "hb");
    }
    assert_eq!((at(&ui).steps, at(&ui).open), (86, 1));
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "hd");
    refused(&mut ui, &[F1], "Apply", TOO_LARGE, None);
    assert_eq!(at(&ui).steps, 86);
    aply(&mut ui, "hc");
    assert_eq!((at(&ui).steps, at(&ui).open), (87, 4));
    press(&mut ui, &[Up; 40]);
    select(&mut ui, "a1i");
    refused(&mut ui, &[F1], "Apply", TOO_LARGE, None);
    assert_eq!(at(&ui).steps, 87, "a1i adds 7 bytes to the 1400 held");
}
