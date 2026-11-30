#![allow(dead_code)]

use mcedit::{Catalog, GoalId, Trial};
use mcpack::mm::{self, Database, Grammar, StmtId};
use std::rc::Rc;

pub const LIBRARY: u32 = 0x0a0b_0c0d;

/// A catalog over `src`, which lives for the rest of the test run.
pub fn catalog(src: &str) -> Rc<Catalog<'static>> {
    let db: &'static Database = Box::leak(Box::new(
        mm::parse(src.as_bytes().to_vec()).expect("fixture parses"),
    ));
    let grammar: &'static Grammar<'static> = Box::leak(Box::new(
        Grammar::new(db, &[("|-", "wff")]).expect("grammar builds"),
    ));
    Catalog::new(db, grammar, LIBRARY)
}

pub fn id(cat: &Catalog, label: &str) -> StmtId {
    cat.db
        .find(label)
        .unwrap_or_else(|| panic!("no label {label}"))
}

pub fn start<'a>(cat: &Rc<Catalog<'a>>, theorem: &str) -> Trial<'a> {
    Trial::start(cat.clone(), id(cat, theorem)).expect("the theorem starts")
}

/// Everything a trial holds that a screen or the engine could see.
pub fn snapshot(trial: &Trial) -> String {
    let s = trial.session();
    let goals: Vec<String> = (0..s.goal_count() as GoalId)
        .map(|g| format!("{g}: {:?} {:?}", s.show_goal(g), s.goal(g).unwrap().state))
        .collect();
    format!(
        "{goals:#?}\ncounts {:?}\nstatus {:?}\nbytes {:?}\nunbound {:?}",
        trial.counts(),
        s.status(),
        trial.save(None),
        s.store().unbound().collect::<Vec<_>>()
    )
}
