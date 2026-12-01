//! A theorem the export has no proof for is read from the proof the library stores, by the walk
//! the calculator makes. For every other theorem the stored proof gives what the export gives.

mod support;

use mcpack::mm::Node;
use mcui::Key::*;
use mcui::data::{Goals, Installed, Lib};
use mcui::{Mark, State, Status, Ui};
use std::collections::HashMap;
use std::rc::Rc;
use support::*;

fn lib_of(name: &str, bytes: Vec<u8>) -> Lib {
    let total = mcpack::library::read(&bytes).expect("it reads").len();
    let installed = Installed {
        name: name.into(),
        bytes,
    };
    Lib::new(installed, vec![Status::Checked; total]).expect("the library loads")
}

/// Pairs the distinct goals of `a` and `b` as they share, and compares each pair's node and what
/// the screen shows of it. Returns how many pairs there are.
fn same_goals(lib: &Lib, a: &Goals, b: &Goals) -> usize {
    assert_eq!(a.theorem, b.theorem);
    assert_eq!(a.total(), b.total());
    let mut forward: HashMap<*const Node, *const Node> = HashMap::new();
    let mut backward: HashMap<*const Node, *const Node> = HashMap::new();
    let mut todo: Vec<(Rc<Node>, Rc<Node>)> = vec![(a.root.clone(), b.root.clone())];
    while let Some((x, y)) = todo.pop() {
        let (px, py) = (Rc::as_ptr(&x), Rc::as_ptr(&y));
        let seen = forward.contains_key(&px);
        assert_eq!(*forward.entry(px).or_insert(py), py, "shared the same way");
        assert_eq!(*backward.entry(py).or_insert(px), px, "shared the same way");
        if seen {
            continue;
        }
        assert_eq!(x.label, y.label);
        assert_eq!(x.expr, y.expr);
        assert_eq!(x.children.len(), y.children.len());
        let (vx, vy) = (lib.view(a, &x), lib.view(b, &y));
        assert_eq!(vx.goal, vy.goal);
        assert_eq!(vx.by, vy.by);
        assert_eq!(vx.subgoals, vy.subgoals);
        todo.extend(x.children.iter().cloned().zip(y.children.iter().cloned()));
    }
    forward.len()
}

/// What the two sources give for every theorem of `lib`: how many have a tree and how many are
/// refused with each text. The stored proof must give the same tree or the same text.
fn compare(name: &str, lib: &Lib) -> (usize, usize, Vec<(&'static str, usize)>) {
    let (mut trees, mut goals) = (0, 0);
    let mut refused: Vec<(&'static str, usize)> = Vec::new();
    for i in (0..lib.len()).filter(|&i| lib.is_theorem(i)) {
        let at = format!("{name} {}", lib.label(i));
        match (lib.goals(i), lib.stored_goals(i)) {
            (Ok(a), Ok(b)) => {
                goals += same_goals(lib, &a, &b);
                trees += 1;
            }
            (Err(a), Err(b)) => {
                assert_eq!(a, b, "{at}");
                match refused.iter_mut().find(|(t, _)| *t == a) {
                    Some(entry) => entry.1 += 1,
                    None => refused.push((a, 1)),
                }
            }
            (a, b) => panic!("{at}: {:?} against {:?}", a.err(), b.err()),
        }
    }
    (trees, goals, refused)
}

#[test]
fn the_stored_proof_gives_the_goals_and_views_of_the_exported_database() {
    let fixtures: Vec<(&str, Vec<u8>)> = vec![
        ("logic", logic_bytes()),
        ("proving", proving_bytes()),
        ("extra", extra_bytes()),
        ("bare", bare_bytes()),
        ("long", long_bytes()),
        ("chain", chain_bytes(6)),
        ("tall", tall_goal_bytes()),
        ("hops", hops_bytes()),
    ];
    let mut got = Vec::new();
    for (name, bytes) in fixtures {
        let lib = lib_of(name, bytes);
        let (trees, goals, refused) = compare(name, &lib);
        got.push((name, trees, goals, refused));
    }
    let syntax = vec![("it proves a syntax statement", 1)];
    assert_eq!(
        got,
        [
            ("logic", 6, 18, vec![]),
            ("proving", 13, 35, syntax.clone()),
            ("extra", 8, 28, syntax),
            ("bare", 1, 1, vec![]),
            ("long", 6, 18, vec![]),
            ("chain", 1, 7, vec![]),
            ("tall", 8, 22, vec![]),
            ("hops", 18, 30, vec![]),
        ]
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_stored_proof_gives_the_goals_and_views_of_the_shipped_libraries() {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the libraries");
    let mut got = Vec::new();
    for name in ["prop", "pred", "ring"] {
        let bytes = std::fs::read(format!("{dir}/{name}.mclib")).expect("the library reads");
        let lib = lib_of(name, bytes);
        let (trees, goals, refused) = compare(name, &lib);
        println!("{name}: {trees} trees, {goals} distinct goals, refused {refused:?}");
        got.push((name, trees, refused));
    }
    assert_eq!(
        got,
        [
            ("prop", 756, vec![]),
            ("pred", 1125, vec![("it proves a syntax statement", 2)]),
            ("ring", 3049, vec![("it proves a syntax statement", 2)]),
        ]
    );
}

fn proof_screen(ui: &mut Ui, label: &str) {
    open(ui, label);
    ui.press(F3);
    assert!(
        matches!(ui.state(), State::Proof { pending: true, .. }),
        "{label}: pending"
    );
}

#[test]
fn a_rejected_theorem_with_a_forward_reference_arrives_at_the_notice_that_it_does_not_verify() {
    let mut ui = rejected_ui();
    proof_screen(&mut ui, "a1i");
    assert!(ui.idle());
    assert!(matches!(ui.state(), State::Notice { ref title } if title == "Proof"));
    check_frame(&ui.frame(), "proof-rejected-notice");
    let lines = [(3, "the proof does not"), (4, "verify")];
    assert!(notice_says(&ui.frame(), &lines));
}

#[test]
fn a_rejected_theorem_whose_stored_proof_reads_shows_its_view_with_the_failed_mark() {
    let (bytes, table) = unsound_a1i();
    let lib = lib_of("logic", bytes.clone());
    let a1i = index_of(&bytes, "a1i");
    assert!(lib.unproved(a1i));
    let mut ui = ui_with_table(bytes, table);
    proof_screen(&mut ui, "a1i");
    assert!(ui.idle());
    assert!(matches!(ui.state(), State::Proof { pending: false, .. }));
    check_frame(&ui.frame(), "proof-rejected-readable");
    let mut sound = ui_with(&[], &[]);
    proof_screen(&mut sound, "a1i");
    sound.idle();
    let title = |ui: &Ui| -> Vec<bool> {
        let frame = ui.frame();
        (0..96)
            .flat_map(|x| (0..8).map(move |y| (x, y)))
            .map(|(x, y)| frame.get(x, y))
            .collect()
    };
    assert_ne!(title(&ui), title(&sound), "the title carries the mark");
    assert_eq!(lib.mark(a1i), Mark::Failed);
}

#[test]
fn an_unchecked_theorem_shows_its_view_with_the_unchecked_mark() {
    let mut ui = ui_with(&["a1i"], &[]);
    proof_screen(&mut ui, "a1i");
    assert!(ui.idle());
    assert!(matches!(ui.state(), State::Proof { pending: false, .. }));
    check_frame(&ui.frame(), "proof-unchecked-mark");
}

#[test]
fn the_stored_walk_refuses_a_malformed_proof_in_the_models_words() {
    let (bytes, _) = rejected_a1i();
    let lib = lib_of("logic", bytes.clone());
    let a1i = index_of(&bytes, "a1i");
    assert_eq!(
        lib.stored_goals(a1i).err(),
        Some("the proof does not verify")
    );
    assert_eq!(lib.goals(a1i).err(), Some("the proof does not verify"));
    let proving = lib_of("proving", proving_bytes());
    let wtwice = index_of(&proving_bytes(), "wtwice");
    assert_eq!(
        proving.stored_goals(wtwice).err(),
        Some("it proves a syntax statement")
    );
    let ax = index_of(&proving_bytes(), "ax-mp");
    assert_eq!(
        proving.stored_goals(ax).err(),
        Some("an axiom has no proof")
    );
}
