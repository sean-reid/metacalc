use super::{REJECTED, Refusal, refusal};
use mcedit::Finished;
use mcedit::oracle::verify_spliced;
use mcpack::mm::Database;

/// Has the reference verifier check `done` as the theorem's proof in the database text. The text
/// is cut after the theorem: the theorems after it cannot depend on a proof, so they are not read.
pub(super) fn check(source: &str, db: &Database, done: &Finished) -> Result<(), Refusal> {
    let label = &db.stmt(done.theorem).label;
    verify_spliced(source, db, done).map_err(|e| Refusal {
        code: REJECTED,
        message: format!(
            "the reference verifier {} (statement {label})",
            refusal::failure(e)
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{SRC, th1_done};

    #[test]
    fn a_statement_the_verifier_accepts_passes() {
        let (db, done) = th1_done();
        assert_eq!(
            done.statement(&db),
            "  th1 $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.\n"
        );
        assert!(check(SRC, &db, &done).is_ok());
    }

    #[test]
    fn a_proof_the_verifier_rejects_is_refused_with_its_exit_code_and_reason() {
        let (db, mut done) = th1_done();
        done.proof = done.proof.split_off(2);
        assert_eq!(done.proof.len(), 1);
        let refused = check(SRC, &db, &done).unwrap_err();
        assert_eq!(refused.code, REJECTED);
        assert_eq!(
            refused.message,
            "the reference verifier rejects it: a step needs more hypotheses than the stack holds (statement th1)"
        );
        let (db, mut done) = th1_done();
        done.proof.pop();
        assert_eq!(done.proof.len(), 2);
        let refused = check(SRC, &db, &done).unwrap_err();
        assert_eq!(
            refused.message,
            "the reference verifier rejects it: the proof does not leave exactly one statement (statement th1)"
        );
    }

    #[test]
    fn a_database_the_statement_cannot_go_into_says_so() {
        let (db, done) = th1_done();
        let missing = SRC.replace("th1 $p", "th2 $p");
        let refused = check(&missing, &db, &done).unwrap_err();
        assert_eq!(refused.code, REJECTED);
        assert_eq!(
            refused.message,
            "the reference verifier cannot check it: the statement does not go into the database (the database has no such $p statement outside comments) (statement th1)"
        );
        let open = SRC.replace("wph ax-1 $.", "wph ax-1");
        let refused = check(&open, &db, &done).unwrap_err();
        assert_eq!(
            refused.message,
            "the reference verifier cannot check it: the statement does not go into the database (the statement in the database has no closing $.) (statement th1)"
        );
    }

    #[test]
    fn a_database_that_does_not_parse_with_the_statement_in_it_says_so() {
        let (db, done) = th1_done();
        let broken = SRC.replace("$v ph ps $.", "$v ph ps");
        let refused = check(&broken, &db, &done).unwrap_err();
        assert_eq!(refused.code, REJECTED);
        assert_eq!(
            refused.message,
            "the reference verifier cannot check it: the database with the statement in it does not parse (line 4: math symbol $f contains $) (statement th1)"
        );
    }
}
