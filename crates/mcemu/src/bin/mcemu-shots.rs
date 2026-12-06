//! Runs a key script against a built app on the stub OS and writes each shot as a PNG.

use mcemu::script;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: mcemu-shots [--scale N] [--labels FILE] APP.8xk SCRIPT OUTDIR";

const HELP: &str = "\
Installs APP.8xk on the stub OS, runs SCRIPT against it and writes OUTDIR/NAME.png for each shot:
the 96x64 screen inside a border of 2 LCD pixels, so 100x68 LCD pixels, each SCALE pixels square
(default 4), lit pixels dark on light, with a grid between LCD pixels from a scale of 4.

  --scale N      pixels per LCD pixel, 1 to 16
  --labels FILE  the build's label file; default is the .lab beside APP.8xk

Script, one step a line; # starts a comment and blank lines are skipped:
  KEY            tap the key once, in lower or upper case
  KEY N          tap it N times, N from 1 to 999; the app settles before each tap
  shot NAME      settle, then capture; NAME is [a-z0-9-]+ and unique in the script
  shot NAME after N idle
                 only on the line after a key line (comments, blanks and limit aside): the key is
                 held and released, scr_idle entries are counted from the release, the shot is
                 taken at the Nth, N from 1, and the step fails at once, naming the entries seen,
                 if the app is at rest before the Nth. The tap's own waits (the hold, the OS
                 forgetting the key) have fixed limits that limit does not change.
  limit T        the T-state limit of each wait from here on, T from 1 to 2147483647 (default
                 60000000)

Key names are the rigs' scancode constants of the mcemu tests (F1 to F5, ENTER, CLEAR, DOWN, LEFT,
RIGHT, UP, SECOND, MODE, LETTER, ONE) and the legend printed on every other key of the keypad:
2ND, ALPHA, 0 to 9, MATH, X^2, X^-1, SIN, COS, TAN, PRGM, ( and ), MUL (or *), DIV, ADD, SUB,
POWER, NEG, DOT, COMMA, DEL, VARS, STAT, APPS, XTON, STO, LN, LOG, GRAPH, TRACE, ZOOM, WINDOW and
Y=; the full list is KEYS in crates/mcemu/src/drive.rs.

The script is parsed before the machine is made, and a script with no shot line is refused. PNGs
are written only after the whole script ran. If writing fails, files of OUTDIR that were replaced
get their bytes back, the rest this tool made is removed, and so are the directories it made.

Exit codes:
  0  every shot written, or --help
  1  a run fault: a limit hit, the app left, a label missing or off the app's page (4000h to
     7FFFh), a file unreadable (the script too) or unwritable
  2  a usage fault, a script fault reported as SCRIPT:LINE: message, or a script with no shot
     line, reported as SCRIPT: message";

struct Args {
    scale: usize,
    labels: Option<PathBuf>,
    app: PathBuf,
    script: PathBuf,
    out: PathBuf,
}

fn parse_args(args: Vec<String>) -> Result<Option<Args>, String> {
    let (mut scale, mut labels, mut rest) = (4, None, Vec::new());
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            "--scale" => {
                let n = it.next().ok_or("--scale needs a number")?;
                scale = n
                    .parse()
                    .ok()
                    .filter(|n| (1..=16).contains(n))
                    .ok_or(format!("bad scale {n}: use 1 to 16"))?;
            }
            "--labels" => labels = Some(PathBuf::from(it.next().ok_or("--labels needs a file")?)),
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            _ => rest.push(PathBuf::from(arg)),
        }
    }
    let [app, script, out] = <[PathBuf; 3]>::try_from(rest).map_err(|rest| {
        format!(
            "expected APP.8xk SCRIPT OUTDIR, got {} arguments",
            rest.len()
        )
    })?;
    Ok(Some(Args {
        scale,
        labels,
        app,
        script,
        out,
    }))
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1).collect()) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}\n\n{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("mcemu-shots: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let name = args.script.display();
    let text = match std::fs::read_to_string(&args.script) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("mcemu-shots: {name}: {e}");
            return ExitCode::from(1);
        }
    };
    let lines = match script::parse(&text) {
        Ok(lines) => lines,
        Err(e) => {
            eprintln!("{name}:{e}");
            return ExitCode::from(2);
        }
    };
    if !lines
        .iter()
        .any(|l| matches!(l.step, script::Step::Shot { .. }))
    {
        eprintln!("mcemu-shots: {name}: the script has no shot line");
        return ExitCode::from(2);
    }
    let labels_path = args
        .labels
        .clone()
        .unwrap_or_else(|| args.app.with_extension("lab"));
    let loaded = std::fs::read(&args.app)
        .map_err(|e| format!("{}: {e}", args.app.display()))
        .and_then(|app| {
            std::fs::read_to_string(&labels_path)
                .map(|labels| (app, labels))
                .map_err(|e| format!("{}: {e}", labels_path.display()))
        });
    let (app, labels) = match loaded {
        Ok(files) => files,
        Err(message) => {
            eprintln!("mcemu-shots: {message}");
            return ExitCode::from(1);
        }
    };
    let shots = match script::run(&app, &labels, &lines, args.scale) {
        Ok(shots) => shots,
        Err(e) => {
            eprintln!("{name}:{e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = script::write(&args.out, &shots) {
        eprintln!("mcemu-shots: {}: {e}", args.out.display());
        return ExitCode::from(1);
    }
    for shot in &shots {
        println!("{}", args.out.join(format!("{}.png", shot.name)).display());
    }
    ExitCode::SUCCESS
}
