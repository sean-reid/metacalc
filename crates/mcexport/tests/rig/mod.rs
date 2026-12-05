#![allow(dead_code)]

use mcedit::{Catalog, Trial};
use mcexport::tifile::write_appvar;
use mcpack::library;
use mcpack::mm::{self, Database, Grammar};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A small propositional database. `axv` and `axd` are axioms nobody could believe; they let a
/// theorem be proved in one line while the proofs under test take other routes.
pub const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps ch th $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${
  min $e |- ph $.
  maj $e |- ( ph -> ps ) $.
  ax-mp $a |- ps $.
$}
${
  mpd.1 $e |- ( ph -> ( ps -> ch ) ) $.
  mpd.2 $e |- ( ph -> ps ) $.
  mpd $a |- ( ph -> ch ) $.
$}
${
  a1i.1 $e |- ph $.
  a1i $p |- ( ps -> ph ) $= wph wps wph wi a1i.1 wph wps ax-1 ax-mp $.
$}
id $p |- ( ph -> ph ) $= wph wph wph wi wph wph wph wph wi ax-1 wph wph ax-1 mpd $.
axv $a |- ( ph -> ps ) $.
${
  $d ps ch $.
  ax.1 $e |- ( ps -> ch ) $.
  ax $a |- ( ph -> ph ) $.
$}
${
  $d ps ch $.
  t $p |- ( ph -> ph ) $= wph wps wch wps wch axv ax $.
$}
tn $p |- ( ph -> ph ) $= wph wph axv $.
${
  $d ph ps $.
  axd $a |- ( ph -> ps ) $.
$}
w $p |- ( ph -> ph ) $= wph wph axv $.
last $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.
";

pub const A1I: &str = "  a1i $p |- ( ps -> ph ) $= f.0 f.1 f.0 wi a1i.e1 f.0 f.1 ax-1 ax-mp $.\n";
pub const A1I_STEPS: [(u32, &str); 3] = [(0, "ax-mp"), (2, "ax-1"), (1, "a1i.e1")];

/// A library packed from `src` and the database it exports to, in a directory of their own.
pub struct Rig {
    pub dir: PathBuf,
    pub library: PathBuf,
    pub database: PathBuf,
    pub mclib: Vec<u8>,
    pub text: String,
    pub crc: u32,
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

impl Rig {
    pub fn new(src: &str) -> Rig {
        let db = mm::parse(src.as_bytes().to_vec()).expect("the database parses");
        let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("the grammar builds");
        let roots: Vec<_> = (0..db.stmts.len() as u32)
            .filter(|&id| db.stmt(id).kind.is_assertion())
            .collect();
        let kept = mm::closure(&db, &grammar, &roots).expect("the closure builds");
        Rig::packed(&db, &kept)
    }

    /// A library of every statement of `src`, for a database with no grammar.
    pub fn without_grammar(src: &str) -> Rig {
        let db = mm::parse(src.as_bytes().to_vec()).expect("the database parses");
        assert!(Grammar::new(&db, &[("|-", "wff")]).is_err());
        let kept: Vec<_> = (0..db.stmts.len() as u32).collect();
        Rig::packed(&db, &kept)
    }

    fn packed(db: &Database, kept: &[u32]) -> Rig {
        let dir = std::env::temp_dir().join(format!(
            "mcexport-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mclib = library::pack(db, kept).expect("the library packs");
        let text = library::export(&mclib).expect("the library exports");
        let (library, database) = (dir.join("test.mclib"), dir.join("test.mm"));
        std::fs::write(&library, &mclib).unwrap();
        std::fs::write(&database, &text).unwrap();
        let crc = library::crc32(&mclib[8..]);
        Rig {
            dir,
            library,
            database,
            mclib,
            text,
            crc,
        }
    }

    /// The number of `label` among the library's assertions.
    pub fn number(&self, label: &str) -> u16 {
        self.with(|db, catalog| catalog.number(db.find(label).unwrap()).unwrap() as u16)
    }

    /// Runs `f` on the database the library exports to and a catalog over it.
    pub fn with<T>(&self, f: impl FnOnce(&Database, &Rc<Catalog>) -> T) -> T {
        let db = mm::parse(self.text.clone().into_bytes()).unwrap();
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&db, &grammar, self.crc);
        f(&db, &catalog)
    }

    /// The bytes a trial on `theorem` saves after `steps`, each a goal and an assertion or, for a
    /// close, a hypothesis.
    pub fn saved(&self, theorem: &str, steps: &[(u32, &str)]) -> Vec<u8> {
        self.with(|db, catalog| {
            let mut trial = Trial::start(catalog.clone(), db.find(theorem).unwrap()).unwrap();
            for &(goal, label) in steps {
                let id = db.find(label).unwrap();
                if db.stmt(id).kind == mm::Kind::Essential {
                    trial.close(goal, id).unwrap();
                } else {
                    trial.apply(goal, id).unwrap();
                }
            }
            trial.save(None)
        })
    }

    /// A .8xv file holding `bytes` in the AppVar MPnnnn with the number of `theorem`.
    pub fn appvar(&self, theorem: &str, bytes: &[u8]) -> Vec<u8> {
        self.appvar_named(self.number(theorem), bytes)
    }

    pub fn appvar_named(&self, number: u16, bytes: &[u8]) -> Vec<u8> {
        write_appvar(&format!("MP{number:04X}"), bytes).unwrap()
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub struct Ran {
    pub code: u8,
    pub out: String,
    pub err: String,
}

pub fn run(args: &[&str]) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = mcexport::run(
        std::iter::once("mcexport").chain(args.iter().copied()),
        &mut out,
        &mut err,
    );
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

pub fn text(path: &Path) -> String {
    path.display().to_string()
}

pub fn go(rig: &Rig, file: &Path, extra: &[&str]) -> Ran {
    let mut args = vec![
        text(file),
        "--library".into(),
        text(&rig.library),
        "--database".into(),
        text(&rig.database),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run(&args)
}

/// The exit code and message of a refusal, with nothing on standard output and the `-o` path
/// absent, or as it was when it existed.
pub fn refused(rig: &Rig, file: &Path, code: u8, message: &str) {
    refused_with(rig, &rig.library, &rig.database, file, code, message);
}

pub fn refused_with(
    rig: &Rig,
    library: &Path,
    database: &Path,
    file: &Path,
    code: u8,
    message: &str,
) {
    let out = rig.dir.join("out.mm");
    let _ = std::fs::remove_file(&out);
    let args = |extra: &[&str]| {
        let mut args = vec![
            text(file),
            "--library".into(),
            text(library),
            "--database".into(),
            text(database),
        ];
        args.extend(extra.iter().map(|s| s.to_string()));
        args
    };
    let call = |args: &[String]| run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    let ran = call(&args(&[]));
    assert_eq!(ran.err, format!("{message}\n"));
    assert_eq!((ran.code, ran.out.as_str()), (code, ""));
    let to = text(&out);
    let ran = call(&args(&["-o", &to]));
    assert_eq!(ran.err, format!("{message}\n"));
    assert_eq!((ran.code, ran.out.as_str()), (code, ""));
    assert!(!out.exists(), "-o was created");
    std::fs::write(&out, "kept\n").unwrap();
    let ran = call(&args(&["--output", &to]));
    assert_eq!(ran.err, format!("{message}\n"));
    assert_eq!((ran.code, ran.out.as_str()), (code, ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "kept\n");
}

/// `proof` is the AppVar's bytes saved for `theorem`, written to a file named for it.
pub fn file_of(rig: &Rig, theorem: &str, proof: &[u8]) -> PathBuf {
    rig.write("proof.8xv", &rig.appvar(theorem, proof))
}
