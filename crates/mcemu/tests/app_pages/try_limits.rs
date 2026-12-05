//! The two places where the calculator can show less than the model, counted over every goal of every theorem's own proof
//! and every assertion of the shipped libraries, on the host. The token builder holds the goal's tokens and its work stack
//! in 238 bytes (app/src/try_build.inc): a goal past that is drawn as the ellipsis row where the model draws it. The engine
//! refuses an assertion of more than 32 essential hypotheses (EG_LIBRARY) which the model lists and applies. They need the
//! built libraries and fail without them.

use crate::sweep_rig::*;
use crate::theorem_rig::lib_of;
use crate::try_prefixes::shape;
use mcedit::oracle::drive_with;
use mcedit::{Catalog, Head, TermId, Trial};
use mcpack::mm::{self, Grammar, Kind};
use mcui::expr::Expr;

/// The bytes the builder's tokens and work stack share.
const ROOM: usize = 238;

/// The builder run on a term: the tokens it makes and the most the tokens and the work stack hold together. A node's parts
/// are pushed as one byte each, or when the children are not in the order of the axiom's hypotheses (tt_permute) as a seek
/// of 3 bytes under the parts, a constant 1 byte and a child 3.
struct Build<'a, 'b> {
    trial: &'b Trial<'a>,
    tokens: usize,
    stack: usize,
    peak: usize,
}

impl Build<'_, '_> {
    fn push(&mut self, bytes: usize) {
        self.stack += bytes;
        self.peak = self.peak.max(self.tokens + self.stack);
    }

    fn child(&mut self, term: TermId) {
        let session = self.trial.session();
        let (store, db) = (session.store(), session.db());
        let Some(Head::App(syntax)) = store.head(term) else {
            self.tokens += 1;
            return;
        };
        let stmt = db.stmt(syntax);
        let kids = store.children(term);
        let parts: Vec<Option<usize>> = stmt.expr[1..]
            .iter()
            .map(|&sym| {
                db.syms[sym as usize]
                    .is_var
                    .then(|| {
                        stmt.frame
                            .hyps
                            .iter()
                            .position(|&h| db.stmt(h).expr[1] == sym)
                    })
                    .flatten()
            })
            .collect();
        let slots: Vec<usize> = parts.iter().flatten().copied().collect();
        let ordered = slots.iter().enumerate().all(|(k, &slot)| slot == k);
        let (seek, kid) = if ordered { (0, 1) } else { (3, 3) };
        self.push(seek + parts.iter().map(|p| p.map_or(1, |_| kid)).sum::<usize>());
        for part in &parts {
            match part {
                None => {
                    self.stack -= 1;
                    self.tokens += 1;
                }
                Some(slot) => {
                    self.stack -= kid;
                    self.child(kids[*slot]);
                }
            }
        }
        self.stack -= seek;
    }
}

/// The tokens the builder makes of `term`, and the most bytes its tokens and work stack hold together, the typecode's token
/// and the first child pushed.
fn built(trial: &Trial<'_>, term: TermId) -> (usize, usize) {
    let mut b = Build {
        trial,
        tokens: 1,
        stack: 0,
        peak: 1,
    };
    b.push(1);
    b.stack -= 1;
    b.child(term);
    (b.tokens, b.peak)
}

/// What a library's goals and assertions come to.
#[derive(Debug, PartialEq, Eq)]
pub struct Limits {
    /// Goals of the proofs, the most tokens of one, the most bytes of tokens and work stack, and how many pass `ROOM`.
    pub goals: usize,
    pub tokens: usize,
    pub held: usize,
    pub past_room: usize,
    /// The most essential hypotheses of an assertion, and the assertions with more than 32.
    pub hyps: usize,
    pub past_hyps: usize,
}

pub fn limits(name: &'static str) -> Limits {
    let sweep = Sweep::shipped(name);
    let lib = lib_of(sweep.built);
    let db = mm::parse(sweep.source.clone().into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(&db, &grammar, lib.crc());
    let mut out = Limits {
        goals: 0,
        tokens: 0,
        held: 0,
        past_room: 0,
        hyps: 0,
        past_hyps: 0,
    };
    for theorem in db.theorems() {
        if catalog.number(theorem).is_none()
            || db.syms[db.stmt(theorem).expr[0] as usize].name != "|-"
        {
            continue;
        }
        drive_with(&catalog, theorem, |trial: &mut Trial<'_>, goal| {
            let term = trial.session().goal(goal).expect("a goal").term;
            let (tokens, held) = built(trial, term);
            let expr = Expr::build(vec!["|-".into()], &shape(trial, term));
            assert_eq!(
                tokens,
                expr.tokens().len(),
                "the builder's tokens are the model's"
            );
            out.goals += 1;
            out.tokens = out.tokens.max(tokens);
            out.held = out.held.max(held);
            out.past_room += usize::from(held > ROOM);
        })
        .unwrap_or_else(|e| panic!("{}: {e:?}", db.stmt(theorem).label));
    }
    for n in 0..lib.len() {
        let id = catalog.assertion(n).expect("an assertion");
        let hyps = db
            .stmt(id)
            .frame
            .hyps
            .iter()
            .filter(|&&h| db.stmt(h).kind == Kind::Essential)
            .count();
        out.hyps = out.hyps.max(hyps);
        out.past_hyps += usize::from(hyps > 32);
    }
    println!("{name}: {out:?}");
    out
}

const fn lim(goals: usize, tokens: usize, held: usize, hyps: usize) -> Limits {
    Limits {
        goals,
        tokens,
        held,
        past_room: 0,
        hyps,
        past_hyps: 0,
    }
}

/// The goals are those the sweeps of try_proofs_ship.rs land on: ring's five shards add up to 19,614. Prop's are in pred's
/// and in ring's too. No goal comes near 238 bytes (the most is 169, in ring) and no assertion has more than 12 essential
/// hypotheses.
#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn goals_and_hypotheses_stay_inside_the_calculators_room() {
    assert_eq!(limits("prop"), lim(2474, 78, 78, 6));
    assert_eq!(limits("pred"), lim(4123, 78, 78, 6));
    assert_eq!(limits("ring"), lim(19_614, 148, 169, 12));
}
