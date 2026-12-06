use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::state::State;
use crate::support::*;
use mcedit::oracle::drive;
use mcedit::{Act, Catalog, Error, Saved, Step, Trial};
use mcpack::mm::{Database, Grammar};
use std::rc::Rc;

const FIXTURES: [&str; 3] = ["a1i", "t1", "bk"];

fn logs(db: &Database, catalog: &Rc<Catalog>) -> Vec<(&'static str, Vec<u8>, usize)> {
    FIXTURES
        .iter()
        .map(|&label| {
            let driven = drive(catalog, db.find(label).unwrap()).unwrap();
            let steps = driven.trial.log().len();
            (label, driven.trial.save(None), steps)
        })
        .collect()
}

/// A session replayed from a log's bytes, cut into slices of `budget` steps with the log's
/// buffer moved between slices, has the session bytes the step-by-step run has, and leaves the
/// log's bytes alone.
#[test]
fn a_replay_from_bytes_equals_the_run_step_by_step_at_every_cut() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let mut cuts = 0;
    for (label, bytes, steps) in logs(&db, &catalog) {
        assert!(steps >= 2, "{label}: {steps} steps");
        let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
        let mut direct = Both::start(&library, WS_BELOW, &mirror, label).unwrap();
        for logged in driven.trial.log() {
            let (status, error) = direct.step(logged.step.goal, logged.step.act);
            assert_eq!((status, error), (OK, None));
            direct.compare(label);
        }
        let want = State::read(&mut direct.eg).session();
        for budget in [1u16, 3, 0] {
            for base in [WS_BELOW, WS_ABOVE] {
                let mut eg = Eg::new(&library, base);
                eg.rig.poke(base, &vec![0x5A; k("EG_SIZE")]);
                let out = eg.open(LOG_AT, &bytes);
                assert_eq!(out.status(), OK, "{label} open");
                assert_eq!(eg.var("V_STATE"), 0xA5);
                assert_eq!(eg.var("V_RINDEX"), 0);
                let mut slices = 0;
                let mut at = LOG_AT;
                loop {
                    let before = eg.var("V_RINDEX");
                    let out = eg.replay(at, budget);
                    let done = usize::from(eg.var("V_RINDEX") - before);
                    slices += 1;
                    assert!(slices <= steps + 1, "{label}: the replay does not end");
                    match out.status() {
                        MORE => {
                            assert_eq!(done, usize::from(budget), "{label}: a full slice");
                            let next = if at == LOG_AT { LOG_MOVED } else { LOG_AT };
                            let copy = eg.rig.peek(at, bytes.len());
                            eg.rig.poke(next, &copy);
                            at = next;
                            eg.move_to(if eg.base == base { WS_ACROSS } else { base });
                        }
                        OK => break,
                        s => panic!("{label} replay status {s}"),
                    }
                }
                let expected = match budget {
                    0 => 1,
                    b => steps.div_ceil(usize::from(b)),
                };
                assert_eq!(slices, expected, "{label} at budget {budget}");
                let st = State::read(&mut eg);
                assert_eq!(
                    st.session(),
                    want,
                    "{label} at budget {budget} at {base:04X}"
                );
                assert_eq!(eg.rig.peek(at, bytes.len()), bytes);
                cuts += 1;
            }
        }
    }
    assert_eq!(cuts, 3 * 3 * 2);
}

fn put_sum(bytes: &mut [u8]) {
    let sum = bytes[..14]
        .iter()
        .chain(&bytes[16..])
        .fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
}

/// One damaged log: the model's reason, the engine's sub-code and the position it names.
struct Damaged {
    name: &'static str,
    bytes: Vec<u8>,
    saved: Saved,
    sub: u8,
    at: u16,
}

fn damaged(good: &[u8], other_library: u32, axiom: u16) -> Vec<Damaged> {
    let mut out = Vec::new();
    let mut add = |name, saved, sub, at, f: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = good.to_vec();
        f(&mut bytes);
        out.push(Damaged {
            name,
            bytes,
            saved,
            sub,
            at,
        });
    };
    add("short", Saved::Length, LOG_LENGTH, 0, &|b| b.truncate(15));
    add("truncated", Saved::Length, LOG_LENGTH, 0, &|b| {
        b.truncate(b.len() - 2)
    });
    add("magic", Saved::Magic, LOG_MAGIC, 0, &|b| b[3] = b'Q');
    add("version", Saved::Version, LOG_VERSION, 0, &|b| b[4] = 2);
    add("library", Saved::Library, LOG_LIBRARY, 0, &|b| {
        b[5..9].copy_from_slice(&other_library.to_le_bytes())
    });
    add("sum", Saved::Sum, LOG_SUM, 0, &|b| b[16] ^= 1);
    add("theorem", Saved::Theorem, LOG_THEOREM, 0, &|b| {
        b[9..11].copy_from_slice(&axiom.to_le_bytes());
        put_sum(b)
    });
    add("tag", Saved::Tag(1), LOG_TAG, 1, &|b| {
        b[16 + 3 + 2] |= 0x80;
        put_sum(b)
    });
    add("mark", Saved::GroupMark, LOG_MARK, 0, &|b| {
        b[16] &= 0x7F;
        put_sum(b)
    });
    add(
        "assertion",
        Saved::Replay(1, Box::new(Error::NotAnAssertion)),
        LOG_REPLAY,
        1,
        &|b| {
            b[16 + 3 + 1] = 0xFF;
            b[16 + 3 + 2] = 0x3F;
            put_sum(b)
        },
    );
    add(
        "hypothesis",
        Saved::Replay(1, Box::new(Error::NotAHypothesis)),
        LOG_REPLAY,
        1,
        &|b| {
            b[16 + 3 + 1] = 0xFF;
            b[16 + 3 + 2] = 0x40;
            put_sum(b)
        },
    );
    out
}

/// Every reason the model gives for bytes that do not open is a distinct sub-code of the engine's
/// BAD_LOG with the same position, and no session is left.
#[test]
fn a_log_the_model_refuses_is_refused_with_its_reason_and_leaves_no_session() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let good = logs(&db, &catalog)
        .into_iter()
        .find(|l| l.0 == "t1")
        .unwrap()
        .1;
    let axiom = mirror.number("ax-1") as u16;
    let cases = damaged(&good, crc(&library) ^ 1, axiom);
    let mut seen = std::collections::BTreeSet::new();
    for case in &cases {
        let model = Trial::open(catalog.clone(), &case.bytes).err();
        assert_eq!(
            model,
            Some(Error::Saved(case.saved.clone())),
            "{}",
            case.name
        );
        let mut eg = Eg::new(&library, WS_ABOVE);
        assert_eq!(eg.start(mirror.number("t1")), OK);
        assert_eq!(eg.var("V_STATE"), 0xA5, "a session to lose");
        let out = eg.open(LOG_AT, &case.bytes);
        assert_eq!(out.status(), BAD_LOG, "{}", case.name);
        assert_eq!((out.bc >> 8) as u8, case.sub, "{}: reason", case.name);
        assert_eq!(out.de, case.at, "{}: position", case.name);
        assert_eq!(eg.var("V_STATE"), 0, "{}: no session", case.name);
        let regs = eg.regs(0, 0);
        assert_eq!(
            eg.call("EG_APPLY", regs).status(),
            NO_SESSION,
            "{}",
            case.name
        );
        assert_eq!(eg.replay(LOG_AT, 0).status(), NO_SESSION, "{}", case.name);
        seen.insert(case.sub);
    }
    assert_eq!(seen.len(), 9, "every reason is present");
    assert_eq!(cases.len(), 11);
}

/// A step the engine refuses on replay is refused with its own status in C, the position in DE,
/// and the session gone, as the model's Replay(i).
#[test]
fn a_step_that_does_not_replay_is_refused_with_its_status_and_position() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let good = logs(&db, &catalog)
        .into_iter()
        .find(|l| l.0 == "t1")
        .unwrap()
        .1;
    let mut bad = good.clone();
    bad[16 + 3] = 0x80 | 7;
    put_sum(&mut bad);
    assert_eq!(
        Trial::open(catalog.clone(), &bad).err(),
        Some(Error::Saved(Saved::Replay(1, Box::new(Error::NoSuchGoal))))
    );
    let mut eg = Eg::new(&library, WS_BELOW);
    let out = eg.open(LOG_AT, &bad);
    assert_eq!(
        out.status(),
        OK,
        "the step is only found when it is replayed"
    );
    let out = eg.replay(LOG_AT, 1);
    assert_eq!(out.status(), MORE);
    let out = eg.replay(LOG_AT, 1);
    assert_eq!(out.status(), BAD_LOG);
    assert_eq!(((out.bc >> 8) as u8, out.bc as u8), (LOG_REPLAY, NO_GOAL));
    assert_eq!(out.de, 1);
    assert_eq!(eg.var("V_STATE"), 0);
    assert_eq!(eg.replay(LOG_AT, 1).status(), NO_SESSION);
}

/// Undo drops the last group and replays the rest, on the model and on the Z80 the same.
#[test]
fn undo_drops_the_last_group_and_the_session_equals_the_models() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let mp = db.find("ax-mp").unwrap();
    let ak = db.find("ax-k").unwrap();
    let hyp = db.find("bk.1").unwrap();
    let mut trial = Trial::start(catalog.clone(), db.find("bk").unwrap()).unwrap();
    trial.set_finish(false);
    let group = [
        Step {
            goal: 0,
            act: Act::Apply(mp),
        },
        Step {
            goal: 2,
            act: Act::Apply(ak),
        },
    ];
    trial.group(&group).unwrap();
    trial.close(1, hyp).unwrap();
    let bytes = trial.save(Some(1));
    assert_eq!(bytes.len(), 16 + 9);
    assert_eq!(bytes[16] & 0x80, 0x80);
    assert_eq!(
        bytes[19] & 0x80,
        0,
        "the second step of a group has no mark"
    );
    assert_eq!(bytes[22] & 0x80, 0x80);
    let mut eg = Eg::new(&library, WS_ACROSS);
    assert_eq!(eg.open(LOG_AT, &bytes).status(), OK);
    assert_eq!(eg.replay(LOG_AT, 0).status(), OK);
    let mut both = Both::opened(eg, &mirror, &bytes, "bk");
    both.compare("bk reopened");
    let mut dropped = Vec::new();
    for round in 0..3 {
        let model = both.trial.undo();
        let out = both.eg.undo(LOG_AT);
        match model {
            Ok(goal) => {
                assert_eq!(out.status(), OK, "undo {round}");
                assert_eq!(
                    u32::from(out.de as u8),
                    goal,
                    "undo {round}: the group's goal"
                );
                assert_eq!(both.eg.var("V_STATE"), 0xA5);
                assert_eq!(both.eg.var("V_NGOAL"), 1, "a fresh session");
                assert_eq!(both.eg.var("V_RINDEX"), 0);
                loop {
                    match both.eg.replay(LOG_AT, 1).status() {
                        MORE => {}
                        OK => break,
                        s => panic!("undo {round} replay {s}"),
                    }
                }
                both.compare(&format!("after undo {round}"));
                dropped.push(goal);
            }
            Err(Error::NothingToUndo) => {
                assert_eq!(out.status(), UNDO_NONE);
                assert_eq!(both.eg.var("V_STATE"), 0xA5, "nothing changed");
            }
            Err(e) => panic!("{e:?}"),
        }
    }
    assert_eq!(
        dropped,
        [1, 0],
        "the close, then the group of two, then nothing"
    );
}

/// The log is the caller's buffer and the engine reads it again at every slice: whatever the
/// bytes become between two slices, the engine writes nothing outside its workspace, its fixed
/// block, the reader's state and the stack, and a log that no longer replays leaves no session.
#[test]
fn a_log_that_changes_between_slices_cannot_make_the_engine_write_outside_its_memory() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let good = logs(&db, &catalog)
        .into_iter()
        .find(|l| l.0 == "bk")
        .unwrap()
        .1;
    let steps = (good.len() - 16) / 3;
    assert!(steps >= 3);
    let mut cases: Vec<Vec<u8>> = Vec::new();
    for count in [0xFFu8, 97, 96, 0] {
        let mut b = good.clone();
        b[12] = count;
        cases.push(b);
    }
    let mut seed = 0x2545_F491u32;
    for _ in 0..24 {
        let mut b = good.clone();
        for byte in &mut b[16..] {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *byte = seed as u8;
        }
        cases.push(b);
    }
    let (mut refused, mut finished) = (0, 0);
    for (n, bad) in cases.iter().enumerate() {
        let mut eg = Eg::new(&library, WS_ABOVE);
        assert_eq!(eg.open(LOG_AT, &good).status(), OK);
        assert_eq!(eg.replay(LOG_AT, 1).status(), MORE);
        eg.rig.poke(LOG_AT, bad);
        let mut status = MORE;
        let mut reason = 0;
        let stray = eg.strays(|eg| {
            for _ in 0..=steps {
                let out = eg.replay(LOG_AT, 1);
                (status, reason) = (out.status(), (out.bc >> 8) as u8);
                if status != MORE {
                    break;
                }
            }
        });
        if n < 2 {
            assert_eq!(
                (status, reason),
                (BAD_LOG, LOG_LENGTH),
                "case {n}: a count past 96"
            );
        }
        assert_eq!(
            stray,
            Vec::<u16>::new(),
            "case {n}: writes outside its memory"
        );
        assert_ne!(status, MORE, "case {n}: the replay does not end");
        match status {
            BAD_LOG => {
                refused += 1;
                assert_eq!(eg.var("V_STATE"), 0, "case {n}: no session");
            }
            OK => finished += 1,
            s => panic!("case {n}: status {s}"),
        }
    }
    println!(
        "{refused} of {} changed logs refused, {finished} replayed",
        cases.len()
    );
    assert!(refused >= 5 && finished >= 1);
}

fn bk_log() -> (Vec<u8>, Vec<u8>) {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let good = logs(&db, &catalog)
        .into_iter()
        .find(|l| l.0 == "bk")
        .unwrap()
        .1;
    assert!((good.len() - 16) / 3 >= 3);
    (library, good)
}

/// A step count whose low byte is a real count and whose high byte is not zero is over 96:
/// nothing is cut and nothing is replayed.
#[test]
fn undo_refuses_a_step_count_over_255_whatever_its_low_byte_says() {
    let (library, good) = bk_log();
    for high in [1u8, 0x80] {
        let mut eg = Eg::new(&library, WS_BELOW);
        assert_eq!(eg.open(LOG_AT, &good).status(), OK);
        assert_eq!(eg.replay(LOG_AT, 0).status(), OK);
        let session = State::read(&mut eg).session();
        let mut bad = good.clone();
        bad[13] = high;
        eg.rig.poke(LOG_AT, &bad);
        let mut status = OK;
        let stray = eg.strays(|eg| status = eg.undo(LOG_AT).status());
        assert_eq!(stray, Vec::<u16>::new());
        assert_eq!(
            status,
            UNDO_NONE,
            "a count of {:#06X}",
            u16::from(high) << 8 | u16::from(good[12])
        );
        assert_eq!(eg.rig.peek(LOG_AT, bad.len()), bad, "the log is as it was");
        assert_eq!(State::read(&mut eg).session(), session);
    }
    let mut eg = Eg::new(&library, WS_BELOW);
    assert_eq!(eg.open(LOG_AT, &good).status(), OK);
    assert_eq!(eg.replay(LOG_AT, 0).status(), OK);
    assert_eq!(
        eg.undo(LOG_AT).status(),
        OK,
        "the same log with a count under 256 is cut"
    );
}

/// A tag of 2 or 3 (bit 7 of a step's word) in a log that changed after eg_open is refused at its
/// step, as eg_open refuses it, and leaves no session.
#[test]
fn replay_refuses_a_tag_with_bit_7_set_where_the_log_changed_between_slices() {
    let (library, good) = bk_log();
    for tag in [0x80u8, 0xC0] {
        let mut eg = Eg::new(&library, WS_BELOW);
        assert_eq!(eg.open(LOG_AT, &good).status(), OK);
        assert_eq!(eg.replay(LOG_AT, 1).status(), MORE);
        let mut bad = good.clone();
        let word = 16 + 3 + 2;
        bad[word] = (bad[word] & 0x3F) | tag;
        eg.rig.poke(LOG_AT, &bad);
        let mut out = Out::default();
        let stray = eg.strays(|eg| out = eg.replay(LOG_AT, 1));
        assert_eq!(stray, Vec::<u16>::new());
        assert_eq!(out.status(), BAD_LOG, "tag {tag:#04X}");
        assert_eq!(((out.bc >> 8) as u8, out.de), (LOG_TAG, 1));
        assert_eq!(eg.var("V_STATE"), 0);
        assert_eq!(eg.var("V_RINDEX"), 1);
    }
}
