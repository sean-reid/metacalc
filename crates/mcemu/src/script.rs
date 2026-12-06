//! A key script for the app: parsing it, running it on the stub OS, and the PNG of each shot.

use crate::drive::{Count, Driver, Fail, Key, find_label, key_named};
use crate::{LCD_HEIGHT, LCD_WIDTH, Machine, STUB_ROM};
use mcglyph::{Bitmap, png};
use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The flash page the app is installed on, as the real OS enters it.
pub const BASE: u8 = 0x69;
/// The T-states each wait gets until a script says otherwise: a normal screen settles in far less.
pub const DEFAULT_LIMIT: u32 = 60_000_000;
/// The most a `limit` can say: a run is asked for its T-states as an i32.
pub const MAX_LIMIT: u32 = i32::MAX as u32;
/// The most times a key line can tap.
pub const MAX_REPEAT: u32 = 999;

/// One step of a script.
#[derive(Debug)]
pub enum Step {
    /// Taps the key `n` times.
    Key(&'static Key, u32),
    /// Settles, then captures the screen under `name`; with `after`, captures instead at that many
    /// entries of scr_idle after the release of the key on the line before.
    Shot { name: String, after: Option<u32> },
    /// The T-state limit of each wait from here on.
    Limit(u32),
}

/// A step and the line it is on, counted from 1.
#[derive(Debug)]
pub struct Line {
    pub number: usize,
    pub step: Step,
}

/// What is wrong with a script, and the line it is on.
#[derive(Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub line: usize,
    pub message: String,
}

impl ScriptError {
    fn at(line: usize, message: impl Into<String>) -> ScriptError {
        ScriptError {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.line, self.message)
    }
}

impl std::error::Error for ScriptError {}

fn count(word: &str, line: usize) -> Result<u32, ScriptError> {
    match word.parse::<u32>() {
        Ok(0) => Err(ScriptError::at(line, "a count is at least 1")),
        Ok(n) => Ok(n),
        Err(_) => Err(ScriptError::at(line, format!("bad count {word}"))),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn shot(
    words: &[&str],
    line: usize,
    seen: &mut HashMap<String, usize>,
    after_key: bool,
) -> Result<Step, ScriptError> {
    let name = *words
        .get(1)
        .ok_or_else(|| ScriptError::at(line, "shot needs a name"))?;
    if !valid_name(name) {
        return Err(ScriptError::at(
            line,
            format!("bad shot name {name}: use a-z, 0-9 and -"),
        ));
    }
    if let Some(first) = seen.insert(name.to_string(), line) {
        return Err(ScriptError::at(
            line,
            format!("shot name {name} is already used on line {first}"),
        ));
    }
    let after = match &words[2..] {
        [] => None,
        ["after", n, "idle"] => Some(count(n, line)?),
        ["after", _, "idle", extra, ..] => {
            return Err(ScriptError::at(
                line,
                format!("unexpected {extra} after idle"),
            ));
        }
        ["after", ..] => return Err(ScriptError::at(line, "after takes N idle")),
        [extra, ..] => {
            return Err(ScriptError::at(
                line,
                format!("unexpected {extra} after the name"),
            ));
        }
    };
    if after.is_some() && !after_key {
        return Err(ScriptError::at(
            line,
            "after N idle goes on the line after a key",
        ));
    }
    Ok(Step::Shot {
        name: name.to_string(),
        after,
    })
}

/// The steps of `text`, one a line, `#` starting a comment. Every fault names its line.
pub fn parse(text: &str) -> Result<Vec<Line>, ScriptError> {
    let mut lines = Vec::new();
    let mut seen = HashMap::new();
    for (i, raw) in text.lines().enumerate() {
        let number = i + 1;
        let words: Vec<&str> = raw
            .split('#')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        let Some(&first) = words.first() else {
            continue;
        };
        let step = match first {
            "shot" => {
                let after_key = matches!(
                    lines
                        .iter()
                        .rev()
                        .map(|l: &Line| &l.step)
                        .find(|s| !matches!(s, Step::Limit(_))),
                    Some(Step::Key(..))
                );
                shot(&words, number, &mut seen, after_key)?
            }
            "limit" => match &words[1..] {
                [] => return Err(ScriptError::at(number, "limit needs a number of T-states")),
                [t] => match count(t, number)? {
                    n if n > MAX_LIMIT => {
                        return Err(ScriptError::at(
                            number,
                            format!("a limit is at most {MAX_LIMIT} T-states"),
                        ));
                    }
                    n => Step::Limit(n),
                },
                [_, extra, ..] => {
                    return Err(ScriptError::at(
                        number,
                        format!("unexpected {extra} after the limit"),
                    ));
                }
            },
            name => {
                let key = key_named(name).ok_or_else(|| {
                    ScriptError::at(number, format!("unknown key or step {name}"))
                })?;
                match &words[1..] {
                    [] => Step::Key(key, 1),
                    [n] => match count(n, number)? {
                        n if n > MAX_REPEAT => {
                            return Err(ScriptError::at(
                                number,
                                format!("a count is at most {MAX_REPEAT}"),
                            ));
                        }
                        n => Step::Key(key, n),
                    },
                    [_, extra, ..] => {
                        return Err(ScriptError::at(
                            number,
                            format!("unexpected {extra} after the count"),
                        ));
                    }
                }
            }
        };
        lines.push(Line { number, step });
    }
    Ok(lines)
}

/// A captured screen: the name the script gave it and the bytes of its PNG.
pub struct Shot {
    pub name: String,
    pub png: Vec<u8>,
}

fn capture(m: &mut Machine, scale: usize) -> Vec<u8> {
    let lcd = m.lcd();
    let mut bitmap = Bitmap::new(LCD_WIDTH, LCD_HEIGHT);
    for y in 0..LCD_HEIGHT {
        for x in 0..LCD_WIDTH {
            bitmap.set(x, y, lcd.pixel(x, y));
        }
    }
    png::encode(&bitmap, scale)
}

/// The labels the run needs, found in `labels`, each an address of the app's page in bank A.
fn label(labels: &str, name: &str, line: usize) -> Result<u16, ScriptError> {
    let at = find_label(labels, name)
        .ok_or_else(|| ScriptError::at(line, format!("the label file has no {name}")))?;
    if !(0x4000..0x8000).contains(&at) {
        return Err(ScriptError::at(
            line,
            format!("the label {name} is ${at:04X}, outside the app's page at 4000h to 7FFFh"),
        ));
    }
    Ok(at)
}

fn boot(app: &[u8], labels: &str, line: usize) -> Result<Driver, ScriptError> {
    let wait = label(labels, "app_wait", line)?;
    let fail = |what: &str, e: &dyn fmt::Display| ScriptError::at(line, format!("{what}: {e}"));
    let mut m = Machine::new(STUB_ROM).map_err(|e| fail("the stub ROM", &e))?;
    m.install_app(app, BASE).map_err(|e| fail("the app", &e))?;
    m.launch(BASE).map_err(|e| fail("the app", &e))?;
    Ok(Driver::new(m, BASE, wait))
}

/// What the shot that follows a key counts after the key's release, and the line it is on: the
/// next step that is not a `limit`, when it has an `after`. `limit` is the one in force at the key,
/// and a `limit` between the key and the shot is the one the count gets.
fn counted(
    ahead: &[Line],
    labels: &str,
    mut limit: u32,
) -> Result<Option<(usize, Count)>, ScriptError> {
    for Line { number, step } in ahead {
        match step {
            Step::Limit(t) => limit = *t,
            Step::Shot { after: Some(n), .. } => {
                let at = label(labels, "scr_idle", *number)?;
                return Ok(Some((*number, Count { at, n: *n, limit })));
            }
            _ => break,
        }
    }
    Ok(None)
}

/// Runs `lines` on `app` installed on the stub OS, with the addresses of `labels`, and gives back
/// every shot at `scale` times the screen. Nothing is written; the first fault ends the run.
pub fn run(
    app: &[u8],
    labels: &str,
    lines: &[Line],
    scale: usize,
) -> Result<Vec<Shot>, ScriptError> {
    let mut driver: Option<Driver> = None;
    let mut limit = DEFAULT_LIMIT;
    let mut shots = Vec::new();
    for (i, Line { number, step }) in lines.iter().enumerate() {
        let at = |e: Fail| ScriptError::at(*number, e.to_string());
        if let Step::Limit(t) = step {
            limit = *t;
            continue;
        }
        if driver.is_none() {
            driver = Some(boot(app, labels, *number)?);
        }
        let d = driver.as_mut().expect("the machine was made above");
        match step {
            Step::Limit(_) => {}
            Step::Key(key, n) => {
                let caught = counted(&lines[i + 1..], labels, limit)?;
                for k in 0..*n {
                    let last = k + 1 == *n;
                    d.settle(limit).map_err(at)?;
                    let count = caught.filter(|_| last);
                    let line = |e: &Fail| match (e, count) {
                        (Fail::Settled { .. } | Fail::Missed { .. }, Some((line, _))) => line,
                        _ => *number,
                    };
                    d.tap(key, count.map(|(_, c)| c))
                        .map_err(|e| ScriptError::at(line(&e), e.to_string()))?;
                    if count.is_none() {
                        d.settle(limit).map_err(at)?;
                    }
                }
            }
            Step::Shot { name, after } => {
                if after.is_none() {
                    d.settle(limit).map_err(at)?;
                }
                shots.push(Shot {
                    name: name.clone(),
                    png: capture(&mut d.m, scale),
                });
            }
        }
    }
    Ok(shots)
}

/// Writes `NAME.png` into `dir` for every shot, making `dir` and the parents it needs if they are
/// not there. Every PNG is written under a temporary name first, a temporary left by an earlier
/// run being overwritten, and renamed once all are written. On any failure every file that was
/// there is back with its bytes, every file this call made is gone, and so are the directories it
/// made. A shot whose path is a directory is refused before anything is written.
pub fn write(dir: &Path, shots: &[Shot]) -> std::io::Result<()> {
    let mut made: Vec<&Path> = dir.ancestors().take_while(|d| !d.exists()).collect();
    made.retain(|d| !d.as_os_str().is_empty());
    std::fs::create_dir_all(dir)?;
    let paths: Vec<(PathBuf, PathBuf)> = shots
        .iter()
        .map(|s| {
            (
                dir.join(format!("{}.png", s.name)),
                dir.join(format!(".{}.png.tmp", s.name)),
            )
        })
        .collect();
    let (mut temps, mut placed) = (Vec::new(), Vec::new());
    let result = stage(shots, &paths, &mut temps, &mut placed);
    if result.is_err() {
        temps.iter().for_each(|p| drop(std::fs::remove_file(p)));
        for (path, was) in placed.iter().rev() {
            drop(match was {
                Some(bytes) => std::fs::write(path, bytes),
                None => std::fs::remove_file(path),
            });
        }
        made.iter().for_each(|d| drop(std::fs::remove_dir(d)));
    }
    result
}

/// A file this call put in place, and the bytes it replaced, if it replaced any.
type Placed = (PathBuf, Option<Vec<u8>>);

fn stage(
    shots: &[Shot],
    paths: &[(PathBuf, PathBuf)],
    temps: &mut Vec<PathBuf>,
    placed: &mut Vec<Placed>,
) -> std::io::Result<()> {
    if let Some((path, _)) = paths.iter().find(|(path, _)| path.is_dir()) {
        return Err(std::io::Error::other(format!(
            "{} is a directory",
            path.display()
        )));
    }
    for (shot, (_, temp)) in shots.iter().zip(paths) {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(temp)?;
        temps.push(temp.clone());
        file.write_all(&shot.png)?;
    }
    for (path, temp) in paths {
        let was = match std::fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        std::fs::rename(temp, path)?;
        placed.push((path.clone(), was));
        temps.retain(|t| t != temp);
    }
    Ok(())
}
