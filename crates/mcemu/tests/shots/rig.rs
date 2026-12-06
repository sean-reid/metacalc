//! Running the binary on a script in a directory of its own, and what it left behind.

use crate::built::Built;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const BIN: &str = env!("CARGO_BIN_EXE_mcemu-shots");

/// The checked-in sample script.
pub const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/shots/a1i.shots");

pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// An empty directory under the target's, named for the test.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("shots-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `built` written as `metacalc.8xk` beside its `metacalc.lab`, in a scratch directory named `name`.
pub fn install(name: &str, built: &Built) -> PathBuf {
    let dir = scratch(name);
    std::fs::write(dir.join("metacalc.8xk"), &built.file).unwrap();
    std::fs::write(dir.join("metacalc.lab"), &built.labels).unwrap();
    dir.join("metacalc.8xk")
}

pub fn run<S: AsRef<OsStr>>(args: &[S]) -> Out {
    let out = Command::new(BIN)
        .args(args)
        .output()
        .expect("the binary runs");
    Out {
        code: out.status.code().expect("the binary exits"),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// Every file under `dir` with its bytes, by relative path; `None` when `dir` is not there.
pub fn snapshot(dir: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    fn walk(root: &Path, dir: &Path, into: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                into.push((format!("{name}/"), Vec::new()));
                walk(root, &path, into);
            } else {
                into.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    if !dir.exists() {
        return None;
    }
    let mut files = Vec::new();
    walk(dir, dir, &mut files);
    files.sort();
    Some(files)
}

/// What a run of the binary on `text` did, and the output directory before and after.
pub struct Ran {
    pub out: Out,
    pub script: PathBuf,
    pub before: Option<Vec<(String, Vec<u8>)>>,
    pub after: Option<Vec<(String, Vec<u8>)>>,
}

/// Runs `mcemu-shots` on `text` as the script, `app` as the app, `extra` options first, with the output
/// directory made and holding a file of its own when `kept` is set, and not there when it is not.
pub fn run_script(name: &str, text: &str, app: &Path, extra: &[&str], kept: bool) -> Ran {
    let ran = run_script_with(name, text, app, extra, |out_dir| {
        if kept {
            std::fs::create_dir(out_dir).unwrap();
            std::fs::write(out_dir.join("keep.txt"), b"mine").unwrap();
        }
    });
    assert_eq!(
        ran.before.is_some(),
        kept,
        "the setup is what the test says"
    );
    ran
}

/// `run_script` with the output directory's path handed to `prepare` first, to make what the test
/// wants there.
pub fn run_script_with(
    name: &str,
    text: &str,
    app: &Path,
    extra: &[&str],
    prepare: impl FnOnce(&Path),
) -> Ran {
    let dir = scratch(name);
    let script = dir.join("test.shots");
    std::fs::write(&script, text).unwrap();
    let out_dir = dir.join("out");
    prepare(&out_dir);
    let before = snapshot(&out_dir);
    let mut args: Vec<&OsStr> = extra.iter().map(OsStr::new).collect();
    args.extend([app.as_os_str(), script.as_os_str(), out_dir.as_os_str()]);
    let out = run(&args);
    Ran {
        out,
        script,
        before,
        after: snapshot(&out_dir),
    }
}
