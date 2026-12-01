//! The check job's far_check_end as the checking screen calls it, through the real stub, in every
//! mode: which number it writes as the table's next, the states in which it writes none, the
//! reset of the kernel in every state and a table that is gone.

use crate::app::*;
use crate::checking_entries::*;
use crate::checking_frames::*;
use crate::checking_returns::{call_of, opened};
use crate::checkrig::*;
use crate::table;

/// The job's states in which check_end writes no next number: every state but ready.
const NOT_READY: [(&str, u8); 4] = [
    ("idle", S_IDLE),
    ("waiting to start the CRC run", S_CRC_BEGIN),
    ("in the CRC run", S_CRC_RUN),
    ("stopped", S_STOPPED),
];

/// The status check_end answers when the table is gone: the store's ST_ABSENT.
const ST_ABSENT: u8 = 7;

/// A finished check whose table had assertions marked after the last one the steps wrote, so that
/// the cursor ck_i ends below N: check_end writes N as next, not the cursor.
#[test]
fn far_check_end_of_a_finished_check_with_marked_assertions_after_the_last_step_writes_n() {
    let built = proofs();
    let (_, count) = table::header_of(built.library.as_ref().unwrap());
    let mut values = vec![1; usize::from(count)];
    values[1] = 0;
    values[2] = 0;
    let data = table_of(built, NEXT, &values);
    for (speed, ints) in MODES {
        let mut run = opened(built, Some(&data), speed);
        call_of(&mut run, "far_check_end", |_| true);
        let before = Vars::read(&mut run);
        assert_eq!(before.state, S_READY, "the job is ready, not idle");
        assert_eq!(before.counts[0], 0, "nothing is left unchecked");
        assert_eq!(before.n, count);
        assert_eq!(before.i, 3, "the cursor stands after the last step's write");
        assert!(before.i < before.n, "the cursor is below N");
        let values = run.values_here().expect("a table");
        assert!(
            values.iter().all(|&v| v != 0),
            "every assertion has a value"
        );
        assert_ne!(table_now(&mut run), table_of(built, count, &values));
        let calls = run.kernel_calls();
        let (_, after) = call(&mut run, "far_check_end", (speed, ints), false);
        assert_eq!(status(&after), 0, "speed {speed}, ints {ints}");
        assert_eq!(
            table_now(&mut run),
            table_of(built, count, &values),
            "next is N, not the cursor, and no value changed"
        );
        assert_eq!(Vars::read(&mut run).state, S_IDLE, "the job is idle");
        assert_eq!(
            run.kernel_calls(),
            ended(calls),
            "the kernel was reset once"
        );
    }
}

/// A job that is not ready writes no next number: the table is the one it was, byte for byte, the
/// answer is 0, the job is idle and the kernel is reset.
#[test]
fn far_check_end_in_a_state_other_than_ready_writes_nothing_and_resets_the_kernel() {
    let built = proofs();
    let (_, count) = table::header_of(built.library.as_ref().unwrap());
    let data = table_of(built, NEXT, &vec![0; usize::from(count)]);
    let mut cases = 0;
    for (speed, ints) in MODES {
        for (what, state) in NOT_READY {
            let mut run = opened(built, Some(&data), speed);
            call_of(&mut run, "far_check_step", |_| true);
            let at = run.shell.app.label("ck_state");
            run.shell.app.poke(at, &[state]);
            let mut regs = run.m().regs();
            regs.pc = run.shell.app.label("far_check_end");
            run.m().set_regs(&regs);
            let (before, calls) = (Vars::read(&mut run), run.kernel_calls());
            let case = format!("{what}, speed {speed}, ints {ints}");
            assert_eq!(table_now(&mut run), data, "{case}: the table to begin with");
            let (_, after) = call(&mut run, "far_check_end", (speed, ints), false);
            assert_eq!(status(&after), 0, "{case}");
            assert_eq!(
                table_now(&mut run),
                data,
                "{case}: the table, byte for byte"
            );
            let mut mirror = before.clone();
            mirror.state = S_IDLE;
            mirror.speed = speed;
            assert_eq!(Vars::read(&mut run), mirror, "{case}: the variables");
            assert_eq!(run.kernel_calls(), ended(calls), "{case}: the kernel");
            cases += 1;
        }
    }
    assert_eq!(cases, MODES.len() * NOT_READY.len());
}

/// A table that is gone when check_end writes: the store's status in A, the job idle, the kernel
/// reset.
#[test]
fn far_check_end_with_the_table_deleted_answers_the_stores_status_and_resets_the_kernel() {
    let built = proofs();
    let (_, count) = table::header_of(built.library.as_ref().unwrap());
    let data = table_of(built, NEXT, &vec![0; usize::from(count)]);
    for (speed, ints) in MODES {
        let mut run = opened(built, Some(&data), speed);
        call_of(&mut run, "far_check_step", |_| true);
        let mut regs = run.m().regs();
        regs.pc = run.shell.app.label("far_check_end");
        run.m().set_regs(&regs);
        let before = Vars::read(&mut run);
        assert_eq!(before.state, S_READY, "the job is ready");
        run.m().delete_var(table::VAR);
        assert!(run.raw_table_here().is_none(), "the table is gone");
        let calls = run.kernel_calls();
        let (_, after) = call(&mut run, "far_check_end", (speed, ints), false);
        assert_eq!(
            status(&after),
            ST_ABSENT,
            "speed {speed}, ints {ints}: the store's status"
        );
        assert_eq!(Vars::read(&mut run).state, S_IDLE, "the job is idle");
        assert_eq!(run.kernel_calls(), ended(calls), "the kernel was reset");
        assert!(run.raw_table_here().is_none(), "no table was made");
    }
}
