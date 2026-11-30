mod support;

use mcedit::{
    Cap, Clash, Error, GoalId, MAX_CONDITIONS, MAX_FRAMES, MAX_VISITS, Store, TermId, Trial,
};
use mcpack::mm::{Database, Kind, Sym};
use std::collections::HashMap;
use support::{catalog, id, snapshot, start};

fn store(db: &Database) -> Store<'_> {
    let mut types: HashMap<Sym, Sym> = HashMap::new();
    for s in &db.stmts {
        if s.kind == Kind::Float {
            types.insert(s.expr[1], s.expr[0]);
        }
    }
    Store::new(db, types)
}

const HEAD: &str = "
$c ( ) -> -. wff |- setvar A. $.
$v ph ps ch x y z w $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
vx $f setvar x $.
vy $f setvar y $.
vz $f setvar z $.
vw $f setvar w $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
wal $a wff A. x ph $.
";

fn dv_db() -> String {
    format!(
        "{HEAD}
${{ $d x y z w $. dvk.1 $e |- ( A. x A. y ph -> A. z A. w ph ) $.
  dvk $a |- ( A. x A. y ph -> A. z A. w ph ) $. $}}
${{ $d x y z w $. t $p |- ( A. x A. y ph -> A. z A. w ph ) $= ? $. $}}
${{ $d x y z w $. u $p |- ( ph -> ph ) $= ? $. $}}
"
    )
}

#[test]
fn the_conditions_hold_192_and_refuse_the_193rd() {
    let cat = catalog(&dv_db());
    let mut t = start(&cat, "t");
    for step in 0..32 {
        let goal = t.session().goal_count() as GoalId - 1;
        assert_eq!(t.counts().conditions, 6 * step);
        t.apply(goal, id(&cat, "dvk")).unwrap();
    }
    assert_eq!(t.counts().conditions, MAX_CONDITIONS);
    assert_eq!(t.session().sizes().conditions, MAX_CONDITIONS);
    let goal = t.session().goal_count() as GoalId - 1;
    let before = snapshot(&t);
    assert_eq!(
        t.apply(goal, id(&cat, "dvk")),
        Err(Error::Cap(Cap::Conditions))
    );
    assert_eq!(snapshot(&t), before);
}

/// `n` unknowns, each bound to the negation of the next, the last one free. Returns them.
fn tower(s: &mut Store, db: &Database, n: usize, wide: bool) -> Vec<TermId> {
    let wff = db.syms.iter().position(|y| y.name == "wff").unwrap() as Sym;
    let metas: Vec<TermId> = (0..=n).map(|_| s.new_meta(wff)).collect();
    for k in 0..n {
        let next = metas[k + 1];
        let term = if wide {
            s.app(db.find("wi").unwrap(), &[next, next])
        } else {
            s.app(db.find("wn").unwrap(), &[next])
        };
        s.bind(meta_of(s, metas[k]), term).unwrap();
    }
    metas
}

fn meta_of(s: &Store, term: TermId) -> u32 {
    match s.head(term) {
        Some(mcedit::Head::Meta(m)) => m,
        _ => panic!("not an unbound unknown"),
    }
}

fn wff_db() -> Database {
    mcpack::mm::parse(HEAD.as_bytes().to_vec()).unwrap()
}

#[test]
fn unify_holds_32_frames_and_refuses_the_33rd() {
    let db = wff_db();
    let at = |depth: usize| {
        let mut s = store(&db);
        let a = tower(&mut s, &db, depth, false);
        let b = tower(&mut s, &db, depth, false);
        s.meter();
        let done = s.unify(a[0], b[0]);
        (done, s.frames(), s.visits())
    };
    // each level holds one frame a side while the terms below it are scanned
    let (done, frames, visits) = at(16);
    assert_eq!(done, Ok(()));
    assert_eq!(frames, MAX_FRAMES);
    assert_eq!(visits, 18);
    let (done, frames, _) = at(17);
    assert_eq!(done, Err(Clash::Limit));
    assert_eq!(frames, MAX_FRAMES + 2);
}

#[test]
fn a_scan_holds_2048_visits_and_refuses_the_2049th() {
    let db = wff_db();
    let wff = db.syms.iter().position(|y| y.name == "wff").unwrap() as Sym;
    let at = |depth: usize| {
        let mut s = store(&db);
        let tower = tower(&mut s, &db, depth, true);
        let free = s.new_meta(wff);
        s.meter();
        let done = s.bind(meta_of(&s, free), tower[0]);
        (done, s.visits(), s.over())
    };
    let (done, visits, over) = at(10);
    assert_eq!((done, visits, over), (Ok(()), 2047, false));
    let (done, visits, over) = at(11);
    assert_eq!(
        (done, visits, over),
        (Err(Clash::Limit), MAX_VISITS + 1, true)
    );
}

#[test]
fn an_unmetered_store_counts_and_refuses_nothing() {
    let db = wff_db();
    let mut s = store(&db);
    let a = tower(&mut s, &db, 40, false);
    let b = tower(&mut s, &db, 40, false);
    assert_eq!(s.unify(a[0], b[0]), Ok(()));
    assert_eq!(s.visits(), 0);
    assert!(!s.over());
}
