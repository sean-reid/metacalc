use crate::model::Pair;
use crate::support::*;

/// What scr_patch holds before each call, and what every fake routine but draw stores in it.
const SEED: u8 = 0xEE;
const SET: u8 = 0x5C;

fn ready(depth: usize, ei: bool) -> Pair {
    let mut pair = Pair::opened_with(REAL, depth, ei);
    pair.rig.fakes_write_patch(SET);
    pair
}

/// The draw of the top screen, run through the driver: the record it logs says what scr_patch was
/// at its first instruction, which is where a screen's draw reads it.
fn patch_at_draw(rig: &mut Rig) -> u8 {
    rig.arm(&[]);
    rig.call("SCR_DRAW", Regs::default());
    let log = rig.log();
    assert_eq!(log.len(), 1, "one draw ran");
    assert_eq!(log[0].routine, Routine::Draw);
    log[0].patch
}

fn entries(log: &[Rec], routine: Routine) -> Vec<u8> {
    log.iter()
        .filter(|r| r.routine == routine)
        .map(|r| r.patch)
        .collect()
}

/// scr_key with scr_patch seeded: the byte at the entry of the key routine, then after the call
/// and at the draw that follows.
fn keyed(pair: &mut Pair, act: Act, statuses: &[u8]) -> (u8, u8, u8) {
    pair.rig.seed_patch(SEED);
    pair.key(1, 0, act, statuses);
    let log = pair.rig.log();
    let at_key = entries(&log, Routine::Key);
    assert_eq!(at_key.len(), 1, "{act:?}: the key routine ran once");
    let after = pair.rig.patch();
    (at_key[0], after, patch_at_draw(&mut pair.rig))
}

fn idled(pair: &mut Pair, act: Act, more: bool, statuses: &[u8]) -> (u8, u8, u8) {
    pair.rig.seed_patch(SEED);
    pair.idle(act, more, statuses);
    let log = pair.rig.log();
    let at_idle = entries(&log, Routine::Idle);
    assert_eq!(at_idle.len(), 1, "{act:?}: the idle routine ran once");
    let after = pair.rig.patch();
    (at_idle[0], after, patch_at_draw(&mut pair.rig))
}

#[test]
fn a_key_and_an_idle_routine_start_with_scr_patch_clear_and_what_they_set_stays_for_the_draw() {
    for ei in [true, false] {
        for depth in [1, 3, MAX_DEPTH] {
            for act in [Act::Stay, Act::Redraw, Act::Other(9)] {
                let mut pair = ready(depth, ei);
                let (entry, after, draw) = keyed(&mut pair, act, &[]);
                assert_eq!(
                    (entry, after, draw),
                    (0, SET, SET),
                    "key {act:?}, depth {depth}, ei {ei}"
                );
                let (entry, after, draw) = idled(&mut pair, act, false, &[]);
                assert_eq!(
                    (entry, after, draw),
                    (0, SET, SET),
                    "idle {act:?}, depth {depth}, ei {ei}"
                );
            }
        }
    }
}

#[test]
fn a_key_that_stays_leaves_what_it_set_until_the_next_key_clears_it_first() {
    let mut pair = ready(3, true);
    pair.rig.seed_patch(SEED);
    pair.key(1, 0, Act::Stay, &[]);
    assert_eq!(pair.rig.patch(), SET);
    pair.rig.fakes_write_patch(0);
    pair.key(1, 0, Act::Stay, &[]);
    let log = pair.rig.log();
    assert_eq!(entries(&log, Routine::Key), [0]);
    assert_eq!(pair.rig.patch(), 0);
}

#[test]
fn the_second_of_two_keys_starts_clear_whatever_the_first_left() {
    let mut pair = ready(3, true);
    for act in [Act::Redraw, Act::Stay, Act::Redraw] {
        pair.key(1, 0, act, &[]);
        assert_eq!(pair.rig.patch(), SET);
        pair.key(1, 0, act, &[]);
        let log = pair.rig.log();
        assert_eq!(entries(&log, Routine::Key), [0], "after {act:?}");
        pair.idle(act, false, &[]);
        let log = pair.rig.log();
        assert_eq!(entries(&log, Routine::Idle), [0], "after {act:?} and a key");
    }
}

#[test]
fn every_way_onto_a_screen_leaves_scr_patch_clear_at_the_draw() {
    for ei in [true, false] {
        for depth in [2, 5, MAX_DEPTH] {
            let cases: [(&str, Act, &[u8]); 8] = [
                ("push", Act::Push([0; 16]), &[]),
                ("failed push", Act::Push([0; 16]), &[7, 0]),
                ("push failing twice", Act::Push([0; 16]), &[7, 8]),
                ("pop", Act::Pop, &[]),
                ("failed pop", Act::Pop, &[7]),
                ("jump", Act::Jump(0x0102), &[]),
                ("failed jump", Act::Jump(0x0102), &[7]),
                ("jump landing", Act::Jump(0x0A0B), &[]),
            ];
            for (name, act, statuses) in cases {
                let mut pair = ready(depth, ei);
                let act = match act {
                    Act::Push(_) => Act::Push(pair.fresh(KINDS[depth % 5].0)),
                    other => other,
                };
                let (entry, after, draw) = keyed(&mut pair, act, statuses);
                assert_eq!(entry, 0, "{name}: at the key");
                assert_eq!(after, 0, "{name}, depth {depth}, ei {ei}: after scr_key");
                assert_eq!(draw, 0, "{name}, depth {depth}, ei {ei}: at the draw");
                let log = pair.rig.log();
                assert_eq!(log.len(), 1, "the draw's own log");
                let mut pair = ready(depth, ei);
                let act = match act {
                    Act::Push(_) => Act::Push(pair.fresh(KINDS[depth % 5].0)),
                    other => other,
                };
                let (entry, after, draw) = idled(&mut pair, act, true, statuses);
                assert_eq!(
                    (entry, after, draw),
                    (0, 0, 0),
                    "idle {name}, depth {depth}, ei {ei}"
                );
            }
        }
    }
}

#[test]
fn a_pop_and_a_jump_with_one_screen_open_run_no_enter_and_keep_what_the_key_set() {
    for act in [Act::Pop, Act::Jump(0x0102)] {
        let mut pair = ready(1, true);
        let (entry, after, draw) = keyed(&mut pair, act, &[]);
        assert_eq!((entry, after, draw), (0, SET, SET), "{act:?}");
    }
}

#[test]
fn a_push_from_outside_a_key_routine_leaves_scr_patch_clear() {
    for statuses in [&[][..], &[5, 0][..], &[5, 6][..]] {
        for depth in [2, MAX_DEPTH] {
            let mut pair = ready(depth, true);
            let new = pair.fresh(2);
            pair.rig.seed_patch(SEED);
            pair.push_frame(new, statuses);
            assert_eq!(pair.rig.patch(), 0, "{statuses:?} at depth {depth}");
            assert_eq!(patch_at_draw(&mut pair.rig), 0);
        }
    }
}

#[test]
fn init_leaves_scr_patch_clear_after_an_enter_that_set_it_and_after_one_that_failed() {
    for ei in [true, false] {
        for statuses in [&[][..], &[9][..]] {
            let mut pair = ready(1, ei);
            let first = pair.fresh(2);
            pair.rig.seed_patch(SEED);
            pair.init(first, statuses);
            assert_eq!(pair.rig.patch(), 0, "{statuses:?}, ei {ei}");
            assert_eq!(patch_at_draw(&mut pair.rig), 0);
        }
    }
}

#[test]
fn a_draw_and_a_refresh_do_not_clear_scr_patch() {
    let mut pair = ready(3, true);
    pair.rig.seed_patch(SEED);
    assert_eq!(patch_at_draw(&mut pair.rig), SEED);
    assert_eq!(pair.rig.patch(), SEED);
    pair.rig.arm(&[]);
    pair.rig.call("SCR_REFRESH", Regs::default());
    assert_eq!(
        pair.rig.patch(),
        SET,
        "a refresh leaves what the enter wrote"
    );
}

#[test]
fn init_uses_the_stack_a_key_does() {
    for ei in [true, false] {
        let mut rig = Rig::with_ei(REAL, ei);
        let first = frame(2, 1);
        let (out, log) = {
            let at = rig.label("FK_SCRIPT") + 0x100;
            rig.poke(at, &first);
            rig.arm(&[]);
            let regs = Regs {
                hl: rig.table(),
                de: at,
                ..Regs::default()
            };
            let out = rig.call("SCR_INIT", regs);
            (out, rig.log())
        };
        println!(
            "scr_init reached {} bytes of stack, {} at the enter",
            out.stack,
            Rig::entry_stack(&log)
        );
        assert_eq!(out.stack, 10);
        assert_eq!(Rig::entry_stack(&log), 4);
    }
}
