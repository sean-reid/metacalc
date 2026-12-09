//! Who writes FM_SCRATCH while the Try screen runs. The engine's fixed block EG_FIXED is the first bytes of FM_SCRATCH:
//! a write watch over the block, one over the rest of the buffer and one over R, the staging area's data where the goal
//! builder keeps its unknowns' ids, each across a saved proof's open, Undo by replay, the
//! Hyps view's draw, Use, Undo, leaving and the open again, on a ring theorem whose workspace crosses C000h. Every writer
//! is named by the page it runs on and the routine it is in, from the build's labels and the sources each page holds.

use crate::page_labels::{tables_of, writer};
use crate::shellrig::*;
use crate::sweep_rig::*;
use crate::theorem_rig::*;
use crate::try_open::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::*;
use mcui::{Key, SavedProof};
use std::collections::BTreeSet;

/// Bytes of another variable ahead of the log, which move the workspace over C000h.
const PAD: usize = 1_000;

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
    let tables = tables_of(sweep.built);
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
    let end = usize::from(work) + 2 + 7670 + 864;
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

/// The data of the staging area, R: the goal builder's unknown count, ids, axiom conclusion and shape, and the title's
/// strings and the hypotheses' numbers after them.
fn r_range() -> (u16, u16) {
    let built = Sweep::shipped("ring").built;
    let (at, size) = (built.label("TY_R"), built.label("TY_R_END"));
    assert_eq!(
        (at, size),
        (
            built.label("APP_STAGE_DATA"),
            built.label("APP_STAGE") + built.label("APP_STAGE_SIZE")
        )
    );
    (at, size)
}

fn r_has_its_writers(real: bool) {
    let (in_r, counts) = writers(real, r_range());
    assert!(
        counts.iter().all(|&n| n > 0),
        "every part of the scenario wrote R: {counts:?}"
    );
    println!("R: {in_r:#?}");
    assert_eq!(
        in_r.iter().map(String::as_str).collect::<Vec<_>>(),
        R_WRITERS,
        "the routines that write R"
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn r_writers_stub() {
    r_has_its_writers(false);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring>"]
fn r_writers_real() {
    r_has_its_writers(true);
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
const BLOCK_WRITERS: [&str; 28] = [
    "draw:dw_flush",
    "draw:dw_go",
    "draw:np_copy",
    "draw:tr_held",
    "draw:un_codes",
    "entry:app_dec16",
    "entry:dec_shift",
    "entry:dec_sub",
    "entry:ll_cut",
    "entry:ll_known",
    "entry:theorem_indent",
    "entry:theorem_statement",
    "kernel:eg_apply",
    "kernel:eg_close",
    "kernel:eg_finish",
    "kernel:eg_following",
    "kernel:eg_goal",
    "kernel:eg_open",
    "kernel:eg_replay",
    "kernel:eg_resolve",
    "kernel:eg_restore",
    "kernel:eg_save",
    "kernel:eg_start",
    "kernel:eg_undo",
    "kernel:er_put",
    "reader:lr_hop2",
    "try:try_put",
    "try:ty_scan",
];

/// The routines that write R over the scenario, by page and nearest label, sorted.
const R_WRITERS: [&str; 17] = [
    "draw:fit_tt_slice",
    "draw:tf_copy",
    "entry:app_dec16",
    "entry:dec_shift",
    "entry:dec_sub",
    "entry:ll_cut",
    "entry:ll_known",
    "entry:stage_copy",
    "reader:lr_hop2",
    "reader:try_tokens",
    "reader:tt_unknown",
    "try:tcr_plain",
    "try:try_copy",
    "try:try_draw_pending",
    "try:try_mark_text",
    "try:try_stage",
    "try:tyh_dot",
];
