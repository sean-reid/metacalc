use super::{REJECTED, Refusal, refusal};
use mcedit::Finished;
use mcedit::oracle::{Failure, verify_spliced};
use mcpack::mm::Database;

/// Has the reference verifier check `done` as the theorem's proof in the database text. The text
/// is cut after the theorem: the theorems after it cannot depend on a proof, so they are not read.
pub(super) fn check(source: &str, db: &Database, done: &Finished) -> Result<(), Refusal> {
    let label = &db.stmt(done.theorem).label;
    verify_spliced(source, db, done).map_err(|e| {
        let why = match e {
            Failure::Rejected(e) => format!("rejects it: {}", refusal::rejected(e)),
            other => format!("cannot check it: {other:?}"),
        };
        Refusal {
            code: REJECTED,
            message: format!("the reference verifier {why} (statement {label})"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcedit::{Catalog, Trial};
    use mcpack::mm::{self, Grammar};

    const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
th1 $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.
";

    /// The exported proof of th1 and the database it goes into.
    fn exported() -> (Database, Finished) {
        let db = mm::parse(SRC.as_bytes().to_vec()).unwrap();
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&db, &grammar, 0);
        let theorem = db.find("th1").unwrap();
        let mut trial = Trial::start(catalog, theorem).unwrap();
        trial.apply(0, db.find("ax-1").unwrap()).unwrap();
        let done = trial.export().unwrap();
        drop(trial);
        (db, done)
    }

    #[test]
    fn a_statement_the_verifier_accepts_passes() {
        let (db, done) = exported();
        assert_eq!(
            done.statement(&db),
            "  th1 $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.\n"
        );
        assert!(check(SRC, &db, &done).is_ok());
    }

    #[test]
    fn a_proof_the_verifier_rejects_is_refused_with_its_exit_code_and_reason() {
        let (db, mut done) = exported();
        done.proof = done.proof.split_off(2);
        assert_eq!(done.proof.len(), 1);
        let refused = check(SRC, &db, &done).unwrap_err();
        assert_eq!(refused.code, REJECTED);
        assert_eq!(
            refused.message,
            "the reference verifier rejects it: a step needs more hypotheses than the stack holds (statement th1)"
        );
        let (db, mut done) = exported();
        done.proof.pop();
        assert_eq!(done.proof.len(), 2);
        let refused = check(SRC, &db, &done).unwrap_err();
        assert_eq!(
            refused.message,
            "the reference verifier rejects it: the proof does not leave exactly one statement (statement th1)"
        );
    }
}
