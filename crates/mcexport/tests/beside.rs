mod rig;

use rig::{A1I, A1I_STEPS, Rig, SRC, file_of};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Ran {
    code: i32,
    out: String,
    err: String,
}

fn exe(program: &Path, args: &[&Path]) -> Ran {
    let ran = Command::new(program).args(args).output().unwrap();
    Ran {
        code: ran.status.code().unwrap(),
        out: String::from_utf8(ran.stdout).unwrap(),
        err: String::from_utf8(ran.stderr).unwrap(),
    }
}

/// A directory under the rig's with a copy of the built binary and the named files of the rig.
fn install(rig: &Rig, name: &str, files: &[&str]) -> PathBuf {
    let dir = rig.dir.join(name);
    std::fs::create_dir(&dir).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_mcexport"), dir.join("mcexport")).unwrap();
    for file in files {
        std::fs::copy(rig.dir.join(file), dir.join(file)).unwrap();
    }
    dir
}

fn proof(rig: &Rig) -> PathBuf {
    file_of(rig, "a1i", &rig.saved("a1i", &A1I_STEPS))
}

#[test]
fn the_library_and_database_beside_the_program_are_used() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "kit", &["test.mclib", "test.mm"]);
    let ran = exe(&dir.join("mcexport"), &[&proof(&rig)]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, A1I, ""));
}

#[cfg(unix)]
#[test]
fn a_link_to_the_program_finds_the_files_beside_the_program() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "kit", &["test.mclib", "test.mm"]);
    let bin = rig.dir.join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(dir.join("mcexport"), bin.join("mcexport")).unwrap();
    let ran = exe(&bin.join("mcexport"), &[&proof(&rig)]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, A1I, ""));
}

#[test]
fn a_given_library_brings_its_database_from_beside_it() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "bare", &[]);
    let ran = exe(
        &dir.join("mcexport"),
        &[&proof(&rig), Path::new("--library"), &rig.library],
    );
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, A1I, ""));
}

#[test]
fn a_directory_without_a_library_is_a_usage_error_naming_it() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "bare", &[]);
    let ran = exe(&dir.join("mcexport"), &[&proof(&rig)]);
    let searched = std::fs::canonicalize(&dir).unwrap();
    assert_eq!((ran.code, ran.out.as_str()), (2, ""));
    assert_eq!(
        ran.err,
        format!("no .mclib file in {}; pass --library\n", searched.display())
    );
}

#[test]
fn two_libraries_beside_the_program_are_a_usage_error_naming_the_directory() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "kit", &["test.mclib", "test.mm"]);
    std::fs::copy(&rig.library, dir.join("other.mclib")).unwrap();
    let ran = exe(&dir.join("mcexport"), &[&proof(&rig)]);
    let searched = std::fs::canonicalize(&dir).unwrap();
    assert_eq!((ran.code, ran.out.as_str()), (2, ""));
    assert_eq!(
        ran.err,
        format!("2 .mclib files in {}; pass --library\n", searched.display())
    );
}

#[test]
fn a_library_without_its_database_is_a_file_error_naming_the_path_tried() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "kit", &["test.mclib"]);
    let ran = exe(&dir.join("mcexport"), &[&proof(&rig)]);
    assert_eq!((ran.code, ran.out.as_str()), (3, ""));
    let tried = std::fs::canonicalize(&dir).unwrap().join("test.mm");
    assert_eq!(
        ran.err,
        format!(
            "{}: No such file or directory (os error 2)\n",
            tried.display()
        )
    );
}

#[test]
fn a_given_database_is_used_with_the_library_beside_the_program() {
    let rig = Rig::new(SRC);
    let dir = install(&rig, "kit", &["test.mclib"]);
    let ran = exe(
        &dir.join("mcexport"),
        &[&proof(&rig), Path::new("--database"), &rig.database],
    );
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, A1I, ""));
}
