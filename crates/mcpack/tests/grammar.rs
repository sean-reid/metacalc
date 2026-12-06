use mcpack::mm::{self, Database, Grammar, GrammarError, StmtId, SyntaxError};
use std::path::{Path, PathBuf};
use std::process::Command;

const DB: &str = "
$c ( ) -> <- = T wff class setvar |- $.
$v p q x y A B $.
wp $f wff p $.
wq $f wff q $.
vx $f setvar x $.
vy $f setvar y $.
cA $f class A $.
cB $f class B $.
wi $a wff ( p -> q ) $.
wrev $a wff ( q <- p ) $.
cv $a class x $.
wceq $a wff A = B $.
wtru $a wff T $.
ax-rev $a |- ( ( p -> q ) <- x = y ) $.
${
  inf.1 $e |- ( p -> T ) $.
  inf.2 $e |- x = A $.
  inf $a |- q $.
$}
wth $p wff ( T -> p ) $= wtru wp wi $.
";

fn db(tail: &str) -> Database {
    mm::parse(format!("{DB}{tail}").into_bytes()).expect("database parses")
}

fn grammar(db: &Database) -> Grammar<'_> {
    Grammar::new(db, &[("|-", "wff")]).expect("grammar builds")
}

fn rpn(db: &Database, tree: &mm::Tree) -> String {
    let mut steps: Vec<StmtId> = Vec::new();
    tree.rpn(&mut steps);
    let labels: Vec<&str> = steps.iter().map(|&s| db.stmt(s).label.as_str()).collect();
    labels.join(" ")
}

#[test]
fn children_follow_hypothesis_order_not_reading_order() {
    let db = db("");
    let grammar = grammar(&db);
    let id = db.find("ax-rev").unwrap();
    let parsed = grammar.parse(id).expect("statement parses");
    assert!(parsed.hyps.is_empty());
    assert_eq!(
        rpn(&db, &parsed.conclusion),
        "vx cv vy cv wceq wp wq wi wrev"
    );
    assert_eq!(grammar.expr(&parsed.conclusion)[1..], db.stmt(id).expr[1..]);
}

#[test]
fn essential_hypotheses_parse_with_the_assertion() {
    let db = db("");
    let parsed = grammar(&db)
        .parse(db.find("inf").unwrap())
        .expect("statement parses");
    let hyps: Vec<String> = parsed.hyps.iter().map(|tree| rpn(&db, tree)).collect();
    assert_eq!(hyps, ["wp wtru wi", "vx cv cA wceq"]);
    assert_eq!(rpn(&db, &parsed.conclusion), "wq");
}

#[test]
fn a_syntax_theorem_parses_as_its_own_typecode() {
    let db = db("");
    let parsed = grammar(&db)
        .parse(db.find("wth").unwrap())
        .expect("statement parses");
    assert_eq!(rpn(&db, &parsed.conclusion), "wtru wp wi");
}

#[test]
fn an_expression_parses_through_the_floats_it_is_given() {
    let db = db("");
    let grammar = grammar(&db);
    let ax = db.find("ax-rev").unwrap();
    let floats: Vec<(mm::Sym, StmtId)> = db
        .stmt(ax)
        .frame
        .hyps
        .iter()
        .map(|&h| (db.stmt(h).expr[1], h))
        .collect();
    let whole = grammar.parse(ax).unwrap().conclusion;
    let alone = grammar.parse_expr(&db.stmt(ax).expr, &floats).unwrap();
    assert_eq!(alone, whole);
    let inner: Vec<mm::Sym> = db.stmt(db.find("wth").unwrap()).expr.clone();
    assert!(grammar.parse_expr(&inner, &floats).is_ok());
    assert_eq!(grammar.parse_expr(&inner, &[]), Err(SyntaxError::NoParse));
}

#[test]
fn a_shared_grammar_parses_like_a_borrowing_one_and_outlives_the_borrow() {
    let shared = std::rc::Rc::new(db(""));
    let grammar = Grammar::shared(shared.clone(), &[("|-", "wff")]).expect("grammar builds");
    let id = shared.find("ax-rev").unwrap();
    let borrowed = Grammar::new(&shared, &[("|-", "wff")]).unwrap();
    let want = rpn(&shared, &borrowed.parse(id).unwrap().conclusion);
    drop(borrowed);
    assert_eq!(rpn(&shared, &grammar.parse(id).unwrap().conclusion), want);
    let refused = Grammar::shared(shared, &[("|-", "nope")]);
    assert!(matches!(refused, Err(GrammarError::UnknownSymbol(_))));
}

fn parse_error(tail: &str, label: &str) -> SyntaxError {
    let db = db(tail);
    grammar(&db)
        .parse(db.find(label).unwrap())
        .expect_err("statement is refused")
}

#[test]
fn a_statement_outside_the_grammar_is_refused() {
    for body in ["( p -> )", "p q", "x", "( p -> q ) T"] {
        let tail = format!("odd $a |- {body} $.");
        assert_eq!(parse_error(&tail, "odd"), SyntaxError::NoParse, "{body}");
    }
}

#[test]
fn a_statement_with_two_readings_is_refused() {
    let tail = "wi2 $a wff ( q -> p ) $. two $a |- ( p -> T ) $.";
    assert_eq!(parse_error(tail, "two"), SyntaxError::Ambiguous);
}

#[test]
fn two_readings_of_a_subexpression_reach_the_whole_statement() {
    let tail = "wtru2 $a wff T $. inner $a |- ( ( p -> T ) <- q ) $.";
    assert_eq!(parse_error(tail, "inner"), SyntaxError::Ambiguous);
}

fn grammar_error(tail: &str, provable: &[(&str, &str)]) -> GrammarError {
    let db = db(tail);
    match Grammar::new(&db, provable) {
        Ok(_) => panic!("grammar built"),
        Err(e) => e,
    }
}

#[test]
fn unusable_syntax_axioms_are_named() {
    let wff = [("|-", "wff")];
    for (tail, error) in [
        (
            "bare $a wff p -> q $.",
            GrammarError::LeftRecursion("bare".into()),
        ),
        (
            "empty $a wff $.",
            GrammarError::UnsupportedRule("empty".into()),
        ),
        (
            "dup $a wff ( p = p ) $.",
            GrammarError::UnsupportedRule("dup".into()),
        ),
        (
            "${ cond.1 $e |- p $. cond $a wff ( p ) $. $}",
            GrammarError::UnsupportedRule("cond".into()),
        ),
    ] {
        assert_eq!(grammar_error(tail, &wff), error, "{tail}");
    }
    assert_eq!(
        grammar_error("", &[("|-", "formula")]),
        GrammarError::UnknownSymbol("formula".into())
    );
}

#[test]
fn each_grammar_error_is_a_sentence() {
    let wff = [("|-", "wff")];
    let say = |tail: &str, provable: &[(&str, &str)]| grammar_error(tail, provable).to_string();
    assert_eq!(
        say("", &[("|-", "formula")]),
        "the constant formula is not in the database"
    );
    assert_eq!(
        say("dup $a wff ( p = p ) $.", &wff),
        "the syntax axiom dup cannot be a grammar rule: its body is empty or repeats a variable, or it has a hypothesis that is not a variable of the body"
    );
    assert_eq!(
        say("bare $a wff p -> q $.", &wff),
        "the syntax axiom bare is left-recursive: it can begin with its own typecode before any constant"
    );
}

#[test]
fn left_recursion_through_another_typecode_is_found() {
    let tail = "
        $c term $.
        $v t $.
        tt $f term t $.
        tw $a term p = $.
        wt $a wff t <- $.
    ";
    assert!(matches!(
        grammar_error(tail, &[("|-", "wff")]),
        GrammarError::LeftRecursion(_)
    ));
}

fn mcpack(command: &str, database: &Path, roots: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_mcpack"))
        .arg(command)
        .arg(database)
        .args(roots)
        .output()
        .expect("mcpack runs");
    let text = |bytes| String::from_utf8(bytes).expect("output is text");
    (out.status.code(), text(out.stdout), text(out.stderr))
}

fn corpus(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(name)
}

fn unreadable_database(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let src = format!("{DB} odd $a |- ( p -> ) $. uses $p |- ( p -> ) $= wp odd $.");
    std::fs::write(&path, src).expect("database is written");
    path
}

#[test]
fn parse_command_counts_the_assertions_it_read() {
    let (code, out, _) = mcpack("parse", &corpus("demo0.mm"), &[]);
    assert_eq!(
        (code, out.as_str()),
        (Some(0), "8 assertions parsed, 0 failed\n")
    );
}

#[test]
fn parse_command_names_the_axiom_that_breaks_the_grammar() {
    let (code, out, err) = mcpack("parse", &corpus("miu.mm"), &[]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(
        err.contains("the syntax axiom we cannot be a grammar rule"),
        "{err}"
    );
}

#[test]
fn parse_command_names_each_statement_it_cannot_read() {
    let (code, out, err) = mcpack("parse", &unreadable_database("parse.mm"), &[]);
    assert_eq!(
        (code, out.as_str()),
        (Some(1), "10 assertions parsed, 2 failed\n")
    );
    assert_eq!(err, "odd: NoParse\nuses: NoParse\n");
}

#[test]
fn closure_command_names_the_statement_it_cannot_read() {
    let (code, out, err) = mcpack("closure", &unreadable_database("closure.mm"), &["uses"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.ends_with(": NoParse\n"), "{err}");
}
