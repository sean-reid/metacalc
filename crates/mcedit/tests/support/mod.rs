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
        "{goals:#?}\ncounts {:?}\nsizes {:?}\nstatus {:?}\nbytes {:?}\nunbound {:?}",
        trial.counts(),
        s.sizes(),
        s.status(),
        trial.save(None),
        s.store().unbound().collect::<Vec<_>>()
    )
}

/// Saved bytes for `theorem` with `steps`, each a goal byte (80h on the first of a group) and a
/// word, the sum written.
pub fn forge(cat: &Catalog, theorem: &str, steps: &[(u8, u16)]) -> Vec<u8> {
    let mut bytes = b"MCTP\x01".to_vec();
    bytes.extend(LIBRARY.to_le_bytes());
    bytes.extend((cat.number(id(cat, theorem)).unwrap() as u16).to_le_bytes());
    bytes.push(0xff);
    bytes.extend((steps.len() as u16).to_le_bytes());
    bytes.extend([0, 0]);
    for &(goal, word) in steps {
        bytes.push(goal);
        bytes.extend(word.to_le_bytes());
    }
    let sum = bytes[..14]
        .iter()
        .chain(&bytes[16..])
        .fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
    bytes
}

/// The number of `label` in its catalog, as a step's word holds it.
pub fn number(cat: &Catalog, label: &str) -> u16 {
    cat.number(id(cat, label)).unwrap() as u16
}
