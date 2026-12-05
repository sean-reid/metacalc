//! Who writes what the Try screen's slice, arrow and Aply have no business with: the engine's fixed block, the rest of
//! FM_SCRATCH, R (the staging area's data) and the tail of APP_BUF past the 72 bytes a slice names, each watched over the
//! operation and every write named by the page and routine it ran in. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::page_labels::{tables_of, writer};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_interrupt::{built, number};
use crate::try_interrupt_keys::scanning;
use crate::try_pending::*;
use crate::try_screen::opened;
use mcui::Key;
use std::collections::BTreeSet;

/// The routines that wrote each of four ranges while `op` ran: the engine's fixed block, the rest of FM_SCRATCH, R and the
/// tail of APP_BUF past the slice's 72 bytes.
type Writers = [BTreeSet<String>; 4];
type Case<'a> = (
    &'a str,
    &'a dyn Fn(bool) -> Walker,
    &'a dyn Fn(&mut Walker),
    Writers,
);

fn ranges(w: &mut Walker) -> [(u16, u16); 4] {
    let app = &w.list.run.shell.app;
    let fm = app.label("FM_SCRATCH");
    let fixed = app.label("EG_FIXED_SIZE");
    [
        (fm, fm + fixed),
        (fm + fixed, fm + app.label("FM_SCRATCH_SIZE")),
        (app.label("TY_R"), app.label("TY_R_END")),
        (
            app.label("APP_BUF") + 72,
            app.label("APP_BUF") + app.label("APP_BUF_SIZE"),
        ),
    ]
}

/// The writers of the four ranges over `op`, which is run once for each, from a fresh rig of `make`.
fn writers_over(real: bool, make: &dyn Fn(bool) -> Walker, op: &dyn Fn(&mut Walker)) -> Writers {
    let mut out: Writers = Default::default();
    for (i, slot) in out.iter_mut().enumerate() {
        let mut w = make(real);
        let range = ranges(&mut w)[i];
        let tables = tables_of(w.list.built);
        w.list.run.m().take_writes();
        w.list.run.m().watch_writes(range.0, range.1 - range.0);
        op(&mut w);
        let writes = w.list.run.m().take_writes();
        w.list.run.m().unwatch_writes();
        *slot = writes.iter().map(|x| writer(&tables, x)).collect();
    }
    out
}

fn fresh_try(real: bool) -> Walker {
    let mut w = opened(built(), real, number("two"));
    assert!(w.key(F4, Key::F4));
    w
}

fn settled_try(real: bool) -> Walker {
    let mut w = fresh_try(real);
    follow_scan(&mut w.list, "settled");
    w
}

fn scrolling(real: bool) -> Walker {
    let (mut w, _) = scanning(real);
    follow_scan(&mut w.list, "settled");
    w
}

/// What a draw of the rows writes in R, the staging area's data.
const DRAW_R: [&str; 8] = [
    "draw:fit_tt_slice",
    "draw:tf_copy",
    "entry:app_dec16",
    "entry:cs_write",
    "entry:dec_shift",
    "entry:dec_sub",
    "entry:ll_cut",
    "try:tcr_plain",
];

fn named(of: &[&[&str]]) -> Writers {
    let mut out: Writers = Default::default();
    for (slot, names) in out.iter_mut().zip(of) {
        *slot = names.iter().map(|n| n.to_string()).collect();
    }
    out
}

/// The slice writes the engine's block and nothing of FM_SCRATCH past it; the first slices write R with the title's mark, and an
/// arrow inside the page writes none of the three, since it inverts rows in place. The tail of APP_BUF takes the shell's
/// APP_HELD byte (app_none, app_wait), the first slices' stage and, at a landing, the reset's copy (tr_pack) and the builder.
fn what_writes(real: bool) {
    let mut first_r: Vec<&str> = DRAW_R.to_vec();
    first_r.extend(["try:try_copy", "try:try_mark_text", "try:try_stage"]);
    first_r.sort_unstable();
    let mut aply_r: Vec<&str> = DRAW_R
        .iter()
        .copied()
        .filter(|n| *n != "try:tcr_plain")
        .collect();
    aply_r.extend([
        "reader:lr_hop2",
        "reader:try_tokens",
        "reader:tt_unknown",
        "try:try_copy",
        "try:try_stage",
    ]);
    aply_r.sort_unstable();
    let slice = &["kernel:eg_apply", "reader:lr_hop2", "try:ty_scan"][..];
    let cases: [Case; 5] = [
        (
            "first slices",
            &fresh_try,
            &|w| w.list.run.run(1_500_000),
            named(&[slice, &[], &first_r, &["entry:app_none", "try:try_stage"]]),
        ),
        (
            "steady slices",
            &|r| scanning(r).0,
            &|w| w.list.run.run(1_500_000),
            named(&[slice, &[], &[], &["entry:app_none"]]),
        ),
        (
            "arrow inside the page",
            &settled_try,
            &|w| assert!(w.key(DOWN, Key::Down)),
            named(&[&[], &[], &[], &["entry:app_wait"]]),
        ),
        (
            "arrow that scrolls",
            &scrolling,
            &|w| assert!(w.key(DOWN, Key::Down)),
            named(&[&["reader:lr_hop2"], &[], &DRAW_R, &["entry:app_wait"]]),
        ),
        (
            "Aply",
            &scrolling,
            &|w| assert!(w.key(ENTER, Key::Enter)),
            named(&[
                &[
                    "draw:dw_flush",
                    "draw:dw_go",
                    "draw:np_copy",
                    "draw:tr_held",
                    "draw:un_codes",
                    "kernel:eg_apply",
                    "kernel:eg_following",
                    "kernel:eg_goal",
                    "kernel:eg_resolve",
                    "kernel:eg_save",
                    "kernel:er_put",
                    "reader:lr_hop2",
                    "try:try_put",
                ],
                &[],
                &aply_r,
                &[
                    "entry:app_wait",
                    "reader:tt_push",
                    "try:tr_pack",
                    "try:try_stage",
                ],
            ]),
        ),
    ];
    for (name, make, op, want) in cases {
        let got = writers_over(real, make, op);
        assert_eq!(
            got, want,
            "{name}: the routines that write the engine's block, the rest of FM_SCRATCH and R"
        );
    }
}

#[test]
fn writers_stub() {
    what_writes(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn writers_real() {
    what_writes(true);
}
