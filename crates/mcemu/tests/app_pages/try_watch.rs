//! Who writes FM_SCRATCH while the Try screen runs. The engine's fixed block EG_FIXED is the first bytes of FM_SCRATCH:
//! a write watch over the block and one over the rest of the buffer, each across a saved proof's open, Undo by replay, the
//! Hyps view's draw, Use, Undo, leaving and the open again, on a ring theorem whose workspace crosses C000h. Every writer
//! is named by the page it runs on and the routine it is in, from the build's labels and the sources each page holds.

use crate::app::{Built, DATA_PAGE, DRAW_PAGE, KERNEL_PAGE, TRY_PAGE};
use crate::realos::BASE;
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use mcemu::Write;
use mcui::{Key, SavedProof};
use std::collections::BTreeSet;
use std::path::Path;

/// Bytes of another variable ahead of the log, which move the workspace over C000h.
const PAD: usize = 1_000;

/// The directories each page's sources are in, and the files of app/src it holds besides.
fn sources(page: u8) -> (&'static [&'static str], &'static [&'static str]) {
    match page {
        p if p == KERNEL_PAGE => (&["kernel", "eg"], &[]),
        p if p == TRY_PAGE => (&[], &["try_session.inc", "try_os.inc", "screen_try"]),
        p if p == DATA_PAGE => (&["lib", "pw"], &[]),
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
fn labels_of(built: &Built, page: u8) -> Vec<(u16, String)> {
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
            &["screen_try", "try_", "page_", "far_"],
            &mut names,
        );
    } else if !files.is_empty() {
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
type Table<'a> = (u8, &'a str, Vec<(u16, String)>);

/// The page and the routine the write's instruction is in.
fn writer(tables: &[Table], w: &Write) -> String {
    let page = (w.pc_physical >> 14) as u8;
    for (p, role, labels) in tables {
        if *p == page {
            let at = labels.iter().rev().find(|l| l.0 <= w.pc);
            return format!("{role}:{}", at.map_or("?", |l| l.1.as_str()));
        }
    }
    format!("other page {page:02X}")
}

/// The writes to `range` by each routine, over the scenario, and the machine's report of whether it hit the cap.
fn writers(real: bool, range: (u16, u16)) -> (BTreeSet<String>, [usize; 6]) {
    let sweep = Sweep::shipped("ring");
    let lib = lib_of(sweep.built);
    let (all, _) = closes(&sweep);
    let c = all
        .iter()
        .find(|c| (3..=6).contains(&c.step) && c.hyp > 0 && c.theorem >= 800)
        .expect("a close after a few steps, past the first hypothesis");
    let mut w = opened_on(sweep.built, real, sweep.stage(), c.theorem);
    let name = log_name(c.theorem);
    plant(&mut w, "ZZPAD", &[0x5A; PAD]);
    plant(&mut w, &name, &c.prefix);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: c.prefix.clone(),
        })
        .expect("the model takes the prefix");
    let tables = [
        (KERNEL_PAGE, "kernel", labels_of(sweep.built, KERNEL_PAGE)),
        (TRY_PAGE, "try", labels_of(sweep.built, TRY_PAGE)),
        (DATA_PAGE, "reader", labels_of(sweep.built, DATA_PAGE)),
        (DRAW_PAGE, "draw", labels_of(sweep.built, DRAW_PAGE)),
        (BASE, "entry", labels_of(sweep.built, BASE)),
    ];
    let label = |k: usize| lib.label(k).to_string();
    let mut seen = BTreeSet::new();
    let mut drain = |w: &mut Walker, what: &str| {
        let writes = w.list.run.m().take_writes();
        println!("{what}: {} writes", writes.len());
        for write in &writes {
            seen.insert(writer(&tables, write));
        }
        writes.len()
    };
    w.list.run.m().watch_writes(range.0, range.1 - range.0);
    let press = |w: &mut Walker, scan: u8, key: Key| {
        w.list.ui.press(key);
        w.list.log.push(key);
        let want = w.list.shown();
        w.tap(scan);
        settled_phases_of(
            w,
            &want,
            &format!("{} {key:?}", lib.label(c.theorem)),
            &label,
        );
    };
    press(&mut w, F4, Key::F4);
    let opened = drain(&mut w, "open of the saved proof");
    let (work, _) = appvar(&mut w, "MCWORK").expect("the workspace");
    let (log, _) = appvar(&mut w, &name).expect("the log");
    let end = usize::from(work) + 2 + 7670;
    assert!(
        work < 0xC000 && end > 0xC000,
        "MCWORK {work:04X} to {end:04X} crosses C000h, the log is at {log:04X}"
    );
    assert!(w.key(F2, Key::F2));
    let hyps = drain(&mut w, "the Hyps view");
    for _ in 0..c.hyp {
        assert!(w.key(DOWN, Key::Down));
    }
    drain(&mut w, "the cursor moves");
    assert!(w.key(ENTER, Key::Enter));
    let used = drain(&mut w, "Use");
    assert_eq!(appvar(&mut w, &name).unwrap().1[12], c.step as u8 + 1);
    assert!(w.key(F4, Key::F4));
    let restored = drain(&mut w, "Undo by restore");
    assert!(w.key(CLEAR, Key::Clear));
    drain(&mut w, "leaving");
    press(&mut w, F4, Key::F4);
    let reopened = drain(&mut w, "the open again");
    press(&mut w, F4, Key::F4);
    let undone = drain(&mut w, "Undo by replay");
    assert!(w.key(CLEAR, Key::Clear));
    w.list.run.m().unwatch_writes();
    println!(
        "{} theorem {} step {}: writes {opened} {undone} {hyps} {used} {restored} {reopened}",
        if real { "reference OS" } else { "stub OS" },
        lib.label(c.theorem),
        c.step
    );
    (seen, [opened, undone, hyps, used, restored, reopened])
}

fn range() -> ((u16, u16), (u16, u16)) {
    let built = Sweep::shipped("ring").built;
    let (at, size) = (built.label("FM_SCRATCH"), built.label("FM_SCRATCH_SIZE"));
    let fixed = built.label("EG_FIXED_SIZE");
    assert_eq!(
        built.label("EG_FIXED"),
        at,
        "EG_FIXED is the start of FM_SCRATCH"
    );
    ((at, at + fixed), (at + fixed, at + size))
}

fn the_two_ranges_have_their_writers(real: bool) {
    let (block, rest) = range();
    let built = Sweep::shipped("ring").built;
    let (bounce, bounce_size) = (built.label("LIB_BOUNCE"), built.label("LIB_BOUNCE_SIZE"));
    assert!(
        bounce >= rest.1 || bounce + bounce_size <= block.0,
        "the reader's bounce buffer is outside FM_SCRATCH"
    );
    let (in_block, counts) = writers(real, block);
    assert!(
        counts.iter().all(|&n| n > 0),
        "every part of the scenario wrote the block: {counts:?}"
    );
    let (in_rest, _) = writers(real, rest);
    println!("EG_FIXED {:04X} to {:04X}: {in_block:#?}", block.0, block.1);
    println!(
        "rest of FM_SCRATCH {:04X} to {:04X}: {in_rest:#?}",
        rest.0, rest.1
    );
    assert_eq!(
        in_block.iter().map(String::as_str).collect::<Vec<_>>(),
        BLOCK_WRITERS,
        "the routines that write EG_FIXED"
    );
    assert!(
        in_rest.is_empty(),
        "the routines that write the rest: {in_rest:?}"
    );
    for routine in &in_rest {
        assert!(
            !routine.starts_with("kernel:eg_"),
            "the engine writes FM_SCRATCH outside its block: {routine}"
        );
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn fm_scratch_writers_stub() {
    the_two_ranges_have_their_writers(false);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn fm_scratch_writers_real() {
    the_two_ranges_have_their_writers(true);
}

/// The routines that write EG_FIXED over the scenario, by page and nearest label, sorted.
const BLOCK_WRITERS: [&str; 24] = [
    "draw:dw_flush",
    "draw:dw_go",
    "draw:np_copy",
    "draw:tr_held",
    "entry:app_dec16",
    "entry:dec_shift",
    "entry:dec_sub",
    "entry:ll_cut",
    "entry:ll_known",
    "entry:theorem_indent",
    "entry:theorem_statement",
    "kernel:eg_apply",
    "kernel:eg_close",
    "kernel:eg_following",
    "kernel:eg_goal",
    "kernel:eg_open",
    "kernel:eg_replay",
    "kernel:eg_resolve",
    "kernel:eg_restore",
    "kernel:eg_save",
    "kernel:eg_start",
    "kernel:eg_undo",
    "kernel:tp_reset",
    "reader:lr_hop2",
];
