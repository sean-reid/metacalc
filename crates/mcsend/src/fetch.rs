//! Reads the proofs saved on the calculator and writes each as a `.8xv` file. Beyond the link's
//! own setup it sends the directory request and the variable request, nothing that changes the
//! calculator.

use crate::calculator::{self, Proof};
use crate::error::Error;
use crate::message::{
    ATTR_ARCHIVED, ATTR_VAR_SIZE, ATTR_VERSION, archived_flag, be_number, parse_var_header,
    request_var,
};
use crate::packet::vtype;
use crate::session::Session;
use crate::text::show;
use crate::transport::Transport;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Which saved proofs to fetch.
#[derive(Debug, PartialEq, Eq)]
pub enum Selection {
    One(String),
    All,
}

/// An AppVar as the calculator sent it.
#[derive(Debug, PartialEq, Eq)]
pub struct Variable {
    /// The size the header gave, which counts the AppVar's own size word.
    pub size: usize,
    pub archived: bool,
    pub version: u8,
    /// The bytes after the AppVar's size word.
    pub data: Vec<u8>,
}

/// One line for each proof, or a line that says there are none.
pub fn describe(proofs: &[Proof]) -> String {
    if proofs.is_empty() {
        return "no saved proofs".to_string();
    }
    let lines: Vec<String> = proofs
        .iter()
        .map(|p| {
            let place = if p.archived { "archive" } else { "RAM" };
            format!("{}  {} bytes  {place}", p.name, p.size)
        })
        .collect();
    lines.join("\n")
}

/// Checks the model and lists the saved proofs on a fresh link.
pub fn list_proofs<T: Transport>(session: &mut Session<T>) -> Result<Vec<Proof>, Error> {
    calculator::identify(session)?;
    session.begin()?;
    calculator::saved_proofs(session)
}

fn unreadable(name: &str) -> impl Fn(Error) -> Error + '_ {
    move |e| match e {
        Error::Calculator(code) => Error::Unreadable {
            code,
            name: name.to_string(),
        },
        other => other,
    }
}

/// Fetches one AppVar on a fresh link.
pub fn fetch_variable<T: Transport>(
    session: &mut Session<T>,
    name: &str,
) -> Result<Variable, Error> {
    session.reconnect()?;
    session.begin()?;
    session.send_virtual(vtype::VAR_REQUEST, &request_var(name), &mut |_| {})?;
    let header = parse_var_header(
        &session
            .expect(vtype::VAR_HEADER)
            .map_err(unreadable(name))?,
    )?;
    if header.name != name {
        return Err(Error::Protocol(format!(
            "asked for {name} and the calculator sent {}",
            show(&header.name)
        )));
    }
    let attr = |id: u16| {
        header
            .attrs
            .iter()
            .find(|a| a.id == id)
            .and_then(|a| a.value.as_deref())
    };
    let size = attr(ATTR_VAR_SIZE)
        .filter(|v| v.len() == 4)
        .and_then(be_number)
        .ok_or_else(|| Error::Protocol(format!("the header of {name} gives no size")))?;
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    if size < 2 {
        return Err(Error::Protocol(format!(
            "{name} is {size} bytes, too few for the AppVar's own size word"
        )));
    }
    let archived = archived_flag(attr(ATTR_ARCHIVED));
    let version = attr(ATTR_VERSION)
        .filter(|v| v.len() == 4)
        .map_or(0, |v| v[3]);
    let content = session
        .expect(vtype::VAR_CONTENT)
        .map_err(unreadable(name))?;
    if content.len() < size {
        return Err(Error::Protocol(format!(
            "the header of {name} says {size} bytes and the content holds {}",
            content.len()
        )));
    }
    let word = usize::from(u16::from_le_bytes([content[0], content[1]]));
    if word != size - 2 {
        return Err(Error::Protocol(format!(
            "the size word of {name} says {word} bytes and its header leaves {}",
            size - 2
        )));
    }
    Ok(Variable {
        size,
        archived,
        version,
        data: content[2..size].to_vec(),
    })
}

/// The `.8xv` file for a fetched AppVar, read back before it is trusted.
pub fn file_of(name: &str, variable: &Variable) -> Result<Vec<u8>, Error> {
    let file = mc8xv::write_appvar_as(name, &variable.data, variable.version, variable.archived)
        .map_err(|e| Error::Protocol(format!("{name}: {e}")))?;
    mc8xv::parse(&file)
        .map_err(|e| Error::Protocol(format!("{name}: the file built from the reply: {e}")))?;
    Ok(file)
}

/// Fails unless `dir` is a directory.
pub fn check_dir(dir: &Path) -> Result<(), Error> {
    if dir.is_dir() {
        return Ok(());
    }
    let why = if dir.exists() {
        "is not a directory"
    } else {
        "no such directory"
    };
    Err(Error::File(format!("{}: {why}", dir.display())))
}

fn target(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.8xv"))
}

fn exists(path: &Path) -> Error {
    Error::File(format!(
        "{} exists; pass --overwrite to replace it",
        path.display()
    ))
}

/// Writes `bytes` to a temporary file in `dir` and publishes it as `NAME.8xv`, so a failure
/// leaves nothing new and keeps whatever the target held. Without `overwrite` an existing target
/// is refused; on a filesystem without hard links, one that appears just before the rename is
/// replaced.
pub fn publish(dir: &Path, name: &str, bytes: &[u8], overwrite: bool) -> Result<(), Error> {
    let path = target(dir, name);
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let at = |p: &Path| {
        let p = p.display().to_string();
        move |e: std::io::Error| Error::File(format!("{p}: {e}"))
    };
    let mut handle = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(at(&temp))?;
    let written = handle.write_all(bytes).and_then(|()| handle.sync_all());
    drop(handle);
    let result = written.map_err(at(&temp)).and_then(|()| {
        if overwrite {
            return std::fs::rename(&temp, &path).map_err(at(&path));
        }
        match std::fs::hard_link(&temp, &path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(exists(&path)),
            Err(_) if std::fs::symlink_metadata(&path).is_ok() => Err(exists(&path)),
            Err(_) => std::fs::rename(&temp, &path).map_err(at(&path)),
        }
    });
    let _ = std::fs::remove_file(&temp);
    result
}

/// Fetches the chosen proofs into `dir`, one file each in the calculator's order, and says on
/// `out` what it wrote. Files written before a failure stay. Without `overwrite` it refuses,
/// before it requests anything, if any of the files exists.
pub fn fetch_proofs<T: Transport>(
    session: &mut Session<T>,
    selection: &Selection,
    dir: &Path,
    overwrite: bool,
    out: &mut dyn Write,
) -> Result<(), Error> {
    check_dir(dir)?;
    let proofs = list_proofs(session)?;
    let chosen: Vec<&Proof> = match selection {
        Selection::All if proofs.is_empty() => return Err(Error::NoProofs),
        Selection::All => proofs.iter().collect(),
        Selection::One(name) => {
            let found = proofs.iter().find(|p| &p.name == name);
            vec![found.ok_or_else(|| Error::NoSuchProof {
                name: name.clone(),
                have: proofs.iter().map(|p| p.name.clone()).collect(),
            })?]
        }
    };
    if !overwrite {
        for proof in &chosen {
            let path = target(dir, &proof.name);
            if std::fs::symlink_metadata(&path).is_ok() {
                return Err(exists(&path));
            }
        }
    }
    for proof in chosen {
        let variable = fetch_variable(session, &proof.name)?;
        let file = file_of(&proof.name, &variable)?;
        publish(dir, &proof.name, &file, overwrite)?;
        let path = target(dir, &proof.name);
        let _ = writeln!(
            out,
            "fetched {}, {} bytes, to {}",
            proof.name,
            variable.size,
            path.display()
        );
    }
    Ok(())
}
