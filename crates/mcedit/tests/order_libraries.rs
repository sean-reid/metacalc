//! The candidate order section of the shipped libraries against the model's order. MCEDIT_LIBRARIES
//! names the directory of the built libraries and their exports; run them through
//! scripts/require-tests.sh with --release and --ignored.

use mcedit::Catalog;
use mcpack::library::{self, CHILD_LONG, CHILD_NONE, CHILD_VARIABLE};
use mcpack::mm::{self, Grammar, Kind};

#[derive(Debug, Default)]
struct Tally {
    entries: usize,
    runs: usize,
    bare: usize,
    one_child: usize,
    no_child: usize,
    long: usize,
}

fn run(name: &str) -> Tally {
    let dir = std::env::var("MCEDIT_LIBRARIES").expect("MCEDIT_LIBRARIES names the libraries");
    let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).unwrap();
    let bytes = std::fs::read(format!("{dir}/{name}.mclib")).unwrap();
    let db = mm::parse(src.clone().into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let cat = Catalog::new(&db, &grammar, library::crc32(src.as_bytes()));
    let lib = library::decode(&bytes).unwrap();
    assert_eq!(lib.assertions.len(), cat.assertion_count(), "{name}");
    let sections = lib.sections.expect("sections");
    let trees = sections.trees.expect("trees");
    let order = sections.candidate_order.expect("a candidate order section");
    assert!(order.entries.len() > 700, "{name}: {}", order.entries.len());

    let number = |id| cat.number(id).unwrap();
    let model: Vec<usize> = cat.section().iter().map(|&id| number(id)).collect();
    let stored: Vec<usize> = order.entries.iter().map(|e| e.number as usize).collect();
    assert_eq!(stored, model, "{name}: the order");

    let tops = trees.syntax.len();
    assert_eq!(order.starts.len(), tops + 1, "{name}");
    let start = |s: usize| order.starts[s] as usize;
    let mut tally = Tally::default();
    for (s, axiom) in trees.syntax.iter().enumerate() {
        let top = cat.assertion(axiom.assertion).unwrap();
        let (run, bare) = cat.runs(Some(top));
        let want: Vec<usize> = run.iter().map(|&id| number(id)).collect();
        assert_eq!(stored[start(s)..start(s + 1)], want, "{name}: run {s}");
        let bare: Vec<usize> = bare.iter().map(|&id| number(id)).collect();
        assert_eq!(stored[start(tops)..], bare, "{name}: bare run beside {s}");
        tally.runs += usize::from(!want.is_empty());
    }
    let (none, bare) = cat.runs(None);
    assert!(none.is_empty());
    assert_eq!(bare.len(), order.entries.len() - start(tops), "{name}");
    tally.bare = bare.len();
    assert!(tally.bare > 0 && tally.runs > 0, "{name}: {tally:?}");

    let index = |stmt| {
        trees
            .syntax
            .iter()
            .position(|a| cat.assertion(a.assertion) == Some(stmt))
            .unwrap()
    };
    let code = |child: &mm::Tree| match db.stmt(child.stmt).kind {
        Kind::Float => CHILD_VARIABLE,
        _ => index(child.stmt).min(CHILD_LONG as usize) as u8,
    };
    for (entry, &id) in order.entries.iter().zip(cat.section()) {
        let conclusion = &cat.parsed(id).unwrap().conclusion;
        let children = if db.stmt(conclusion.stmt).kind == Kind::Float {
            &[][..]
        } else {
            &conclusion.children[..]
        };
        let want = |at: usize| children.get(at).map_or(CHILD_NONE, |c| code(c));
        let label = &db.stmt(id).label;
        assert_eq!((entry.c1, entry.c2), (want(0), want(1)), "{name} {label}");
        tally.entries += 1;
        tally.one_child += usize::from(children.len() == 1);
        tally.no_child += usize::from(children.is_empty());
        tally.long += usize::from(entry.c1 == CHILD_LONG || entry.c2 == CHILD_LONG);
    }
    assert!(
        tally.one_child > 0 && tally.no_child > 0,
        "{name}: {tally:?}"
    );
    println!("{name}: {tally:?}, {tops} syntax axioms");
    tally
}

#[test]
#[ignore = "needs the built libraries; run through scripts/require-tests.sh"]
fn prop() {
    run("prop");
}

#[test]
#[ignore = "needs the built libraries; run through scripts/require-tests.sh"]
fn pred() {
    run("pred");
}

#[test]
#[ignore = "needs the built libraries; run through scripts/require-tests.sh"]
fn ring() {
    run("ring");
}
