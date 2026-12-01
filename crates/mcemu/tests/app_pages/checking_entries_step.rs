//! The check job's far_check_crc_step and far_check_step in the wrong state, far_check_step on
//! every kind of assertion, and far_check_end, called as the checking screen calls them
//! (checking_entries.rs).

use crate::app::*;
use crate::checking_entries::*;
use crate::checking_frames::*;
use crate::checking_returns::{call_of, opened};
use crate::checkrig::*;
use crate::shellrig::*;
use crate::table;

/// A job that is not in the state the entry needs answers CK_BAD_STATE and writes nothing: not a
/// variable, not the table, and the kernel is not called.
#[test]
fn far_check_crc_step_and_far_check_step_in_the_wrong_state_answer_bad_state_and_write_nothing() {
    let built = proofs();
    let data = table_of(
        built,
        NEXT,
        &vec![0; usize::from(table::header_of(built.library.as_ref().unwrap()).1)],
    );
    for (speed, ints) in MODES {
        for (stub, state) in [("far_check_step", S_IDLE), ("far_check_crc_step", S_READY)] {
            let mut run = opened(built, Some(&data), speed);
            call_of(&mut run, "far_check_step", |_| true);
            let at = run.shell.app.label("ck_state");
            run.shell.app.poke(at, &[state]);
            let (vars, verifies) = (Vars::read(&mut run), run.verifies());
            let table = table_now(&mut run);
            let mut regs = run.m().regs();
            regs.pc = run.shell.app.label(stub);
            run.m().set_regs(&regs);
            let (_, after) = call(&mut run, stub, (speed, ints), false);
            assert_eq!(
                status(&after),
                CK_BAD_STATE,
                "{stub}, speed {speed}, ints {ints}"
            );
            assert_eq!(Vars::read(&mut run), vars, "{stub}: the variables");
            assert_eq!(table_now(&mut run), table, "{stub}: the table");
            assert_eq!(
                (run.verifies(), run.crc_calls()),
                (verifies, (0, 0)),
                "{stub}: no kernel call"
            );
        }
    }
}

/// A step at assertion `t` of `built`, whose table holds the host's values for the ones before it:
/// the status, the cursor, the counts, the first failure and the table written, as the header says.
fn step_at(built: &'static Built, t: usize, want: u8, mode: (u8, bool)) -> Vars {
    let library = built.library.as_ref().unwrap();
    let (_, count) = table::header_of(library);
    let verdicts = host_verdicts(library);
    let data = table_of(built, t as u16, &host_values(built, t));
    let mut run = opened(built, Some(&data), mode.0);
    call_of(&mut run, "far_check_step", |r| r.settled_here() == t);
    let before = Vars::read(&mut run);
    assert_eq!(
        (before.state, before.i),
        (S_READY, t as u16),
        "ready at {t}"
    );
    assert_eq!(before.have_first, 0, "no failure found yet");
    let (_, after) = call(&mut run, "far_check_step", mode, false);
    assert_eq!(status(&after), want, "step {t} of {count}, {mode:?}");
    let values = host_values(built, t + 1);
    assert_eq!(
        table_now(&mut run),
        table_of(built, t as u16, &values),
        "the table after step {t}"
    );
    let vars = Vars::read(&mut run);
    let mut mirror = before.clone();
    mirror.i = t as u16 + 1;
    mirror.counts = counts_of(&values);
    if !verdicts[t] {
        mirror.have_first = 1;
        mirror.first = t as u16;
        assert_ne!(
            vars.first_st, 0,
            "the kernel's status of the failure is kept"
        );
        mirror.first_st = vars.first_st;
    }
    assert_eq!(vars, mirror, "the variables after step {t}");
    vars
}

/// A step that passes, one that fails, one that rests on something unchecked and the last of the
/// library, each at both speeds and with interrupts on and off.
#[test]
fn far_check_step_answers_more_and_done_and_writes_what_the_host_model_says() {
    let built = proofs_resting();
    let library = built.library.as_ref().unwrap();
    let (_, count) = table::header_of(library);
    let count = usize::from(count);
    let verdicts = host_verdicts(library);
    let failing = verdicts
        .iter()
        .position(|&ok| !ok)
        .expect("a failing assertion");
    let all = host_values(built, count);
    let resting = all
        .iter()
        .position(|&v| v == 3)
        .expect("an assertion that rests");
    println!("failing {failing}, resting {resting}, of {count}");
    assert!(verdicts[0] && failing > 0 && resting > failing);
    for mode in MODES {
        step_at(built, 0, CK_MORE, mode);
        let vars = step_at(built, failing, CK_MORE, mode);
        assert_eq!((vars.have_first, vars.first), (1, failing as u16));
        assert_eq!(
            host_values(built, failing + 1)[failing],
            2,
            "a failure is written 2"
        );
        step_at(built, resting, CK_MORE, mode);
        assert_eq!(all[resting], 3, "a rest is written 3");
        let vars = step_at(built, count - 1, CK_DONE, mode);
        assert_eq!(vars.counts[0], 0, "no assertion is left unchecked");
    }
}

/// check_end writes the next number into the table: the first unchecked one of a job stopped in
/// the middle, N of a finished one, and leaves the job idle.
#[test]
fn far_check_end_writes_the_next_number_and_leaves_the_job_idle() {
    let built = proofs_failing_early();
    let library = built.library.as_ref().unwrap();
    let (_, count) = table::header_of(library);
    let data = table_of(built, NEXT, &vec![0; usize::from(count)]);
    for (speed, ints) in MODES {
        // Stopped by F1 in the middle of the steps.
        let mut run = opened(built, Some(&data), speed);
        run.next_blit();
        run.next_blit();
        run.m().press_key(F1);
        call_of(&mut run, "far_check_end", |_| true);
        let values = run.values_here().expect("a table");
        let next = values
            .iter()
            .position(|&v| v == 0)
            .expect("an unchecked one") as u16;
        assert!(
            next > 0 && next != NEXT && next < count,
            "the next number {next}"
        );
        let before = Vars::read(&mut run);
        assert_eq!(
            (before.state, before.i),
            (S_READY, next),
            "stopped in the middle"
        );
        let (_, after) = call(&mut run, "far_check_end", (speed, ints), false);
        assert_eq!(
            status(&after),
            0,
            "the write succeeded, speed {speed}, ints {ints}"
        );
        assert_eq!(
            table_now(&mut run),
            table_of(built, next, &values),
            "next is the first unchecked"
        );
        assert_eq!(Vars::read(&mut run).state, S_IDLE, "the job is idle");
        // Finished: the screen ends the job when the last step answers CK_DONE.
        let mut run = opened(built, Some(&data), speed);
        call_of(&mut run, "far_check_end", |_| true);
        let values = run.values_here().expect("a table");
        assert!(values.iter().all(|&v| v != 0), "every assertion is checked");
        let (_, after) = call(&mut run, "far_check_end", (speed, ints), false);
        assert_eq!(
            status(&after),
            0,
            "the write succeeded, speed {speed}, ints {ints}"
        );
        assert_eq!(
            table_now(&mut run),
            table_of(built, count, &values),
            "next is N"
        );
        assert_eq!(Vars::read(&mut run).state, S_IDLE, "the job is idle");
    }
}
