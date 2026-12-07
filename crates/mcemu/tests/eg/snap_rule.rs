use crate::caps::{apply, dv_src, lib, run};
use crate::rig::*;
use crate::snap::*;
use crate::state::State;
use mcedit::Step;

const SAVED: u8 = 1;
const VALID: u8 = 2;

/// What a refused undo or restore leaves alone: the session, the copy and the log. The scratch
/// variables the log cut writes before it finds no group are not part of it.
fn kept(b: &mut crate::oracle::Both) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let st = crate::state::State::read(&mut b.eg);
    (st.session(), st.snap(), b.eg.log_bytes(b.log_at))
}

fn snap_byte(b: &mut crate::oracle::Both) -> u8 {
    b.eg.var("V_SNAP")
}

/// A refused step in a group leaves the copy as it was, valid; the restore then puts the group
/// back, as the model's group does.
#[test]
fn a_refused_step_in_a_group_leaves_the_copy_valid_and_the_restore_rolls_the_group_back() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_ABOVE, |b, steps| {
            assert_eq!(snap_byte(b), 0);
            assert_eq!(b.eg.save().status(), OK);
            assert_eq!(snap_byte(b), SAVED, "saved, no step taken");
            assert_eq!(take(b, steps[0], true), OK);
            assert_eq!(snap_byte(b), VALID, "the first accepted step validates it");
            let (kept, log) = (b.snapshot(), b.eg.log_bytes(b.log_at));
            assert_eq!(take(b, steps[0], false), NOT_OPEN);
            assert_eq!(snap_byte(b), VALID, "a refused step leaves it as it was");
            assert!(b.snapshot() == kept && b.eg.log_bytes(b.log_at) == log);
            let model = b.trial.group(&[steps[0], steps[0]]);
            assert_eq!(model, Err(mcedit::Error::GoalNotOpen));
            assert_eq!(b.eg.restore(b.log_at).status(), OK);
            assert_eq!(snap_byte(b), 0, "the restore consumes it");
            b.compare("the group rolled back by the restore");
        });
    });
}

/// A group of only refused steps leaves the session and the log as they were and the copy saved
/// but not valid: a restore is refused and an undo takes the older group, by replay.
#[test]
fn a_group_of_only_refused_steps_leaves_a_copy_a_restore_will_not_use() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_BELOW, |b, steps| {
            assert_eq!(press(b, &steps[..1], "older group"), Pressed::Done);
            assert_eq!(snap_byte(b), VALID);
            assert_eq!(b.eg.save().status(), OK);
            let (kept, log) = (b.snapshot(), b.eg.log_bytes(b.log_at));
            assert_eq!(snap_byte(b), SAVED);
            assert_eq!(take(b, steps[0], true), NOT_OPEN);
            assert_eq!(snap_byte(b), SAVED, "no step was taken");
            assert!(b.snapshot() == kept && b.eg.log_bytes(b.log_at) == log);
            let before = whole(b);
            assert_eq!(b.eg.restore(b.log_at).status(), NO_SNAP);
            assert!(whole(b) == before, "the refused restore changed something");
            b.compare("the older group still taken");
            assert_eq!(b.eg.undo(b.log_at).status(), OK);
            assert_eq!(b.eg.replay(b.log_at, 0).status(), OK);
            b.trial.undo().unwrap();
            b.show(b.screen);
            b.compare("the older group undone by the replay");
        });
    });
}

/// eg_start, eg_open (also a refused one) and eg_replay each leave no copy.
#[test]
fn a_start_an_open_and_a_replay_leave_no_copy() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_BELOW, |b, steps| {
            let number = b.mirror.number("t1");
            assert_eq!(press(b, &steps[..1], "one group"), Pressed::Done);
            assert_eq!(press(b, &steps[1..2], "two groups"), Pressed::Done);
            assert_eq!(snap_byte(b), VALID);
            assert_eq!(b.eg.start(number), OK);
            assert_eq!(snap_byte(b), 0, "eg_start");
            assert_eq!(b.eg.restore(b.log_at).status(), NO_SNAP);
            assert_eq!(b.eg.save().status(), OK);
            assert_eq!(snap_byte(b), SAVED);
            assert_eq!(b.eg.start(number), OK);
            assert_eq!(snap_byte(b), 0, "eg_start after a save");

            let log = b.eg.log_bytes(b.log_at);
            assert_eq!(b.eg.save().status(), OK);
            assert_eq!(b.eg.open(b.log_at, &log).status(), OK);
            assert_eq!(snap_byte(b), 0, "eg_open after a save");
            assert_eq!(b.eg.save().status(), OK);
            assert_eq!(b.eg.replay(b.log_at, 0).status(), OK);
            assert_eq!(snap_byte(b), 0, "eg_replay, whose steps came after a save");
            assert_eq!(b.eg.restore(b.log_at).status(), NO_SNAP);
            b.compare("opened and replayed");

            assert_eq!(press(b, &steps[2..3], "one more"), Pressed::Done);
            assert_eq!(snap_byte(b), VALID);
            let cut = b.eg.log_bytes(b.log_at);
            assert_eq!(b.eg.open(b.log_at, &cut[..cut.len() - 1]).status(), BAD_LOG);
            assert_eq!(snap_byte(b), 0, "a refused eg_open");
            assert_eq!(b.eg.restore(b.log_at).status(), NO_SESSION);
        });
    });
}

/// eg_undo leaves no copy; where it finds no group it changes nothing, the copy included; a
/// restore with no marked step in the log changes nothing either and keeps the copy valid.
#[test]
fn an_undo_leaves_no_copy_and_a_refused_undo_or_restore_keeps_what_there_is() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_ABOVE, |b, steps| {
            assert_eq!(b.eg.save().status(), OK);
            let before = kept(b);
            assert_eq!(b.eg.undo(b.log_at).status(), UNDO_NONE);
            assert!(kept(b) == before, "an undo with nothing to undo");
            assert_eq!(snap_byte(b), SAVED);

            let unlogged = b.entry_of(steps[0].act);
            let mut regs = b.eg.regs(steps[0].goal as u8, unlogged.1);
            regs.de = 0;
            assert_eq!(b.eg.call(unlogged.0, regs).status(), OK);
            assert_eq!(snap_byte(b), VALID);
            let before = kept(b);
            assert_eq!(b.eg.restore(b.log_at).status(), UNDO_NONE);
            assert!(kept(b) == before, "a restore with no group in the log");
            assert_eq!(snap_byte(b), VALID);
        });
        fx.run("t1", WS_ABOVE, |b, steps| {
            assert_eq!(press(b, &steps[..2], "two groups"), Pressed::Done);
            assert_eq!(snap_byte(b), VALID);
            assert_eq!(b.eg.undo(b.log_at).status(), OK);
            assert_eq!(snap_byte(b), 0, "eg_undo");
            assert_eq!(b.eg.restore(b.log_at).status(), NO_SNAP);
        });
    });
}

/// Without a session both entries answer so and change nothing.
#[test]
fn without_a_session_a_save_and_a_restore_change_nothing() {
    let fx = Fx::new();
    both_interrupt_states(|| {
        fx.run("t1", WS_BELOW, |b, steps| {
            assert_eq!(press(b, &steps[..1], "a group"), Pressed::Done);
            b.eg.rig.poke(b.eg.base + k("V_STATE") as u16, &[0]);
            let before = whole(b);
            assert_eq!(b.eg.save().status(), NO_SESSION);
            assert_eq!(b.eg.restore(b.log_at).status(), NO_SESSION);
            assert!(whole(b) == before);
            assert_eq!(snap_byte(b), VALID, "the byte is not looked at");
        });
    });
}

/// The workspace moved between the save and the steps, and between the steps and the restore.
#[test]
fn a_workspace_moved_between_the_save_the_steps_and_the_restore_is_restored() {
    let fx = Fx::new();
    let mut moved = 0;
    for label in ["a1i", "t1", "bk"] {
        for chunk in [1, 2] {
            fx.run(label, WS_BELOW, |b, steps| {
                let places = [WS_ABOVE, WS_ACROSS, WS_BELOW, WS_ABOVE];
                for (n, group) in steps.chunks(chunk).enumerate() {
                    let ctx = format!("{label} group {n} of {chunk}");
                    assert_eq!(press_at(b, group, &ctx, &places), Pressed::Done);
                    b.compare(&format!("{ctx} taken"));
                    let to = places[(n + 1) % places.len()];
                    let to = if to == b.eg.base { WS_BELOW } else { to };
                    b.eg.move_to(to);
                    assert_eq!(b.eg.restore(b.log_at).status(), OK, "{ctx}: restore");
                    b.trial.undo().unwrap();
                    b.show(b.screen);
                    b.compare(&format!("{ctx} restored at {to:04X}"));
                    assert_eq!(press(b, group, &ctx), Pressed::Done);
                    moved += 1;
                }
            });
        }
    }
    println!("{moved} groups moved");
    assert_eq!(moved, 15);
}

fn held(b: &mut crate::oracle::Both) -> usize {
    let st = State::read(&mut b.eg);
    (0..st.conds()).filter(|&i| st.condition_done(i)).count()
}

/// The held bits are the last bytes of the copy: the copy ends where the arities begin, and the
/// bits end there.
#[test]
fn the_copy_ends_at_the_arities_and_the_held_bits_end_there() {
    assert_eq!(k("EG_SNAP_SIZE"), k("EG_ARITY"));
    assert_eq!(k("EG_DONE") + k("EG_DONE_SIZE"), k("EG_ARITY"));
}

/// A group applying an assertion with distinct variable pairs sets held bits: the restore clears
/// the ones the group set (the copy has none), and after an earlier such group, which the copy
/// holds, puts back those and no more. Both are compared with the model after Trial::undo and
/// with eg_undo and a replay.
#[test]
fn the_held_bits_come_back_with_the_copy() {
    let l = lib(&dv_src());
    run(&l, "t", WS_ACROSS, |b| {
        let dvk = apply(b, "dvk");
        assert_eq!(held(b), 0, "no held bit before the first group");
        let before = b.eg.var("V_NCOND");
        undo_both_ways_seen(b, &[Step { goal: 0, act: dvk }], "first group", |b| {
            assert!(b.eg.var("V_NCOND") > before);
            assert!(held(b) > 0, "the group set held bits");
        });
        let (conds, bits) = (b.eg.var("V_NCOND"), held(b));
        assert!(conds > before && bits > 0, "the first group stayed");
        let goal = b.trial.session().goal_count() as u32 - 1;
        undo_both_ways_seen(b, &[Step { goal, act: dvk }], "second group", |b| {
            assert!(b.eg.var("V_NCOND") > conds);
            assert!(held(b) > bits, "the second group set more held bits");
        });
        assert_eq!(
            (b.eg.var("V_NCOND"), held(b)),
            (2 * conds, 2 * bits),
            "the second group taken again"
        );
    });
}
