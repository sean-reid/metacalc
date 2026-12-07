use clap::{ArgGroup, Parser};
use mcsend::calculator::{describe_apps, is_proof_name};
use mcsend::error::Error;
use mcsend::fetch::{Selection, check_dir, describe, fetch_proofs, list_proofs};
use mcsend::progress::Progress;
use mcsend::session::Session;
use mcsend::tifile::App;
use mcsend::transfer::{Sent, transfer};
use mcsend::usb::UsbTransport;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const EXIT_CODES: &str = "Exit codes:
  0  done; a send that ends \"not confirmed\" also exits 0, so read the last line
  1  failed
  2  the arguments were wrong";

/// Sends a signed Flash App (.8xk) to a TI-84 Plus or TI-84 Plus Silver Edition over its USB port,
/// or fetches the proofs saved on it as .8xv files
///
/// Quit TI Connect CE first, then plug the calculator's own USB port into this computer. Delete
/// an app of the same name from the calculator's memory menu before sending.
#[derive(Parser)]
#[command(
    version,
    after_help = EXIT_CODES,
    group(ArgGroup::new("action").required(true).args(["app", "apps", "proofs", "fetch", "fetch_all"])),
    group(ArgGroup::new("fetching").args(["fetch", "fetch_all"]))
)]
struct Cli {
    /// The app to send
    app: Option<PathBuf>,
    /// List the apps installed on the calculator and send nothing
    #[arg(long)]
    apps: bool,
    /// List the saved proofs on the calculator and fetch nothing
    #[arg(long)]
    proofs: bool,
    /// Fetch the saved proof NAME, MP and four hex digits as in MP0008, and write NAME.8xv
    #[arg(long, value_name = "NAME", value_parser = proof_name)]
    fetch: Option<String>,
    /// Fetch every saved proof, each to NAME.8xv
    #[arg(long)]
    fetch_all: bool,
    /// The directory the fetched files go in, which must exist; the current directory if omitted
    #[arg(long, value_name = "DIR", requires = "fetching")]
    dir: Option<PathBuf>,
    /// Replace a fetched file that exists
    #[arg(long, requires = "fetching")]
    overwrite: bool,
    /// Seconds to wait for the calculator on each packet; the listings that confirm a send wait
    /// 15 for each packet at most
    #[arg(long, value_name = "SECONDS", default_value_t = 120, value_parser = clap::value_parser!(u64).range(1..=3600))]
    timeout: u64,
    /// Print every raw packet in hex on stderr, with the payload of parameter data masked
    #[arg(long)]
    trace: bool,
}

fn connect(cli: &Cli) -> Result<Session<UsbTransport>, Error> {
    let mut session = Session::new(UsbTransport::open()?, Duration::from_secs(cli.timeout));
    if cli.trace {
        session.trace_to(Box::new(std::io::stderr()));
    }
    Ok(session)
}

fn proof_name(text: &str) -> Result<String, String> {
    let name = text.to_ascii_uppercase();
    if is_proof_name(&name) {
        Ok(name)
    } else {
        Err("a saved proof is named MP and four hex digits, as in MP0008".to_string())
    }
}

fn list(cli: &Cli) -> Result<String, Error> {
    let mut session = connect(cli)?;
    session.begin()?;
    let apps = mcsend::calculator::installed_apps(&mut session)?;
    Ok(describe_apps(&apps))
}

fn proofs(cli: &Cli) -> Result<String, Error> {
    Ok(describe(&list_proofs(&mut connect(cli)?)?))
}

/// What `--fetch` and `--fetch-all` ask for and where the files go, or None for any other action.
fn fetch_plan(cli: &Cli) -> Option<(Selection, PathBuf)> {
    let selection = match (&cli.fetch, cli.fetch_all) {
        (Some(name), _) => Selection::One(name.clone()),
        (None, true) => Selection::All,
        (None, false) => return None,
    };
    Some((
        selection,
        cli.dir.clone().unwrap_or_else(|| PathBuf::from(".")),
    ))
}

fn fetch(cli: &Cli, selection: &Selection, dir: &Path) -> Result<(), Error> {
    check_dir(dir)?;
    let mut session = connect(cli)?;
    fetch_proofs(
        &mut session,
        selection,
        dir,
        cli.overwrite,
        &mut std::io::stdout(),
    )
}

/// What to print once the command has succeeded, if anything.
fn run(cli: &Cli) -> Result<Option<String>, Error> {
    if cli.proofs {
        return proofs(cli).map(Some);
    }
    if let Some((selection, dir)) = fetch_plan(cli) {
        return fetch(cli, &selection, &dir).map(|()| None);
    }
    let Some(path) = &cli.app else {
        return list(cli).map(Some);
    };
    let file = std::fs::read(path).map_err(|e| Error::File(format!("{}: {e}", path.display())))?;
    let app = App::parse(&file)?;
    let mut session = connect(cli)?;
    let started = Instant::now();
    let stdout = std::io::stdout();
    let mut progress = Progress::new(stdout.lock(), stdout.is_terminal(), app.page_count());
    let result = transfer(&mut session, &app, &mut progress, &mut std::io::stdout());
    progress.finish();
    let note = match result? {
        Sent::Confirmed => String::new(),
        Sent::NotConfirmed(reason) => {
            format!(", not confirmed: {reason}; check the calculator's APPS menu")
        }
    };
    let secs = started.elapsed().as_secs();
    Ok(Some(format!(
        "sent {}, {} pages, in {}m{:02}s{note}",
        app.name,
        app.page_count(),
        secs / 60,
        secs % 60
    )))
}

fn main() -> ExitCode {
    match run(&Cli::parse()) {
        Ok(line) => {
            if let Some(line) = line {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Cli, fetch_plan};
    use clap::error::ErrorKind;
    use clap::{CommandFactory, Parser};
    use mcsend::fetch::Selection;
    use std::path::PathBuf;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("mcsend").chain(args.iter().copied()))
    }

    fn kind(args: &[&str]) -> ErrorKind {
        parse(args).err().expect("the arguments are refused").kind()
    }

    #[test]
    fn help_lists_the_exit_codes_and_says_an_unconfirmed_send_exits_0() {
        let help = Cli::command().render_long_help().to_string();
        for line in [
            "  0  done; a send that ends \"not confirmed\" also exits 0, so read the last line",
            "  1  failed",
            "  2  the arguments were wrong",
        ] {
            assert!(help.contains(line), "{line}");
        }
    }

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn exactly_one_action_is_required() {
        assert_eq!(kind(&[]), ErrorKind::MissingRequiredArgument);
        assert_eq!(
            kind(&["--timeout", "5"]),
            ErrorKind::MissingRequiredArgument
        );
        for args in [
            &["app.8xk"][..],
            &["--apps"],
            &["--proofs"],
            &["--fetch", "MP0008"],
            &["--fetch-all"],
        ] {
            assert!(parse(args).is_ok(), "{args:?}");
        }
    }

    #[test]
    fn the_actions_exclude_each_other() {
        let actions: [&[&str]; 5] = [
            &["app.8xk"],
            &["--apps"],
            &["--proofs"],
            &["--fetch", "MP0008"],
            &["--fetch-all"],
        ];
        let mut pairs = 0;
        for (i, a) in actions.iter().enumerate() {
            for b in &actions[i + 1..] {
                let args: Vec<&str> = a.iter().chain(b.iter()).copied().collect();
                assert_eq!(kind(&args), ErrorKind::ArgumentConflict, "{args:?}");
                pairs += 1;
            }
        }
        assert_eq!(pairs, 10);
    }

    #[test]
    fn dir_and_overwrite_need_a_fetch() {
        for args in [
            &["--dir", "d", "--proofs"][..],
            &["--overwrite", "--proofs"],
            &["--dir", "d", "--apps"],
            &["--overwrite", "app.8xk"],
            &["--dir", "d", "app.8xk"],
        ] {
            assert_eq!(kind(args), ErrorKind::MissingRequiredArgument, "{args:?}");
        }
        let cli = parse(&["--fetch", "MP0008", "--dir", "d", "--overwrite"]).unwrap();
        assert_eq!(cli.dir.as_deref(), Some(std::path::Path::new("d")));
        assert!(cli.overwrite);
        let cli = parse(&["--fetch-all", "--overwrite"]).unwrap();
        assert!(cli.overwrite && cli.dir.is_none());
        assert!(parse(&["--fetch-all", "--dir", "d"]).is_ok());
    }

    #[test]
    fn timeout_and_trace_go_with_every_action() {
        let cli = parse(&["--proofs", "--timeout", "7", "--trace"]).unwrap();
        assert_eq!((cli.timeout, cli.trace), (7, true));
        let cli = parse(&["--fetch", "MP0008", "--timeout", "9"]).unwrap();
        assert_eq!((cli.timeout, cli.trace), (9, false));
    }

    #[test]
    fn a_proof_name_is_mp_and_four_hex_digits_in_either_case() {
        let name = |text: &str| parse(&["--fetch", text]).map(|cli| cli.fetch.unwrap());
        assert_eq!(name("MP0008").unwrap(), "MP0008");
        assert_eq!(name("mp00af").unwrap(), "MP00AF");
        assert_eq!(name("MP06aF").unwrap(), "MP06AF");
        for bad in ["MP008", "MP00080", "XP0008", "MP00G8", "", "0008"] {
            let e = name(bad).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::ValueValidation, "{bad}");
            assert!(
                e.to_string()
                    .contains("a saved proof is named MP and four hex digits, as in MP0008"),
                "{bad}: {e}"
            );
        }
    }

    #[test]
    fn the_selection_and_the_directory_come_from_the_flags() {
        let plan = |args: &[&str]| fetch_plan(&parse(args).unwrap());
        assert_eq!(
            plan(&["--fetch", "MP0008"]),
            Some((Selection::One("MP0008".into()), PathBuf::from(".")))
        );
        assert_eq!(
            plan(&["--fetch-all", "--dir", "d"]),
            Some((Selection::All, PathBuf::from("d")))
        );
        assert_eq!(plan(&["--proofs"]), None);
        assert_eq!(plan(&["--apps"]), None);
        assert_eq!(plan(&["app.8xk"]), None);
    }
}
