use mcedit::oracle::splice;
use mcedit::{Error, Saved};
use mcpack::mm::SyntaxError;

#[test]
fn a_statement_that_does_not_parse_says_why_in_words() {
    assert_eq!(
        Error::Syntax(SyntaxError::NoParse).to_string(),
        "its statement does not parse: no syntax axiom of the grammar builds it"
    );
    assert_eq!(
        Error::Syntax(SyntaxError::Ambiguous).to_string(),
        "its statement does not parse: the grammar builds it in more than one way"
    );
}

#[test]
fn every_saved_refusal_is_a_sentence_of_its_own() {
    let all = [
        (
            Saved::Length,
            "its length does not match the steps its header counts",
        ),
        (Saved::Magic, "it does not start with MCTP"),
        (Saved::Version, "it was saved by another version of the app"),
        (Saved::Library, "it was made with another library"),
        (Saved::Sum, "its checksum is wrong, so it is damaged"),
        (
            Saved::Theorem,
            "it names a theorem that is not in this library",
        ),
        (
            Saved::Tag(2),
            "step 3 has a type the saved form does not define, so it is damaged",
        ),
        (
            Saved::GroupMark,
            "the first step does not start a group, so it is damaged",
        ),
        (
            Saved::Replay(0, Box::new(Error::NoSuchGoal)),
            "step 1 does not replay: the step names a goal the proof does not have",
        ),
    ];
    for (why, sentence) in all {
        assert_eq!(why.to_string(), sentence);
        assert_eq!(
            Error::Saved(why).to_string(),
            format!("the saved proof does not open: {sentence}")
        );
    }
}

#[test]
fn a_statement_that_cannot_be_spliced_says_why_in_words() {
    let missing = splice("$( no theorem $)\n", "th", "th $p x $= y $.\n").unwrap_err();
    assert_eq!(
        missing.to_string(),
        "the database has no such $p statement outside comments"
    );
    let open = splice("th $p x $= y\n", "th", "th $p x $= z $.\n").unwrap_err();
    assert_eq!(
        open.to_string(),
        "the statement in the database has no closing $."
    );
}
