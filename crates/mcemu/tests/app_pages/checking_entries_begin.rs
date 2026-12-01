//! The check job's far_check_begin on tables that need each branch of the job's counting: where
//! the cursor starts for every kind of next number, the range test at its boundary and a table
//! left by a check stopped part way. Called through the real stub in every mode.

use crate::app::*;
use crate::checking_entries::*;
use crate::checking_frames::*;
use crate::checking_returns::{call_of, opened};
use crate::checkrig::*;
use crate::table;

/// `data` as the table of `built`, far_check_begin called with the end `n`: the answer, the job's
/// variables after it and the machine at the return.
fn begin_at(built: &'static Built, data: &[u8], n: u16, mode: (u8, bool)) -> (u8, Vars, Run) {
    let mut run = opened(built, Some(data), mode.0);
    call_of(&mut run, "far_check_begin", |_| true);
    fill_variables(&mut run);
    let mut regs = run.m().regs();
    regs.de = n;
    run.m().set_regs(&regs);
    let (_, after) = call(&mut run, "far_check_begin", mode, true);
    let vars = Vars::read(&mut run);
    (status(&after), vars, run)
}

/// Where the cursor starts when the table's next number is `next`, with `values` in the table and
/// the end `n`: the cursor is next only when it is below N and no entry below it is 0, and 0 in
/// every other case. The counts are those of the first N entries.
fn cursor_for(built: &'static Built, values: &[u8], next: u16, n: u16, expect: u16, why: &str) {
    let data = table_of(built, next, values);
    for mode in MODES {
        let (answer, vars, mut run) = begin_at(built, &data, n, mode);
        let case = format!("{why}, next {next}, N {n}, {mode:?}");
        assert_eq!(answer, CK_READY, "{case}");
        assert_eq!(vars.state, S_READY, "{case}");
        assert_eq!(vars.i, expect, "{case}: the cursor");
        assert_eq!(
            vars.counts,
            counts_of(&values[..usize::from(n)]),
            "{case}: the counts of the first N"
        );
        assert_eq!(table_now(&mut run), data, "{case}: the table is as it was");
    }
}

/// `count` values whose first `marked` are 1 and the rest 0.
fn marked(count: u16, marked: u16) -> Vec<u8> {
    (0..count).map(|i| u8::from(i < marked)).collect()
}

/// A next number of 0, N or above it, and N less one with every entry below it marked: the cursor
/// is 0 for the first three, where no hint is used, and the next number for the last.
#[test]
fn far_check_begin_uses_the_next_number_only_below_n_and_when_every_entry_below_it_is_marked() {
    let built = proofs();
    let (_, count) = table::header_of(built.library.as_ref().unwrap());
    assert!(count > 8, "a library of {count} assertions");
    let n = count - 2;
    cursor_for(built, &marked(count, 6), 0, n, 0, "next 0, six marked");
    cursor_for(built, &marked(count, n), n, n, 0, "next equal to N");
    cursor_for(built, &marked(count, n), n + 1, n, 0, "next one above N");
    cursor_for(built, &marked(count, n), count, n, 0, "next the count");
    cursor_for(
        built,
        &marked(count, n - 1),
        n - 1,
        n,
        n - 1,
        "next one below N",
    );
    cursor_for(built, &marked(count, 6), 6, n, 6, "next 6, six marked");
}

/// A 0 below the next number sends the cursor back to the start: the first step writes the 0 that
/// stands below next, and not the one at next.
#[test]
fn far_check_begin_with_a_zero_below_the_next_number_starts_at_the_first_entry() {
    let built = proofs();
    let (_, count) = table::header_of(built.library.as_ref().unwrap());
    let mut values = marked(count, 6);
    values[2] = 0;
    let data = table_of(built, 6, &values);
    for mode in MODES {
        let mut run = opened(built, Some(&data), mode.0);
        call_of(&mut run, "far_check_step", |_| true);
        let before = Vars::read(&mut run);
        let case = format!("{mode:?}");
        assert_eq!((before.state, before.i), (S_READY, 0), "{case}: the cursor");
        assert_eq!(before.counts, counts_of(&values), "{case}: the counts");
        assert_eq!(table_now(&mut run), data, "{case}: the table");
        let (_, after) = call(&mut run, "far_check_step", mode, false);
        assert_eq!(status(&after), CK_MORE, "{case}");
        let now = run.values_here().expect("a table");
        assert_ne!(now[2], 0, "{case}: the zero below next was checked");
        assert_eq!(now[..2], values[..2], "{case}: the entries before it");
        assert_eq!(now[3..], values[3..], "{case}: the entries after it");
        assert_eq!(Vars::read(&mut run).i, 3, "{case}: the cursor after it");
    }
}

/// A table left by a check stopped part way, with its next number below N and every later entry 0:
/// the cursor is next, the counts are the model's, and the check to the end leaves the values the
/// host model computes for every assertion.
#[test]
fn far_check_begin_on_a_table_left_part_way_resumes_at_next_and_ends_as_the_model_does() {
    let built = proofs_resting();
    let library = built.library.as_ref().unwrap();
    let (_, count) = table::header_of(library);
    let stopped = 9;
    let part = host_values(built, usize::from(stopped));
    assert!(part[..usize::from(stopped)].iter().all(|&v| v != 0));
    let data = table_of(built, stopped, &part);
    let all = host_values(built, usize::from(count));
    assert!(
        all[usize::from(stopped)..].iter().all(|&v| v != 0),
        "the model checks every assertion after it"
    );
    for mode in MODES {
        let mut run = opened(built, Some(&data), mode.0);
        call_of(&mut run, "far_check_step", |_| true);
        let before = Vars::read(&mut run);
        let case = format!("{mode:?}");
        assert_eq!(before.i, stopped, "{case}: the cursor is next");
        assert_eq!(before.counts, counts_of(&part), "{case}: the counts");
        assert_eq!(table_now(&mut run), data, "{case}: the table");
        call_of(&mut run, "far_check_end", |_| true);
        assert_eq!(
            run.values_here().expect("a table"),
            all,
            "{case}: the values the model computes"
        );
    }
}

/// N equal to the count is in range, N one over is not, and N one under is.
#[test]
fn far_check_begin_with_n_at_the_count_is_in_range_and_one_over_is_not() {
    let built = proofs();
    let (_, count) = table::header_of(built.library.as_ref().unwrap());
    let data = table_of(built, 0, &vec![0; usize::from(count)]);
    for mode in MODES {
        for (n, want) in [
            (count - 1, CK_READY),
            (count, CK_READY),
            (count + 1, CK_RANGE),
        ] {
            let (answer, vars, _) = begin_at(built, &data, n, mode);
            assert_eq!(answer, want, "N {n} of {count}, {mode:?}");
            assert_eq!(vars.n, n, "N {n}: the end is kept");
            let ready = want == CK_READY;
            assert_eq!(
                vars.state,
                if ready { S_READY } else { S_IDLE },
                "N {n}: the state"
            );
            assert_eq!(
                vars.counts,
                if ready { [n, 0, 0, 0] } else { [0; 4] },
                "N {n}: the counts"
            );
        }
    }
}
