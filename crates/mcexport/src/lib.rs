//! Writes a proof made on the calculator's Try screen as the `$p` statement of its theorem.
//!
//! The proof is the AppVar `MPnnnn` that TI Connect CE saved as a `.8xv` file. Its steps are
//! replayed by the editor model against the library's database, the model's finish gives the
//! unknowns left their variables, and the reference verifier checks the statement in the
//! database before it is written.

mod refusal;
pub mod tifile;

use clap::Parser;
use clap::error::ErrorKind;
use mcedit::{Catalog, GoalId, Trial};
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
  2  the arguments are wrong
  3  a file cannot be read or is refused (the .8xv, the library, the database), or the output
     cannot be written
  4  the proof is refused: the saved form does not open or does not replay, the AppVar's name
     is for another theorem, goals are open, or the finish left unknowns or a broken rule
  5  the reference verifier rejects the statement in the database

On any failure nothing is written to standard output or to -o.";

/// Writes the `$p` statement of a proof saved from the calculator
///
/// The file is the variable file TI Connect CE saves from the calculator's RAM, holding the one
/// AppVar MPnnnn that Try leaves. The library and the database are the library's .mclib and the
/// .mm that `mcpack export` writes from it. The proof is replayed, finished, and checked by the
/// reference verifier in the database before the statement is written to standard output or -o.
#[derive(Parser)]
#[command(name = "mcexport", version, after_help = EXITS)]
struct Cli {
    /// The .8xv file holding the proof's AppVar
    file: PathBuf,
    /// The library the proof was made with, as NAME.mclib
    #[arg(long, value_name = "FILE")]
    library: PathBuf,
    /// The library's database, as `mcpack export` writes it
    #[arg(long, value_name = "FILE")]
    database: PathBuf,
    /// Where to write the statement, in place of standard output
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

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

fn read(path: &Path) -> Result<Vec<u8>, Refusal> {
    std::fs::read(path).map_err(|e| file(format!("{}: {e}", path.display())))
}

/// Replays the proof in the file against the library and gives the statement that replaces the
/// theorem's. Nothing is written.
fn statement(cli: &Cli) -> Result<String, Refusal> {
    let bytes = read(&cli.library)?;
    let exported =
        library::export(&bytes).map_err(|e| file(format!("{}: {e}", cli.library.display())))?;
    let crc = library::crc32(&bytes[8..]);
    let text = read(&cli.database)?;
    if text != exported.as_bytes() {
        return Err(file(format!(
            "{}: it is not the export of {}; write it with `mcpack export {} -o {}`",
            cli.database.display(),
            cli.library.display(),
            cli.library.display(),
            cli.database.display()
        )));
    }
    let source = exported;
    let db = mm::parse(text).map_err(|e| file(format!("{}: {e}", cli.database.display())))?;
    let grammar = Grammar::new(&db, &[("|-", "wff")]).map_err(|e| {
        file(format!(
            "{}: the syntax axioms do not form a usable grammar: {e}",
            cli.database.display()
        ))
    })?;
    let catalog = Catalog::new(&db, &grammar, crc);

    let appvar = tifile::parse(&read(&cli.file)?)
        .map_err(|e| file(format!("{}: {e}", cli.file.display())))?;
    let (trial, _) = Trial::open(catalog.clone(), &appvar.data).map_err(|e| match e {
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
    finish(&trial, &db, &source)
}

/// Exports a trial whose steps replayed, and has the verifier check the statement.
fn finish(trial: &Trial, db: &Database, source: &str) -> Result<String, Refusal> {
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
            let shown = trial.session().show_goal(goal as GoalId);
            message.push('\n');
            message.push_str(&shown.unwrap_or_default());
        }
        return Err(proof(message));
    }
    if !trial.finished() {
        return Err(proof(refusal::unfinished(trial, db)));
    }
    let done = trial.export().map_err(|e| proof(refusal::error(&e, db)))?;
    check(source, db, &done)?;
    Ok(done.statement(db))
}

/// Has the reference verifier check `done` as the theorem's proof in the database text, cut at
/// the theorem. The theorems after it cannot depend on a proof, so they are not read.
fn check(source: &str, db: &Database, done: &mcedit::Finished) -> Result<(), Refusal> {
    use mcedit::oracle::{Failure, verify_spliced};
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
    let written = statement(&cli).and_then(|text| match &cli.output {
        Some(path) => {
            std::fs::write(path, text).map_err(|e| file(format!("{}: {e}", path.display())))
        }
        None => out
            .write_all(text.as_bytes())
            .map_err(|e| file(format!("standard output: {e}"))),
    });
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
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }
}
