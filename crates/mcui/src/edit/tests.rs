use super::*;
use mcedit::{Catalog, Trial};
use mcpack::mm::{self, Grammar};

const SRC: &str = "
$c ( ) -> wff |- setvar Q $.
$v ph ps ch x $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
vx $f setvar x $.
wi $a wff ( ph -> ps ) $.
${ $d x ph $. wq $a wff Q x ph $. $}
${
  min $e |- ph $.
  maj $e |- ( ph -> ps ) $.
  ax-mp $a |- ps $.
$}
${
  t.1 $e |- ph $.
  t.2 $e |- ( ph -> ps ) $.
  t $p |- ps $= ? $.
$}
";

fn editor() -> Editor {
    let db: &'static mm::Database =
        Box::leak(Box::new(mm::parse(SRC.as_bytes().to_vec()).unwrap()));
    let grammar: &'static Grammar<'static> =
        Box::leak(Box::new(Grammar::new(db, &[("|-", "wff")]).unwrap()));
    let catalog = Catalog::new(db, grammar, 1);
    let trial = Trial::start(catalog, db.find("t").unwrap()).unwrap();
    Editor {
        trial,
        lead: vec![PROVABLE.to_string()],
        replayed: 0,
        undone: 0,
        barred: HashMap::new(),
        listless: false,
    }
}

#[test]
fn a_proof_that_cannot_be_checked_is_not_finished() {
    let mut editor = editor();
    let db = editor.trial.session().db();
    let (ax_mp, min, maj) = (
        db.find("ax-mp").unwrap(),
        db.find("t.1").unwrap(),
        db.find("t.2").unwrap(),
    );
    editor.apply(0, ax_mp).unwrap();
    editor.close(1, min).unwrap();
    editor.close(2, maj).unwrap();
    assert!(editor.snap(None, None).finished);
    editor.trial.corrupt_metas();
    assert!(!editor.snap(None, None).finished);
}
