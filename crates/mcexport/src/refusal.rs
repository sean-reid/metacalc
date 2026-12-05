//! The messages of every refusal after the files are read, each saying what to do.

use mcedit::{Error, Saved, Trial, ViolationKind};
use mcpack::mm::{Database, ProofError};

fn sym(db: &Database, sym: u32) -> &str {
    &db.syms[sym as usize].name
}

fn violation(db: &Database, v: &mcedit::Violation) -> String {
    let label = &db.stmt(v.assertion).label;
    let (x, y) = (sym(db, v.x), sym(db, v.y));
    match v.kind {
        ViolationKind::Shared => {
            format!("{label} needs two terms with no variable in common, but both hold {x}")
        }
        ViolationKind::Undeclared => {
            format!("{label} needs {x} and {y} disjoint, and the theorem declares no $d for them")
        }
    }
}

/// The model's refusal as a sentence. The distinct variable rules are named from the database.
pub fn error(e: &Error, db: &Database) -> String {
    match e {
        Error::Distinct(found) => {
            let list: Vec<String> = found.iter().map(|v| violation(db, v)).collect();
            format!("it breaks a distinct variable rule: {}", list.join("; "))
        }
        other => other.to_string(),
    }
}

/// Why saved bytes do not open. `library` is the checksum of the library given.
pub fn saved(why: &Saved, bytes: &[u8], library: u32, db: &Database) -> String {
    match why {
        Saved::Length => format!(
            "the AppVar's {} bytes do not match the steps its header counts. The calculator cuts the AppVar to its steps when Try is left, so a file saved before leaving does not open: leave Try, then save the AppVar again",
            bytes.len()
        ),
        Saved::Magic => {
            "the AppVar is not a saved proof: it does not start with MCTP".to_string()
        }
        Saved::Version => {
            "the AppVar was saved by another version of the app than this tool reads".to_string()
        }
        Saved::Library => {
            let theirs = match Trial::saved_library(bytes) {
                Some(sum) => format!("{sum:08x}"),
                None => "unknown".to_string(),
            };
            format!(
                "the proof was made with another library: it was saved against checksum {theirs} and the library given has {library:08x}; give the library the calculator holds"
            )
        }
        Saved::Sum => {
            "the AppVar's own checksum is wrong, so it is damaged; save it from the calculator again"
                .to_string()
        }
        Saved::Theorem => {
            "the AppVar names a theorem that is not a theorem of this library".to_string()
        }
        Saved::Tag(i) => format!(
            "step {} has a type the saved form does not define, so the AppVar is damaged",
            i + 1
        ),
        Saved::GroupMark => {
            "the first step does not start a group, so the AppVar is damaged".to_string()
        }
        Saved::Replay(i, why) => {
            format!("step {} does not replay: {}", i + 1, error(why, db))
        }
    }
}

/// Why a proof with no goal open cannot be exported.
pub fn unfinished(trial: &Trial, db: &Database) -> String {
    let status = trial.session().status();
    let metas = trial.session().store().unbound().count();
    let mut out = String::from("the proof has no goal open but is not finished");
    if metas > 0 {
        out.push_str(&format!(
            "\n{metas} unknowns have no value: the finish found no variable for them that breaks no distinct variable rule"
        ));
    }
    for v in &status.violations {
        out.push('\n');
        out.push_str(&violation(db, v));
    }
    if status.corrupt {
        out.push_str("\nthe proof could not be checked for distinct variable rules");
    }
    out
}

/// The reference verifier's rejection as a sentence.
pub fn rejected(e: ProofError) -> &'static str {
    match e {
        ProofError::NotATheorem => "the statement is not a theorem",
        ProofError::Incomplete => "the proof is incomplete",
        ProofError::UnknownLabel => "the proof names a label that does not exist",
        ProofError::InactiveHypothesis => "the proof names a hypothesis that is not active here",
        ProofError::MandatoryHypothesisInLabelList => {
            "the proof lists a mandatory hypothesis in its label list"
        }
        ProofError::MalformedCompressed => "the compressed proof is malformed",
        ProofError::BadBackReference => "the proof refers back to a step that does not exist",
        ProofError::StackUnderflow => "a step needs more hypotheses than the stack holds",
        ProofError::TypecodeMismatch => "a step has the wrong typecode",
        ProofError::HypothesisMismatch => "a hypothesis does not match what the step proves",
        ProofError::DisjointViolation => "a distinct variable rule is broken",
        ProofError::StackNotSingleton => "the proof does not leave exactly one statement",
        ProofError::WrongConclusion => "the proof ends in a statement other than the theorem",
    }
}
