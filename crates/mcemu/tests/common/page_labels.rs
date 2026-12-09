//! The labels each code page of a build holds, from the sources the page is made of and the build's label file, and the
//! routine an address on a page is in.

use crate::app::{Built, DATA_PAGE, DRAW_PAGE, KERNEL_PAGE, TRY_PAGE};
use crate::realos::BASE;
use mcemu::Write;
use std::collections::BTreeSet;
use std::path::Path;

/// The directories each page's sources are in, and the files of app/src it holds besides.
fn sources(page: u8) -> (&'static [&'static str], &'static [&'static str]) {
    match page {
        p if p == KERNEL_PAGE => (
            &["kernel", "eg"],
            &[
                "page_kernel.inc",
                "eg_wrappers.inc",
                "far_job.inc",
                "check.inc",
                "check_step.inc",
            ],
        ),
        p if p == TRY_PAGE => (
            &[],
            &[
                "try_session.inc",
                "try_walk.inc",
                "try_list.inc",
                "try_delete.inc",
                "far_eg.inc",
                "screen_try",
                "screen_myproofs",
            ],
        ),
        p if p == DATA_PAGE => (&["lib", "pw"], &["try_build.inc"]),
        p if p == DRAW_PAGE => (&["ui", "fm"], &[]),
        _ => (&[], &[]),
    }
}

fn defined(dir: &Path, only: &[&str], skip: &[&str], out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).expect("a directory") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            defined(&path, only, skip, out);
        } else if (name.ends_with(".z80") || name.ends_with(".inc"))
            && (only.is_empty() || only.iter().any(|o| name.starts_with(o)))
            && !skip.iter().any(|o| name.starts_with(o))
        {
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let Some((label, _)) = line.split_once(':') else {
                    continue;
                };
                let ok = !label.is_empty()
                    && !label.starts_with(|c: char| c.is_ascii_digit())
                    && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                if ok {
                    out.insert(label.to_ascii_uppercase());
                }
            }
        }
    }
}

/// The labels of `page` with their addresses, in address order.
pub fn labels_of(built: &Built, page: u8) -> Vec<(u16, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (dirs, files) = sources(page);
    let mut names = BTreeSet::new();
    for dir in dirs {
        defined(&root.join(dir), &[], &[], &mut names);
    }
    if page == BASE {
        defined(
            &root.join("app/src"),
            &[],
            &[
                "screen_try",
                "screen_myproofs",
                "try_session",
                "try_list",
                "try_delete",
                "page_",
                "far_eg",
                "eg_wrappers",
                "far_job",
                "check.inc",
                "check_step",
                "try_build",
            ],
            &mut names,
        );
    }
    if page != BASE && !files.is_empty() {
        defined(&root.join("app/src"), files, &[], &mut names);
    }
    let mut out: Vec<(u16, String)> = built
        .labels
        .lines()
        .filter_map(|line| {
            let (name, at) = line.split_once(" = ")?;
            names.contains(&name.to_ascii_uppercase()).then(|| {
                (
                    u16::from_str_radix(&at[1..], 16).unwrap(),
                    name.to_ascii_lowercase(),
                )
            })
        })
        .collect();
    out.sort();
    out
}

/// A page's number, its role and its labels.
pub type Table<'a> = (u8, &'a str, Vec<(u16, String)>);

/// The page and the routine the write's instruction is in.
pub fn writer(tables: &[Table], w: &Write) -> String {
    let page = (w.pc_physical >> 14) as u8;
    for (p, role, labels) in tables {
        if *p == page {
            let at = labels.iter().rev().find(|l| l.0 <= w.pc);
            return format!("{role}:{}", at.map_or("?", |l| l.1.as_str()));
        }
    }
    format!("other page {page:02X}")
}

/// The five code pages of `built`, each with its role and its labels.
pub fn tables_of(built: &Built) -> Vec<Table<'static>> {
    vec![
        (KERNEL_PAGE, "kernel", labels_of(built, KERNEL_PAGE)),
        (TRY_PAGE, "try", labels_of(built, TRY_PAGE)),
        (DATA_PAGE, "reader", labels_of(built, DATA_PAGE)),
        (DRAW_PAGE, "draw", labels_of(built, DRAW_PAGE)),
        (BASE, "entry", labels_of(built, BASE)),
    ]
}
