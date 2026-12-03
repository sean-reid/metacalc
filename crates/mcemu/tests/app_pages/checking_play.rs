//! The runs of the checking screen whose idle calls the depth tests sample: a whole check, the stops by
//! ON and by CK_PAUSED, the failures and a padded library.

use crate::app::*;
use crate::checking_depth::*;
use crate::checking_errors::damaged;
use crate::checking_frames::*;
use crate::checkrig::*;
use crate::shellrig::*;
use mcemu::Machine;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// The whole of a check with a CRC run: more, a chunk, the run ending, the end.
    Full,
    /// ON at the idle point.
    OnAtIdle,
    /// ON down as the kernel is called.
    Paused,
    /// ON down as the third chunk is called.
    PausedRead,
    /// A table lost between steps.
    Table,
    /// A reader that fails.
    Reader,
    /// A CRC that is wrong.
    Damaged,
    /// Many chunks, then steps, then a stop.
    Padded,
}

pub const PLAYS: [Play; 8] = [
    Play::Table,
    Play::Reader,
    Play::Full,
    Play::OnAtIdle,
    Play::Paused,
    Play::Damaged,
    Play::Padded,
    Play::PausedRead,
];

/// The idle calls of `play` at `speed`, each scenario waiting `lead_us` microseconds after the boot before
/// its first key goes down. With `halt` the run stops at the call of scr_idle of that call, and the run
/// is returned as it stands.
pub fn play(
    play: Play,
    speed: u8,
    mask: bool,
    fill: Fill,
    lead_us: u32,
    halt: Option<usize>,
) -> (Run, Vec<Sample>) {
    let boot = |built: &'static Built, table: Option<&[u8]>| {
        let mut run = Run::boot(built, table);
        run.m().out_port(0x20, speed);
        run.m().run_time(lead_us);
        run.m().press_key(F2);
        run
    };
    let built = proofs();
    match play {
        Play::Full => {
            let mut run = boot(built, None);
            let mut finished = None;
            let all = idle_calls_to(
                "full run",
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |_, _| {},
                |r, s, n| {
                    let Some(at) = finished else {
                        if s.action == REDRAW
                            && !s.carry
                            && r.values_here().is_some_and(|v| v.iter().all(|&x| x != 0))
                        {
                            finished = Some(n);
                            r.m().press_key(F4);
                        }
                        return false;
                    };
                    if n > at {
                        r.m().release_key(F4);
                    }
                    n > at
                },
            );
            if halt.is_none() {
                let end = finished.expect("the check finished");
                assert_eq!(
                    all.len(),
                    end + 1,
                    "one call after the finish, taken for a key"
                );
                assert_eq!(
                    (all[end].action, all[end].carry),
                    (STAY, false),
                    "after the finish the idle call touches nothing"
                );
                let kinds: std::collections::BTreeSet<(u8, bool)> =
                    all[..end].iter().map(|s| (s.action, s.carry)).collect();
                assert!(kinds.contains(&(STAY, true)), "a step that answers more");
                assert!(kinds.contains(&(REDRAW, true)), "a frame and more work");
                assert!(kinds.contains(&(REDRAW, false)), "the end");
            }
            (run, all)
        }
        Play::OnAtIdle => {
            let mut run = boot(built, Some(&empty_table(built)));
            let calls = std::cell::Cell::new(None);
            let all = idle_calls_to(
                "ON at the idle point",
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |r, n| {
                    if n == 4 {
                        calls.set(Some(r.kernel_calls()));
                    }
                },
                |r, _, n| {
                    if n == 3 {
                        r.m().press_key(Machine::KEY_ON);
                    }
                    n > 3 && r.depth() == 1
                },
            );
            if halt.is_none() {
                assert_stop_path("ON at the idle point", &all, true);
                assert_eq!(
                    Some(run.kernel_calls()),
                    calls.get().map(ended),
                    "ON at the idle point: no kernel call was made but check_end's reset"
                );
                assert_eq!(
                    all.last().map(|s| (s.action, s.carry)),
                    Some((REDRAW, true)),
                    "ON popped, which scr_idle answers as a redraw with the new top's work pending: {all:?}"
                );
            }
            (run, all)
        }
        Play::Paused => {
            let mut run = boot(built, Some(&empty_table(built)));
            let calls = std::cell::Cell::new(None);
            let all = idle_calls_to(
                "CK_PAUSED",
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |r, n| {
                    if n == 4 {
                        calls.set(Some(r.kernel_calls()));
                        r.m().press_key(Machine::KEY_ON);
                    }
                },
                |r, _, n| n > 3 && r.depth() == 1,
            );
            if halt.is_none() {
                assert_stop_path("CK_PAUSED", &all, false);
                assert_eq!(
                    Some(run.kernel_calls()),
                    calls.get().map(|mut c| {
                        c[0] += 1;
                        ended(c)
                    }),
                    "CK_PAUSED: the verify was called and stopped, check_end reset the kernel"
                );
                assert_eq!(
                    all.last().map(|s| (s.action, s.carry)),
                    Some((REDRAW, true)),
                    "CK_PAUSED popped: {all:?}"
                );
            }
            (run, all)
        }
        Play::PausedRead => {
            let mut run = boot(padded(), None);
            let all = idle_calls_to(
                "CK_PAUSED from reading",
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |r, n| {
                    if n == 4 {
                        r.m().press_key(Machine::KEY_ON);
                    }
                },
                |r, _, n| n > 3 && r.depth() == 1,
            );
            if halt.is_none() {
                assert_stop_path("CK_PAUSED from reading", &all, false);
                assert_eq!(
                    all.last().map(|s| (s.action, s.carry)),
                    Some((REDRAW, true)),
                    "CK_PAUSED popped: {all:?}"
                );
                assert_eq!(run.crc_calls(), (1, 3), "the paused call was a chunk call");
            }
            (run, all)
        }
        Play::Table | Play::Reader => {
            let table = play == Play::Table;
            let what = if table { "table" } else { "reader" };
            let mut run = boot(built, Some(&empty_table(built)));
            let length = run.shell.app.label("lr_length");
            let all = idle_calls_to(
                what,
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |_, _| {},
                |r, _, n| {
                    if n == 3 {
                        if table {
                            r.m().delete_var(crate::table::VAR);
                        } else {
                            r.m().load_ram(length, &[0, 0, 0]);
                        }
                    }
                    n > 3 && r.top_kind() == KIND_NOTICE
                },
            );
            if halt.is_none() {
                assert_eq!(
                    all.last().map(|s| (s.action, s.carry)),
                    Some((REDRAW, false)),
                    "{what}: the screen was replaced"
                );
            }
            (run, all)
        }
        Play::Damaged => {
            let mut run = boot(damaged(false), None);
            let all = idle_calls_to(
                "damaged CRC",
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |_, _| {},
                |r, _, _| r.top_kind() == KIND_NOTICE,
            );
            if halt.is_none() {
                assert_eq!(
                    all.last().map(|s| (s.action, s.carry)),
                    Some((REDRAW, false))
                );
            }
            (run, all)
        }
        Play::Padded => {
            let mut run = boot(padded(), None);
            let all = idle_calls_to(
                "padded",
                &mut run,
                speed,
                mask,
                fill,
                halt,
                |_, _| {},
                |r, _, n| {
                    n > chunks_of(padded()) + 20 && {
                        r.m().press_key(Machine::KEY_ON);
                        true
                    }
                },
            );
            (run, all)
        }
    }
}
