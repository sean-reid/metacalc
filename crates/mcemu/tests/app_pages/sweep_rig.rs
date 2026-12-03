//! What the sweeps over a whole library take from the model: the kind of every assertion Try opens on, and for each
//! theorem the steps of its own proof (as the model's driver takes them) that close a goal by a hypothesis, each with the
//! saved form of the proof up to it. A library is the shipped one of `MC_LIBRARIES` or the proofs fixture.

use crate::built::{Built, shipped};
use crate::theorem_rig::*;
use mcedit::oracle::drive_with;
use mcedit::{Act, Catalog, Trial};
use mcpack::mm::{self, Grammar};

/// The log holds 96 steps (304 bytes less the 16 of the header, 3 a step).
pub const LOG_STEPS: usize = 96;

/// A library with its source for the model's driver and the build of the app around it.
pub struct Sweep {
    pub name: &'static str,
    pub source: String,
    pub built: &'static Built,
}

impl Sweep {
    /// A shipped library of `MC_LIBRARIES`, the app built around it alone.
    pub fn shipped(name: &'static str) -> Sweep {
        let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
        let source = std::fs::read_to_string(format!("{dir}/{name}.mm")).expect("the source");
        Sweep {
            name,
            source,
            built: shipped(name),
        }
    }

    /// The proofs fixture, which the default suite has.
    pub fn fixture() -> Sweep {
        Sweep {
            name: "proofs",
            source: crate::fixture::proofs_source(),
            built: crate::list_rig::proofs_three(),
        }
    }

    /// The library of the Use tests: theorems whose conclusion is a hypothesis, which the proofs fixture has none of.
    pub fn uses() -> Sweep {
        Sweep {
            name: "uses",
            source: crate::fixture::custom_source(&crate::try_use::use_statements()),
            built: crate::try_use::built(),
        }
    }

    /// The stage that holds the whole library.
    pub fn stage(&self) -> usize {
        self.built.stages.len().saturating_sub(1)
    }

    pub fn len(&self) -> usize {
        lib_of(self.built).len()
    }
}

/// How Try meets each assertion of a library, by the model's order of refusals: an axiom (syntax axioms too), a
/// statement past a cap, a theorem of a syntax typecode, and the rest, which open the proving screen.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    pub axioms: usize,
    pub large: usize,
    pub syntax: usize,
    pub screens: usize,
    pub one_row: usize,
    pub two_rows: usize,
    pub folded: usize,
}

/// The kinds of assertions `numbers` of the library.
pub fn kinds(sweep: &Sweep, numbers: impl Iterator<Item = usize>) -> Kinds {
    let lib = lib_of(sweep.built);
    let db = mm::parse(sweep.source.clone().into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(&db, &grammar, lib.crc());
    let mut out = Kinds::default();
    for n in numbers {
        let id = catalog.assertion(n).expect("an assertion");
        if !lib.is_theorem(n) {
            out.axioms += 1;
        } else if !mcui::caps::within(&lib.statement(n).all()) {
            out.large += 1;
        } else if db.syms[db.stmt(id).expr[0] as usize].name != "|-" {
            out.syntax += 1;
        } else {
            let (rows, folded) = crate::try_screen::shape(&lib, n);
            out.screens += 1;
            out.one_row += usize::from(rows == 1);
            out.two_rows += usize::from(rows == 2);
            out.folded += usize::from(folded);
        }
    }
    out
}

/// One step of a theorem's own proof that closes a goal by a hypothesis.
pub struct Close {
    pub theorem: usize,
    /// The step's place in the proof, counted from 0.
    pub step: usize,
    /// The hypothesis's index among the theorem's essential hypotheses.
    pub hyp: usize,
    /// The model's saved form of the proof before the step, the goal the step closes on screen.
    pub prefix: Vec<u8>,
    /// The steps the saved form holds once the step is taken: the bytes after its 16 of header.
    pub after: Vec<u8>,
    /// Every step before it is a close too: the state Use alone reaches from a new proof.
    pub leading: bool,
}

/// What driving every theorem of a library found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// Theorems of a syntax typecode, which Try refuses and which are not driven.
    pub syntax: usize,
    /// Theorems the driver takes, and those it does not.
    pub driven: usize,
    pub undriven: usize,
    /// Driven theorems with at least one step that closes by a hypothesis, and the steps in all.
    pub with_closes: usize,
    pub closes: usize,
    /// Closes past the log's 96 steps: not kept, so not taken.
    pub past_log: usize,
    /// Closes the driver's finish took inside the group of an earlier step: no key makes them.
    pub in_group: usize,
    /// Closes with only closes before them, and the theorems that have one.
    pub leading: usize,
    pub with_leading: usize,
    /// The most steps a theorem's proof closes by hypothesis from its start, and the theorem.
    pub longest_run: usize,
    pub longest_run_theorem: usize,
    /// Steps of all driven proofs.
    pub steps: usize,
}

/// Every close of every theorem of the library whose saved form fits the log, with the tally of all.
pub fn closes(sweep: &Sweep) -> (Vec<Close>, Tally) {
    let db = mm::parse(sweep.source.clone().into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let catalog = Catalog::new(&db, &grammar, lib_of(sweep.built).crc());
    let (mut out, mut tally) = (Vec::new(), Tally::default());
    for theorem in db.theorems() {
        let Some(number) = catalog.number(theorem) else {
            continue;
        };
        if db.syms[db.stmt(theorem).expr[0] as usize].name != "|-" {
            tally.syntax += 1;
            continue;
        }
        let mut saves: Vec<(usize, Vec<u8>)> = Vec::new();
        let driven = drive_with(&catalog, theorem, |trial: &mut Trial<'_>, goal| {
            saves.push((trial.log().len(), trial.save(Some(goal))));
        });
        let Ok(driven) = driven else {
            tally.undriven += 1;
            continue;
        };
        tally.driven += 1;
        let log = driven.trial.log();
        tally.steps += log.len();
        let hyps = driven.trial.session().hypotheses();
        let (mut leading, mut found, mut run) = (true, 0, 0);
        for (i, logged) in log.iter().enumerate() {
            let Act::Close(h) = logged.step.act else {
                leading = false;
                continue;
            };
            if leading {
                run += 1;
            }
            tally.closes += 1;
            if i >= LOG_STEPS {
                tally.past_log += 1;
                continue;
            }
            let Some((_, prefix)) = saves.iter().find(|(len, _)| *len == i) else {
                tally.in_group += 1;
                continue;
            };
            found += 1;
            tally.leading += usize::from(leading);
            let hyp = hyps
                .iter()
                .position(|&(s, _)| s == h)
                .expect("a hypothesis");
            let mut after = prefix[16..].to_vec();
            after.push(logged.step.goal as u8 | 0x80);
            after.extend((0x4000 | hyp as u16).to_le_bytes());
            out.push(Close {
                theorem: number,
                step: i,
                hyp,
                prefix: prefix.clone(),
                after,
                leading,
            });
        }
        tally.with_closes += usize::from(found > 0);
        tally.with_leading += usize::from(run > 0);
        if run > tally.longest_run {
            tally.longest_run = run;
            tally.longest_run_theorem = number;
        }
    }
    (out, tally)
}
