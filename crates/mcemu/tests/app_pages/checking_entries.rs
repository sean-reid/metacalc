//! The check job's four entries on the entry page, called as the checking screen calls them, with
//! the app installed and a library open, on the stub OS. Each is stopped at the stub's first
//! instruction, where the test sets the speed port, the interrupt state and registers the answer is
//! not, and run to the return. The answers are compared with the header's rules and the host model.

use crate::app::*;
use crate::checking_frames::*;
use crate::checking_returns::{back_of, call_of, opened, to_return};
use crate::checkrig::*;
use crate::realos::BASE;
use crate::table;
use mcemu::Regs;

pub const CK_READY: u8 = 0;
pub const CK_MORE: u8 = 1;
pub const CK_NEED_CRC: u8 = 2;
pub const CK_DONE: u8 = 3;
pub const CK_STORE: u8 = 6;
pub const CK_RANGE: u8 = 7;
pub const CK_BAD_STATE: u8 = 9;
pub const S_IDLE: u8 = 0;
pub const S_CRC_BEGIN: u8 = 1;
pub const S_CRC_RUN: u8 = 2;
pub const S_READY: u8 = 3;
pub const S_STOPPED: u8 = 4;
/// What the registers hold at the call where the answer is not.
pub const SEED_A: u8 = 0x5A;
pub const SEED_B: u8 = 0xA5;
pub const SEED_F: u16 = 0xD7;
/// The table's next number as the run is booted, which no entry leaves in place.
pub const NEXT: u16 = 7;

/// Every speed and interrupt state a call is made in.
pub const MODES: [(u8, bool); 4] = [(0, true), (1, true), (0, false), (1, false)];

/// The job's variables, read at the places check_ram.inc gives them.
#[derive(Clone, PartialEq, Debug)]
pub struct Vars {
    pub params: Vec<u8>,
    pub n: u16,
    pub count: u16,
    pub crc: Vec<u8>,
    pub i: u16,
    pub counts: [u16; 4],
    pub first: u16,
    pub first_st: u8,
    pub have_first: u8,
    pub state: u8,
    pub chunks: u8,
    pub speed: u8,
}

fn words<const N: usize>(bytes: &[u8]) -> [u16; N] {
    std::array::from_fn(|k| u16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]))
}

impl Vars {
    pub fn read(run: &mut Run) -> Vars {
        let at = |name: &str| run.shell.app.label(name);
        let (params, n, count, crc, i, counts, first, first_st, have, state, chunks, speed) = (
            at("ck_params"),
            at("ck_n"),
            at("ck_count"),
            at("ck_crc"),
            at("ck_i"),
            at("ck_counts"),
            at("ck_first"),
            at("ck_first_st"),
            at("ck_have_first"),
            at("ck_state"),
            at("ck_chunks"),
            at("ck_speed"),
        );
        let word = |run: &mut Run, a| words::<1>(&run.peek(a, 2))[0];
        Vars {
            params: run.peek(params, 9),
            n: word(run, n),
            count: word(run, count),
            crc: run.peek(crc, 4),
            i: word(run, i),
            counts: words(&run.peek(counts, 8)),
            first: word(run, first),
            first_st: run.peek(first_st, 1)[0],
            have_first: run.peek(have, 1)[0],
            state: run.peek(state, 1)[0],
            chunks: run.peek(chunks, 1)[0],
            speed: run.peek(speed, 1)[0],
        }
    }

    /// What check_begin leaves for a library of `count` assertions with `crc`, called with
    /// `page`, `n` and the speed port `speed`, when it answers with `state` and the counts and
    /// cursor of a table.
    pub fn begun(page: u8, n: u16, (count, crc): (u16, &[u8]), speed: u8) -> Vars {
        let mut params = vec![0xFF; 9];
        params[0] = page;
        Vars {
            params,
            n,
            count,
            crc: crc.to_vec(),
            i: 0,
            counts: [0; 4],
            first: 0,
            first_st: 0,
            have_first: 0,
            state: S_IDLE,
            chunks: 0,
            speed,
        }
    }
}

/// How many of `values` hold each of 0 to 3.
pub fn counts_of(values: &[u8]) -> [u16; 4] {
    let mut counts = [0; 4];
    for &v in values {
        counts[usize::from(v)] += 1;
    }
    counts
}

/// A call stopped at its stub's first instruction, run to the return in `mode` with A, B and the
/// flags seeded. Returns the registers at the call as set and at the return, after the checks that
/// hold for every entry: the stack balanced, IY kept, port 6 on the entry page, the speed and the
/// interrupt state as at the call.
pub fn call(run: &mut Run, stub: &str, (speed, ints): (u8, bool), keep_a: bool) -> (Regs, Regs) {
    assert_eq!(
        run.m().regs().pc,
        run.shell.app.label(stub),
        "stopped at {stub}"
    );
    run.m().out_port(0x20, speed);
    let mut at = run.m().regs();
    at.iff1 = u8::from(ints);
    at.iff2 = u8::from(ints);
    at.bc = u16::from(SEED_B) << 8 | (at.bc & 0xFF);
    at.af = if keep_a {
        at.af & 0xFF00 | SEED_F
    } else {
        u16::from(SEED_A) << 8 | SEED_F
    };
    run.m().set_regs(&at);
    let back = back_of(run, &at);
    let after = to_return(run, &at, back);
    assert_eq!(after.iy, at.iy, "{stub}: IY");
    assert_eq!(run.m().in_port(6), BASE, "{stub}: port 6 on the entry page");
    assert_eq!(run.m().in_port(0x20) & 1, speed, "{stub}: the speed");
    assert_eq!(
        (after.iff1, after.iff2),
        (at.iff1, at.iff2),
        "{stub}: the interrupt state"
    );
    (at, after)
}

pub fn status(after: &Regs) -> u8 {
    (after.af >> 8) as u8
}

/// The table in RAM, which is there.
pub fn table_now(run: &mut Run) -> Vec<u8> {
    run.raw_table_here().expect("the table is in RAM")
}

/// The proofs library's values after the host's verdicts for the first `n` assertions.
pub fn host_values(built: &Built, n: usize) -> Vec<u8> {
    expected_values(built, &host_verdicts(built.library.as_ref().unwrap()), n)
}

/// The table of `built` holding `values` with `next` as its next number.
pub fn table_of(built: &Built, next: u16, values: &[u8]) -> Vec<u8> {
    let (crc, count) = table::header_of(built.library.as_ref().unwrap());
    table::bytes(crc, count, next, values)
}

/// Fills the job's variables, as far as check_ram.inc gives them, with a byte the entry zeroes.
pub fn fill_variables(run: &mut Run) {
    let at = run.shell.app.label("ck_params");
    let len = usize::from(run.shell.app.label("CK_USED"));
    assert!(len > 30, "the job's variables are {len} bytes");
    run.shell.app.poke(at, &vec![0xA5; len]);
}

/// check_begin with a table: CK_READY, the counts of the table's first N, the cursor at its next
/// number when none of the entries below it is 0, and the table as it was. N is the library's
/// count and one less.
#[test]
fn far_check_begin_with_a_table_answers_ready_and_counts_the_first_n() {
    let built = proofs();
    let library = built.library.as_ref().unwrap();
    let (crc, count) = table::header_of(library);
    let values: Vec<u8> = (0..count)
        .map(|i| {
            if i < 5 {
                1 + (i % 3) as u8
            } else {
                (i % 4) as u8
            }
        })
        .collect();
    let data = table_of(built, 5, &values);
    for (speed, ints) in MODES {
        for n in [count, count - 1] {
            let mut run = opened(built, Some(&data), speed);
            call_of(&mut run, "far_check_begin", |_| true);
            fill_variables(&mut run);
            let mut regs = run.m().regs();
            regs.de = n;
            run.m().set_regs(&regs);
            let page = (regs.af >> 8) as u8;
            assert!(
                page > CK_BAD_STATE,
                "the library's page {page} is no answer"
            );
            let (_, after) = call(&mut run, "far_check_begin", (speed, ints), true);
            assert_eq!(
                status(&after),
                CK_READY,
                "n {n}, speed {speed}, ints {ints}"
            );
            let mut want = Vars::begun(page, n, (count, &crc), speed);
            want.state = S_READY;
            want.i = 5;
            want.counts = counts_of(&values[..usize::from(n)]);
            assert_eq!(
                Vars::read(&mut run),
                want,
                "n {n}, speed {speed}, ints {ints}"
            );
            assert_eq!(table_now(&mut run), data, "begin leaves the table alone");
        }
    }
}

/// check_begin with no table: CK_NEED_CRC, the job waiting to start the CRC run, no table made.
#[test]
fn far_check_begin_without_a_table_answers_need_crc_and_makes_none() {
    let built = padded();
    let library = built.library.as_ref().unwrap();
    let (crc, count) = table::header_of(library);
    for (speed, ints) in MODES {
        let mut run = opened(built, None, speed);
        call_of(&mut run, "far_check_begin", |_| true);
        fill_variables(&mut run);
        let regs = run.m().regs();
        let page = (regs.af >> 8) as u8;
        assert_eq!(regs.de, count, "the screen passes the stage's end");
        assert!(
            page > CK_BAD_STATE,
            "the library's page {page} is no answer"
        );
        let (_, after) = call(&mut run, "far_check_begin", (speed, ints), true);
        assert_eq!(status(&after), CK_NEED_CRC, "speed {speed}, ints {ints}");
        let mut want = Vars::begun(page, count, (count, &crc), speed);
        want.state = S_CRC_BEGIN;
        assert_eq!(Vars::read(&mut run), want, "speed {speed}, ints {ints}");
        assert!(run.raw_table_here().is_none(), "no table was created");
    }
}

/// check_begin with an N above the count, one over and the count itself: CK_RANGE for the first,
/// the job's variables zero but the ones it read, and the table as it was.
#[test]
fn far_check_begin_with_an_n_above_the_count_answers_range_and_does_nothing_more() {
    let built = proofs();
    let library = built.library.as_ref().unwrap();
    let (_, count) = table::header_of(library);
    let data = table_of(built, 5, &vec![0; usize::from(count)]);
    for (speed, ints) in MODES {
        let mut run = opened(built, Some(&data), speed);
        call_of(&mut run, "far_check_begin", |_| true);
        fill_variables(&mut run);
        let mut regs = run.m().regs();
        regs.de = count + 1;
        run.m().set_regs(&regs);
        let page = (regs.af >> 8) as u8;
        assert!(
            page > CK_BAD_STATE,
            "the library's page {page} is no answer"
        );
        let (_, after) = call(&mut run, "far_check_begin", (speed, ints), true);
        assert_eq!(status(&after), CK_RANGE, "speed {speed}, ints {ints}");
        let mut want = Vars::begun(page, count + 1, (count, &[0; 4]), speed);
        want.state = S_IDLE;
        assert_eq!(Vars::read(&mut run), want, "speed {speed}, ints {ints}");
        assert_eq!(table_now(&mut run), data, "the table is as it was");
    }
}

/// The CRC run: the first call starts it, a middle call reads a chunk, the call that ends it opens
/// the table and the job is ready; each answers as check.inc's header says.
#[test]
fn far_check_crc_step_starts_reads_and_ends_the_run_as_the_header_says() {
    let built = padded();
    let library = built.library.as_ref().unwrap();
    let (_, count) = table::header_of(library);
    let chunks = chunks_of(built);
    assert!(chunks > 3, "a library of several chunks");
    for (speed, ints) in MODES {
        // The first call: the run starts, nothing is read.
        let mut run = opened(built, None, speed);
        call_of(&mut run, "far_check_crc_step", |r| r.crc_calls() == (0, 0));
        let before = Vars::read(&mut run);
        assert_eq!(before.state, S_CRC_BEGIN, "the job waits to start the run");
        let (_, after) = call(&mut run, "far_check_crc_step", (speed, ints), false);
        assert_eq!(
            status(&after),
            CK_MORE,
            "the first call, speed {speed}, ints {ints}"
        );
        assert_eq!(
            run.crc_calls(),
            (1, 0),
            "the kernel's run began, nothing read"
        );
        let vars = Vars::read(&mut run);
        assert_eq!((vars.state, vars.chunks), (S_CRC_RUN, 0));
        // A middle call: one chunk more.
        let mut run = opened(built, None, speed);
        call_of(&mut run, "far_check_crc_step", |r| r.crc_calls() == (1, 2));
        let before = Vars::read(&mut run);
        assert_eq!((before.state, before.chunks), (S_CRC_RUN, 2));
        let (_, after) = call(&mut run, "far_check_crc_step", (speed, ints), false);
        assert_eq!(
            status(&after),
            CK_MORE,
            "a middle call, speed {speed}, ints {ints}"
        );
        assert_eq!(run.crc_calls(), (1, 3), "one chunk read");
        let vars = Vars::read(&mut run);
        assert_eq!((vars.state, vars.chunks), (S_CRC_RUN, 3));
        // The call that ends the run: the table is made and the job is ready over the first N.
        let mut run = opened(built, None, speed);
        let last = (chunks - 1) as u16;
        call_of(&mut run, "far_check_crc_step", |r| {
            r.crc_calls() == (1, last)
        });
        assert!(
            run.raw_table_here().is_none(),
            "no table before the last chunk"
        );
        let before = Vars::read(&mut run);
        assert_eq!((before.state, before.chunks), (S_CRC_RUN, last as u8));
        let (_, after) = call(&mut run, "far_check_crc_step", (speed, ints), false);
        assert_eq!(
            status(&after),
            CK_READY,
            "the call that ends the run, speed {speed}, ints {ints}"
        );
        assert_eq!(run.crc_calls(), (1, last + 1), "the last chunk read");
        let vars = Vars::read(&mut run);
        assert_eq!(
            (vars.state, vars.i, vars.counts, vars.chunks),
            (S_READY, 0, [count, 0, 0, 0], last as u8),
            "ready over the first N, none checked"
        );
        assert_eq!(
            table_now(&mut run),
            empty_table(built),
            "the table opened is empty, its next number 0"
        );
    }
}
