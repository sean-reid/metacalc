//! Writes a proof made on the calculator's Try screen as the `$p` statement of its theorem.
//!
//! The proof is the AppVar `MPnnnn` that `mcsend --fetch` or TI Connect CE saved as a `.8xv` file.
//! Its steps are replayed by the editor model against the library's database, the model's finish
//! gives the unknowns left their variables, and the reference verifier checks the statement in
//! the database before it is written.

#[cfg(test)]
mod fixture;
mod refusal;
pub use mc8xv as tifile;
mod verify;

use clap::Parser;
use clap::error::ErrorKind;
use mcedit::{Catalog, Finished, Trial};
use mcpack::library;
use mcpack::mm::{self, Database, Grammar};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The statement was written.
pub const OK: u8 = 0;
/// The arguments are wrong.
pub const USAGE: u8 = 2;
/// A file cannot be read, is refused, or the output cannot be written.
pub const FILE: u8 = 3;
/// The proof is refused: its saved form, open goals or the finish.
pub const PROOF: u8 = 4;
/// The reference verifier rejects the statement.
pub const REJECTED: u8 = 5;

const EXITS: &str = "\
Exit codes:
  0  the statement was written
  2  the arguments are wrong, or -o is the .8xv, the library or the database
  3  a file cannot be read or is refused (the .8xv, the library, the database), or the output
     cannot be written
  4  the proof is refused: the saved form does not open or does not replay, the AppVar's name
     is for another theorem, goals are open, or the finish left unknowns or a broken rule
  5  the reference verifier rejects the statement in the database

On any failure nothing is written to standard output or to -o.";

/// Writes the `$p` statement of a proof saved from the calculator
///
/// The file is the variable file `mcsend --fetch` or TI Connect CE saves from the calculator,
/// holding the one AppVar MPnnnn of a proof saved on the calculator. The library and the database
/// are the library's .mclib and the .mm that `mcpack export` writes from it. Without --library the
/// one .mclib beside this program is used, and without --database the .mm with the library's name
/// beside the library. The proof is replayed, finished, and checked by the reference verifier in the database before the statement
/// is written to standard output or -o. The statement uses the labels of the database given, the
/// one `mcpack export` writes, so it goes into that file and not into set.mm.
#[derive(Parser)]
#[command(name = "mcexport", version, after_help = EXITS)]
struct Cli {
    /// The .8xv file holding the proof's AppVar
    file: PathBuf,
    /// The library the proof was made with, as NAME.mclib [default: the one beside this program]
    #[arg(long, value_name = "FILE")]
    library: Option<PathBuf>,
    /// The library's database, as `mcpack export` writes it [default: NAME.mm beside the library]
    #[arg(long, value_name = "FILE")]
    database: Option<PathBuf>,
    /// Where to write the statement, in place of standard output
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

#[derive(Debug)]
struct Refusal {
    code: u8,
    message: String,
}

fn file(message: impl Into<String>) -> Refusal {
    Refusal {
        code: FILE,
        message: message.into(),
    }
}

fn proof(message: impl Into<String>) -> Refusal {
    Refusal {
        code: PROOF,
        message: message.into(),
    }
}

fn usage(message: impl Into<String>) -> Refusal {
    Refusal {
        code: USAGE,
        message: message.into(),
    }
}

/// The library and database to read.
struct Inputs {
    library: PathBuf,
    database: PathBuf,
}

/// The one .mclib in the directory of this program, links followed.
fn bundled_library() -> Result<PathBuf, Refusal> {
    let exe = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .map_err(|e| {
            usage(format!(
                "cannot find this program's directory ({e}); pass --library"
            ))
        })?;
    let dir = exe.parent().unwrap_or(Path::new("."));
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| usage(format!("{}: {e}; pass --library", dir.display())))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "mclib") && p.is_file())
        .collect();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(usage(format!(
            "no .mclib file in {}; pass --library",
            dir.display()
        ))),
        n => Err(usage(format!(
            "{n} .mclib files in {}; pass --library",
            dir.display()
        ))),
    }
}

fn inputs(cli: &Cli) -> Result<Inputs, Refusal> {
    let library = match &cli.library {
        Some(path) => path.clone(),
        None => bundled_library()?,
    };
    let database = match &cli.database {
        Some(path) => path.clone(),
        None => library.with_extension("mm"),
    };
    Ok(Inputs { library, database })
}

fn read(path: &Path) -> Result<Vec<u8>, Refusal> {
    std::fs::read(path).map_err(|e| file(format!("{}: {e}", path.display())))
}

/// What the model exports, with the database it is checked in and written into.
struct Exported {
    db: Database,
    source: String,
    done: Finished,
}

/// Replays the proof in the file against the library and exports it with the model. Nothing is
/// written and the reference verifier has not looked at it.
fn model(cli: &Cli, inputs: &Inputs) -> Result<Exported, Refusal> {
    let bytes = read(&inputs.library)?;
    let source = library::export(&bytes).map_err(|e| {
        file(format!(
            "{}: it is not a library the kernel accepts, build it again with mcpack ({e})",
            inputs.library.display()
        ))
    })?;
    let crc = library::crc32(&bytes[8..]);
    let text = read(&inputs.database)?;
    if text != source.as_bytes() {
        return Err(file(format!(
            "{}: it is not the export of {}; write it with `mcpack export {} -o {}`",
            inputs.database.display(),
            inputs.library.display(),
            inputs.library.display(),
            inputs.database.display()
        )));
    }
    let db = mm::parse(text).map_err(|e| file(format!("{}: {e}", inputs.database.display())))?;
    let grammar = Grammar::new(&db, &[("|-", "wff")]).map_err(|e| {
        file(format!(
            "{}: it has no grammar the editor can use ({e})",
            inputs.library.display()
        ))
    })?;
    let catalog = Catalog::new(&db, &grammar, crc);

    let appvar = tifile::parse(&read(&cli.file)?)
        .map_err(|e| file(format!("{}: {e}", cli.file.display())))?;
    let (trial, _) =
        Trial::open(catalog.clone(), Trial::saved_steps(&appvar.data)).map_err(|e| match e {
            mcedit::Error::Saved(why) => proof(refusal::saved(&why, &appvar.data, crc, &db)),
            other => proof(format!(
                "the theorem cannot be started: {}",
                refusal::error(&other, &db)
            )),
        })?;
    let theorem = trial.session().theorem();
    if catalog.number(theorem) != Some(usize::from(appvar.number)) {
        return Err(proof(format!(
            "the AppVar is named {} but the proof in it is for {}, theorem {:04X}",
            appvar.name,
            db.stmt(theorem).label,
            catalog.number(theorem).unwrap_or_default()
        )));
    }
    let done = exported(&trial, &db)?;
    Ok(Exported { db, source, done })
}

/// Exports a trial whose steps replayed.
fn exported(trial: &Trial, db: &Database) -> Result<Finished, Refusal> {
    let open = trial.session().status().open;
    if !open.is_empty() {
        let mut message = format!(
            "the proof is not finished: {} {} open",
            open.len(),
            if open.len() == 1 {
                "goal is"
            } else {
                "goals are"
            }
        );
        for goal in open {
            let shown = trial.session().show_goal(goal);
            message.push('\n');
            message.push_str(&shown.unwrap_or_default());
        }
        return Err(proof(message));
    }
    if !trial.finished() {
        return Err(proof(refusal::unfinished(trial, db)));
    }
    trial.export().map_err(|e| proof(refusal::error(&e, db)))
}

/// Has the reference verifier check the statement in the database, then writes it to `out` or,
/// whole or not at all, to the file `output` names.
fn deliver(
    source: &str,
    db: &Database,
    done: &Finished,
    output: Option<&Path>,
    out: &mut dyn Write,
) -> Result<(), Refusal> {
    verify::check(source, db, done)?;
    let text = done.statement(db);
    match output {
        Some(path) => replace(path, &text),
        None => out
            .write_all(text.as_bytes())
            .map_err(|e| file(format!("standard output: {e}"))),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }
}

/// Refuses an output that is a file the command reads, before any file is opened.
fn distinct_output(cli: &Cli, inputs: &Inputs) -> Result<(), Refusal> {
    let Some(output) = cli.output.as_deref() else {
        return Ok(());
    };
    let inputs = [
        (&cli.file, "the .8xv file"),
        (&inputs.library, "the library"),
        (&inputs.database, "the database"),
    ];
    for (path, role) in inputs {
        if same_file(output, path) {
            return Err(Refusal {
                code: USAGE,
                message: format!(
                    "{}: -o is {role} the command reads ({}); give -o another file",
                    output.display(),
                    path.display()
                ),
            });
        }
    }
    Ok(())
}

/// Writes `text` to a new file beside `path` and renames it over `path`, so a failure leaves
/// whatever `path` held. A symlink at `path` is followed and stays a link, and a file it replaces
/// keeps its permissions.
fn replace(path: &Path, text: &str) -> Result<(), Refusal> {
    let failed = |e: std::io::Error| file(format!("{}: {e}", path.display()));
    let linked = std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    let target = if linked {
        std::fs::canonicalize(path).map_err(failed)?
    } else {
        path.to_path_buf()
    };
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let new = target.with_file_name(format!(".{name}.{}.new", std::process::id()));
    let mut handle = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&new)
        .map_err(failed)?;
    let written =
        handle
            .write_all(text.as_bytes())
            .and_then(|()| match std::fs::metadata(&target) {
                Ok(old) => handle.set_permissions(old.permissions()),
                Err(_) => Ok(()),
            });
    drop(handle);
    let renamed = written
        .and_then(|()| std::fs::rename(&new, &target))
        .map_err(failed);
    if renamed.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    renamed
}

/// Runs the command on `args`, the program name first, writing the statement to `out` or to the
/// file `-o` names and every message to `err`. Gives the exit code, which `--help` lists.
pub fn run<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            return match e.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
                    let _ = write!(out, "{}", e.render());
                    OK
                }
                _ => {
                    let _ = write!(err, "{}", e.render());
                    USAGE
                }
            };
        }
    };
    let written = inputs(&cli)
        .and_then(|found| distinct_output(&cli, &found).map(|()| found))
        .and_then(|found| model(&cli, &found))
        .and_then(|m| deliver(&m.source, &m.db, &m.done, cli.output.as_deref(), out));
    match written {
        Ok(()) => OK,
        Err(refusal) => {
            let _ = writeln!(err, "{}", refusal.message);
            refusal.code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{SRC, th1_done};
    use clap::CommandFactory;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mcexport-unit-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn a_proof_the_verifier_rejects_writes_nothing() {
        let (db, mut done) = th1_done();
        done.proof.pop();
        let dir = scratch("rejected");
        let old = dir.join("old.mm");
        let new = dir.join("new.mm");
        std::fs::write(&old, "kept\n").unwrap();
        for (target, existed) in [(&old, true), (&new, false)] {
            let mut out = Vec::new();
            let refused = deliver(SRC, &db, &done, Some(target), &mut out).unwrap_err();
            assert_eq!(refused.code, REJECTED);
            assert_eq!(
                refused.message,
                "the reference verifier rejects it: the proof does not leave exactly one statement (statement th1)"
            );
            assert!(out.is_empty());
            assert_eq!(target.exists(), existed);
        }
        assert_eq!(std::fs::read(&old).unwrap(), b"kept\n");
        let mut out = Vec::new();
        let refused = deliver(SRC, &db, &done, None, &mut out).unwrap_err();
        assert_eq!(refused.code, REJECTED);
        assert!(out.is_empty());
        assert_eq!(files(&dir), ["old.mm"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_proof_the_verifier_accepts_is_written_whole() {
        let (db, done) = th1_done();
        let statement = "  th1 $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.\n";
        let mut out = Vec::new();
        deliver(SRC, &db, &done, None, &mut out).unwrap();
        assert_eq!(out, statement.as_bytes());
        let dir = scratch("accepted");
        let target = dir.join("out.mm");
        std::fs::write(&target, "kept\n").unwrap();
        let mut out = Vec::new();
        deliver(SRC, &db, &done, Some(&target), &mut out).unwrap();
        assert!(out.is_empty());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), statement);
        assert_eq!(files(&dir), ["out.mm"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
