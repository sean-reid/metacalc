use mcedit::{Catalog, Finished, Trial};
use mcpack::mm::{self, Database, Grammar};

pub const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
th1 $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.
";

/// The exported proof of th1 and the database it goes into.
pub fn th1_done() -> (Database, Finished) {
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
