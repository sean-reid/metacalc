use mcpack::library::{PackError, decode, pack, pack_kernel};
use mcpack::mm::{self, Database, StmtId};
use std::path::Path;
use std::process::Command;

const HEAD: &str = "
$c |- wff ( ) -> A. Q $.
$v x ph ps $.
vx $f wff x $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
";

fn parse(body: &str) -> Database {
    mm::parse(format!("{HEAD}{body}").into_bytes()).expect("the source parses")
}

fn all(db: &Database) -> Vec<StmtId> {
    (0..db.stmts.len() as StmtId).collect()
}

/// The check runs only where trees are written.
fn packs_with_trees(db: &Database) {
    let bytes = pack(db, &all(db)).unwrap();
    assert!(has_trees(&bytes));
}

fn has_trees(bytes: &[u8]) -> bool {
    decode(bytes).unwrap().sections.unwrap().trees.is_some()
}

fn message(error: PackError) -> String {
    error.to_string()
}

const SYNTAX_PAIR: &str = "${ $d x ph $. wq $a wff Q x ph $. $}";

#[test]
fn a_syntax_axiom_with_a_mandatory_pair_is_refused_naming_it_and_the_variables() {
    let db = parse(SYNTAX_PAIR);
    let error = pack(&db, &all(&db)).unwrap_err();
    assert_eq!(
        error,
        PackError::SyntaxDistinct {
            axiom: "wq".into(),
            vars: ("x".into(), "ph".into())
        }
    );
    let text = message(error);
    assert!(text.contains("wq") && text.contains("x ph") && text.contains("does not check"));
}

#[test]
fn the_same_axiom_without_the_pair_packs() {
    let db = parse("wq $a wff Q x ph $.");
    packs_with_trees(&db);
}

#[test]
fn a_pair_on_a_theorem_or_a_logical_axiom_packs() {
    let db = parse(
        "${ $d x ph $. ax-1 $a |- ( ph -> A. x ph ) $. $}
         ${ $d x ph $. th $p |- ( ph -> A. x ph ) $= wph vx ax-1 $. $}
         wal $a wff A. x ph $.",
    );
    packs_with_trees(&db);
}

#[test]
fn a_pair_that_is_not_mandatory_for_the_axiom_packs() {
    let db = parse(
        "${ $d x ph $. wq $a wff Q ph $. $}
         ${ $d x ps $. we $a wff ( ph -> ps ) $. $}",
    );
    packs_with_trees(&db);
}

#[test]
fn a_library_without_the_sections_packs() {
    let db = parse(SYNTAX_PAIR);
    pack_kernel(&db, &all(&db)).unwrap();
    let no_grammar = mm::parse(
        b"$c wff Q $. $v x ph $. vx $f wff x $. wph $f wff ph $. ${ $d x ph $. wq $a wff Q x ph $. $}".to_vec(),
    )
    .unwrap();
    let bytes = pack(&no_grammar, &all(&no_grammar)).unwrap();
    assert!(!has_trees(&bytes));
}

fn pack_command(source: &str, name: &str) -> (Option<i32>, String, Option<Vec<u8>>) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let input = dir.join(format!("{name}.mm"));
    let output = dir.join(format!("{name}.mclib"));
    let _ = std::fs::remove_file(&output);
    std::fs::write(&input, format!("{HEAD}{source}\nok $a |- Q x ph $.\n")).unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_mcpack"))
        .arg("pack")
        .arg(&input)
        .arg("ok")
        .arg("-o")
        .arg(&output)
        .output()
        .expect("mcpack runs");
    let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
    (run.status.code(), stderr, std::fs::read(&output).ok())
}

#[test]
fn the_pack_command_refuses_with_the_axiom_and_the_variables_and_writes_nothing() {
    let (code, stderr, written) = pack_command(SYNTAX_PAIR, "syntax_dv_refused");
    assert_eq!(code, Some(1));
    assert_eq!(written, None);
    assert_eq!(
        stderr.trim(),
        "the syntax axiom wq has the distinct variable condition x ph, which the proof editor does not check; a library for the editor cannot carry it"
    );
}

#[test]
fn the_pack_command_packs_the_database_without_the_pair() {
    let (code, _, written) = pack_command("wq $a wff Q x ph $.", "syntax_dv_clean");
    assert_eq!(code, Some(0));
    assert!(has_trees(&written.unwrap()));
}
