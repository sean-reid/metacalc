//! `script::write` when a rename fails after others went through: a shot named twice finds its
//! temporary gone on the second rename.

use crate::rig::*;
use mcemu::script::{Shot, write};

fn shot(name: &str, png: &[u8]) -> Shot {
    Shot {
        name: name.to_string(),
        png: png.to_vec(),
    }
}

#[test]
fn a_rename_that_fails_midway_puts_back_what_it_replaced_and_removes_what_it_made() {
    let dir = scratch("rollback-kept").join("out");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("a.png"), b"mine").unwrap();
    std::fs::write(dir.join("keep.txt"), b"mine").unwrap();
    let before = snapshot(&dir);
    let shots = [
        shot("a", b"new a"),
        shot("b", b"new b"),
        shot("b", b"again"),
    ];
    let err = write(&dir, &shots).expect_err("the second b has no temporary to rename");
    println!("{err}");
    assert_eq!(snapshot(&dir), before);
    assert_eq!(std::fs::read(dir.join("a.png")).unwrap(), b"mine");
}

#[test]
fn a_rename_that_fails_midway_removes_the_directories_the_run_made_and_keeps_the_ones_it_found() {
    let root = scratch("rollback-parents");
    let dir = root.join("p").join("q").join("out");
    let shots = [shot("a", b"new a"), shot("a", b"again")];
    let err = write(&dir, &shots).expect_err("the second a has no temporary to rename");
    println!("{err}");
    assert!(root.is_dir(), "the directory that was there stays");
    assert!(!root.join("p").exists(), "p, q and out are gone");
    assert_eq!(snapshot(&root), Some(Vec::new()));
}

#[test]
fn a_write_that_goes_through_leaves_the_files_and_the_directories_it_made() {
    let root = scratch("rollback-ok");
    let dir = root.join("p").join("out");
    write(&dir, &[shot("a", b"new a")]).unwrap();
    assert_eq!(std::fs::read(dir.join("a.png")).unwrap(), b"new a");
    assert_eq!(
        snapshot(&dir).map(|s| s.len()),
        Some(1),
        "no temporary is left"
    );
}
