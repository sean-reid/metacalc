use mcedit::Catalog;
use mcpack::mm::{self, Grammar};

const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${
  id.1 $e |- ph $.
  id $p |- ph $= id.1 $.
$}
";

#[test]
fn assertions_are_numbered_in_database_order() {
    let db = mm::parse(SRC.as_bytes().to_vec()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let cat = Catalog::new(&db, &grammar, 0);
    let labels = ["wi", "ax-1", "id"];
    assert_eq!(cat.assertion_count(), 3);
    for (n, label) in labels.iter().enumerate() {
        let id = db.find(label).unwrap();
        assert_eq!(cat.number(id), Some(n), "{label}");
        assert_eq!(cat.assertion(n), Some(id), "{label}");
    }
    for label in ["wph", "wps", "id.1"] {
        assert_eq!(cat.number(db.find(label).unwrap()), None, "{label}");
    }
    assert_eq!(cat.assertion(3), None);
}
