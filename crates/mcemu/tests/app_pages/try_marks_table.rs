//! Try's marks and Aply against the status table the calculator can be in: none, another library's, this library's, and
//! the saved proof's open under each. The rule is the theorem list's: a theorem is unchecked unless the status table is
//! this library's and holds a value for it; an unchecked theorem shows "?" and Aply refuses it, a failed one shows the
//! cross, an axiom has no mark. A saved proof is refused at the open only when a step's theorem is failed in this
//! library's table or a failed step's record is unreadable. The candidate rows and Aply are the host model's; the model
//! refuses a saved proof on the kernel's record and not on marks, so the open is judged by the frame's bytes 4 and 5. Each
//! body runs on the stub OS and,
//! ignored, on the reference OS. The tables that are archived, deleted or written by a check are in try_marks_kept.rs.

use crate::theorem_rig::Walker;
use crate::try_aply::number;
use crate::try_marks_kept::{Kept, rig_kept};
use crate::try_marks_rig::*;
use mcui::Status;

/// The candidates of the goal on screen.
pub const ROWS: usize = 9;
pub const NO: char = '?';
pub const CROSS: char = '✗';
pub const THEOREMS_UNCHECKED: [(&str, char); 3] = [("tid", NO), ("tnv", NO), ("tmp", NO)];

/// One table the calculator can hold and what Try does under it.
pub struct Case<'a> {
    pub name: &'a str,
    pub table: Option<Vec<u8>>,
    /// What the model knows of the statuses: nothing where the table is none or another library's.
    pub status: Vec<Status>,
    /// The row Aply is pressed on, and the saved proof applies.
    pub row: &'a str,
    /// The notice Aply must give, none when it applies the row.
    pub refusal: Option<&'a str>,
    /// The labels the model marks, which the app must mark the same.
    pub marked: &'a [(&'a str, char)],
    /// The top kind and the frame's bytes 4 and 5 after Try on the saved proof that applies `row`.
    pub replay: (u8, u8, u8),
    /// Where the table is when Try opens.
    pub kept: Kept,
}

/// The rows, Aply and the open of the saved proof under `c`; every divergence from the model and the stated bytes is
/// named, and none means the app does what the rule says.
pub fn judge(real: bool, c: &Case) {
    judge_after(real, c, &|_| {});
}

/// `judge` with `then` run on each rig once the screens before Try are drawn and compared.
fn judge_after(real: bool, c: &Case, then: &dyn Fn(&mut Walker)) {
    let mut w = rig_kept(real, c.table.as_deref(), &c.status, c.kept);
    then(&mut w);
    open_try(&mut w);
    let (marked, rows) = marked(&w);
    println!("{}: the model marks {marked:?} of {rows} rows", c.name);
    assert_eq!(rows, ROWS, "{}: the rows of the list", c.name);
    let marked: Vec<_> = marked.iter().map(|(l, g)| (l.as_str(), *g)).collect();
    assert_eq!(marked, c.marked, "{}: the model's marks", c.name);
    let mut faults = Vec::new();
    for label in rows_that_differ(&mut w) {
        faults.push(format!("the row `{label}` is not the model's"));
    }
    faults.extend(aply_faults(&mut w, c.row, c.refusal));
    let mut fresh = rig_kept(real, c.table.as_deref(), &c.status, c.kept);
    then(&mut fresh);
    faults.extend(replay_faults(&mut fresh, c.row, c.replay));
    println!("{}: {faults:?}", c.name);
    assert!(faults.is_empty(), "{}: {faults:?}", c.name);
}

/// A table the app reads as none, another library's or a damaged one: the rows are unchecked, `tid` is refused and the
/// saved proof opens whatever the table holds.
fn foreign(name: &str, table: Vec<u8>) -> Case<'_> {
    Case {
        name,
        table: Some(table),
        status: Vec::new(),
        row: "tid",
        refusal: Some(UNCHECKED),
        marked: &THEOREMS_UNCHECKED,
        replay: OPENED,
        kept: Kept::Ram,
    }
}

fn no_table(real: bool) {
    judge(
        real,
        &Case {
            name: "no table",
            table: None,
            status: Vec::new(),
            row: "tid",
            refusal: Some(UNCHECKED),
            marked: &THEOREMS_UNCHECKED,
            replay: OPENED,
            kept: Kept::Ram,
        },
    );
}

fn same_count_all_checked(real: bool) {
    let t = other(lib_len(), 1);
    judge(real, &foreign("other library, same count, all 1", t));
}

fn same_count_all_failed(real: bool) {
    let t = other(lib_len(), 2);
    judge(real, &foreign("other library, same count, all 2", t));
}

fn larger_all_checked(real: bool) {
    let t = other(lib_len() + 40, 1);
    judge(real, &foreign("other library, larger, all 1", t));
}

fn larger_all_failed(real: bool) {
    let t = other(lib_len() + 40, 2);
    judge(real, &foreign("other library, larger, all 2", t));
}

fn eight_all_checked(real: bool) {
    let t = other(8, 1);
    judge(real, &foreign("other library, 8 assertions, all 1", t));
}

fn eight_all_failed(real: bool) {
    let t = other(8, 2);
    judge(real, &foreign("other library, 8 assertions, all 2", t));
}

/// This library's table holding `tid` as failed: the row shows the cross, Aply says it failed, and the saved proof
/// that applies it is refused with the Try screen's own notice.
fn own_failed(real: bool) {
    let status = statuses(&[], &["tid"]);
    judge(
        real,
        &Case {
            name: "own table, tid failed",
            table: Some(own_of(&status)),
            status,
            row: "tid",
            refusal: Some(FAILED),
            marked: &[("tid", CROSS), ("tnv", CROSS)],
            replay: REFUSED,
            kept: Kept::Ram,
        },
    );
}

/// Controls: this library's table with every row checked, and with `tid` unchecked and `tnv` failed.
fn all_checked(real: bool) {
    let status = statuses(&[], &[]);
    judge(
        real,
        &Case {
            name: "own table, all checked",
            table: Some(own_of(&status)),
            status,
            row: "tid",
            refusal: None,
            marked: &[("tnv", CROSS)],
            replay: OPENED,
            kept: Kept::Ram,
        },
    );
}

fn one_unchecked(real: bool) {
    let status = statuses(&["tid"], &["tnv"]);
    judge(
        real,
        &Case {
            name: "own table, tid unchecked, tnv failed",
            table: Some(own_of(&status)),
            status,
            row: "tid",
            refusal: Some(UNCHECKED),
            marked: &[("tid", NO), ("tnv", CROSS)],
            replay: OPENED,
            kept: Kept::Ram,
        },
    );
}

/// An axiom has no mark and Aply applies it with no table.
fn axiom_without_a_table(real: bool) {
    judge(
        real,
        &Case {
            name: "axiom, no table",
            table: None,
            status: Vec::new(),
            row: "ax-id",
            refusal: None,
            marked: &THEOREMS_UNCHECKED,
            replay: OPENED,
            kept: Kept::Ram,
        },
    );
}

/// An axiom has no mark and Aply applies it where this library's table holds 0 for it.
fn axiom_the_table_holds_unchecked(real: bool) {
    let status = statuses(&["ax-id"], &[]);
    judge(
        real,
        &Case {
            name: "axiom, own table holds 0",
            table: Some(own_of(&status)),
            status,
            row: "ax-id",
            refusal: None,
            marked: &[("tnv", CROSS)],
            replay: OPENED,
            kept: Kept::Ram,
        },
    );
}

/// An axiom this library's table holds as failed has no mark, Aply applies it, and the saved proof that applies it opens,
/// as the model's does: the model refuses on rejected theorems only. The model cannot hold an axiom as failed, so the
/// table comes from the Z80. Aply: ty_status gets A = 0, B = 2 from store_get_own, takes `jr z, tys_kind` after `cp 2`,
/// reads the record and leaves A = 0 for the axiom's kind, so the row applies. The open: ty_failed takes each step's
/// assertion number, store_get_own answers A = 0, B = 2, the record is read and its kind is 0, so the scan goes on and the
/// proof opens. The theorem screens before Try draw the table's values, so the table is the model's until Try is about to
/// open and the axiom's value is then written into it.
fn axiom_the_table_holds_failed(real: bool) {
    let status = statuses(&[], &[]);
    let t = own_of(&status);
    assert_ne!(
        table_value(&t, number("ax-id")),
        2,
        "the axiom is not failed to begin with"
    );
    judge_after(
        real,
        &Case {
            name: "axiom, own table holds 2",
            table: Some(t),
            status,
            row: "ax-id",
            refusal: None,
            marked: &[("tnv", CROSS)],
            replay: OPENED,
            kept: Kept::Ram,
        },
        &|w| hold_as(w, "ax-id", 2),
    );
}

/// An axiom has no mark, Aply applies it and the saved proof opens under another library's table of failures.
fn axiom_under_another_library(real: bool) {
    judge(
        real,
        &Case {
            name: "axiom, other library, all 2",
            table: Some(other(lib_len(), 2)),
            status: Vec::new(),
            row: "ax-id",
            refusal: None,
            marked: &THEOREMS_UNCHECKED,
            replay: OPENED,
            kept: Kept::Ram,
        },
    );
}

/// This library's CRC with one assertion more than it has, every value failed: read as no table.
fn count_one_over(real: bool) {
    let t = own_counted(lib_len() + 1, 2);
    judge(real, &foreign("own CRC, one more assertion, all 2", t));
}

/// This library's CRC and its table one value short, every value failed: read as no table.
fn one_value_short(real: bool) {
    let t = own_counted(lib_len() - 1, 2);
    judge(real, &foreign("own CRC, one value short, all 2", t));
}

/// This library's table, every value failed, with a wrong magic byte.
fn wrong_magic(real: bool) {
    let mut t = own_counted(lib_len(), 2);
    t[0] = 0x4E;
    judge(real, &foreign("wrong magic, all 2", t));
}

/// This library's table, every value failed, with a byte more than its header implies.
fn wrong_size(real: bool) {
    let mut t = own_counted(lib_len(), 2);
    t.push(0);
    judge(real, &foreign("a byte too long, all 2", t));
}

crate::try_aply::both! {
    no_table_stub, no_table_real, no_table;
    same_count_stub, same_count_real, same_count_all_checked;
    same_count_failed_stub, same_count_failed_real, same_count_all_failed;
    larger_stub, larger_real, larger_all_checked;
    larger_failed_stub, larger_failed_real, larger_all_failed;
    smaller_stub, smaller_real, eight_all_checked;
    smaller_failed_stub, smaller_failed_real, eight_all_failed;
    own_failed_stub, own_failed_real, own_failed;
    axiom_no_table_stub, axiom_no_table_real, axiom_without_a_table;
    axiom_zero_stub, axiom_zero_real, axiom_the_table_holds_unchecked;
    axiom_failed_stub, axiom_failed_real, axiom_the_table_holds_failed;
    axiom_other_stub, axiom_other_real, axiom_under_another_library;
    count_over_stub, count_over_real, count_one_over;
    short_stub, short_real, one_value_short;
    magic_stub, magic_real, wrong_magic;
    size_stub, size_real, wrong_size;
    control_all_checked_stub, control_all_checked_real, all_checked;
    control_one_unchecked_stub, control_one_unchecked_real, one_unchecked;
}
