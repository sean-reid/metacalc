//! Publishing a fetched file: what happens to the target and to the temporary file.

mod common;

use common::{Calc, TempDir, Var, failed, fetch, nothing_written, one, says, three};
use mcsend::error::Error;
use mcsend::fetch::{Selection, publish};

fn temp_name(name: &str) -> String {
    format!(".{name}.{}.tmp", std::process::id())
}

#[test]
fn a_new_file_is_published_and_no_temporary_is_left() {
    let dir = TempDir::new();
    publish(dir.path(), "MP0001", b"new bytes", false).unwrap();
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), b"new bytes");
}

#[test]
fn a_target_already_in_place_is_refused_without_overwrite_and_keeps_its_bytes() {
    let dir = TempDir::new();
    dir.write("MP0001.8xv", b"old bytes");
    let e = publish(dir.path(), "MP0001", b"new bytes", false).unwrap_err();
    assert!(matches!(e, Error::File(_)), "{e}");
    let path = dir.path().join("MP0001.8xv");
    assert_eq!(
        e.to_string(),
        format!("{} exists; pass --overwrite to replace it", path.display())
    );
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), b"old bytes");
}

#[test]
fn overwrite_replaces_the_target_and_leaves_one_file() {
    let dir = TempDir::new();
    dir.write("MP0001.8xv", b"old bytes");
    publish(dir.path(), "MP0001", b"new bytes", true).unwrap();
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), b"new bytes");
}

#[test]
fn the_snapshot_lists_a_file_whose_name_starts_with_a_dot() {
    let dir = TempDir::new();
    dir.write(&temp_name("MP0001"), b"");
    assert_eq!(dir.names(), [temp_name("MP0001")]);
}

#[test]
fn a_temporary_name_in_use_is_an_error_that_names_the_temporary_and_keeps_both_files() {
    let dir = TempDir::new();
    dir.write("MP0001.8xv", b"old bytes");
    dir.write(&temp_name("MP0001"), b"not mine");
    let e = publish(dir.path(), "MP0001", b"new bytes", true).unwrap_err();
    assert!(matches!(e, Error::File(_)), "{e}");
    let temp = dir.path().join(temp_name("MP0001"));
    says(&e, &[&temp.display().to_string(), "exists"]);
    assert!(!e.to_string().contains("MP0001.8xv"), "{e}");
    assert_eq!(dir.names(), [temp_name("MP0001").as_str(), "MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), b"old bytes");
    assert_eq!(dir.read(&temp_name("MP0001")), b"not mine");
}

#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_written_keeps_the_old_file_and_leaves_no_temporary() {
    use std::os::unix::fs::PermissionsExt;

    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
    }

    let dir = TempDir::new();
    dir.write("MP0001.8xv", b"old bytes");
    let _restore = Restore(dir.path().to_path_buf());
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = dir.path().join("probe");
    let Err(denied) = std::fs::write(&probe, b"") else {
        eprintln!("skipped: this user can write a directory with mode 0555, as root can");
        return;
    };
    let o = fetch(Calc::with_vars(three()), &one("MP0001"), dir.path(), true);
    let e = failed(&o);
    assert!(matches!(e, Error::File(_)), "{e}");
    let temp = dir.path().join(temp_name("MP0001"));
    says(e, &[&temp.display().to_string(), &denied.to_string()]);
    assert_eq!(o.peer.requested(), ["MP0001"]);
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), b"old bytes");
}

#[test]
fn a_regular_file_given_as_the_directory_is_not_a_directory() {
    let dir = TempDir::new();
    dir.write("plain", b"x");
    let plain = dir.path().join("plain");
    let o = fetch(Calc::with_vars(three()), &Selection::All, &plain, false);
    let e = failed(&o);
    assert!(matches!(e, Error::File(_)), "{e}");
    assert_eq!(
        e.to_string(),
        format!("{}: is not a directory", plain.display())
    );
    assert!(o.peer.events.is_empty());
    assert_eq!(dir.names(), ["plain"]);
}

#[test]
fn a_missing_directory_says_so() {
    let dir = TempDir::new();
    let missing = dir.path().join("absent");
    let o = fetch(
        Calc::with_vars(vec![Var::appvar("MP0001", false, &[1])]),
        &Selection::All,
        &missing,
        false,
    );
    assert_eq!(
        failed(&o).to_string(),
        format!("{}: no such directory", missing.display())
    );
    nothing_written(&dir);
}
