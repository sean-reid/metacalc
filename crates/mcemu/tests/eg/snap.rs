use crate::mirror::Mirror;
use crate::oracle::{Both, status_of};
use crate::rig::*;
use crate::start::SRC;
use crate::state::State;
use crate::support::*;
use mcedit::oracle::drive;
use mcedit::{Act, Catalog, Step};
use mcpack::mm::{Database, Grammar};

/// What a key press did on the engine.
#[derive(Debug, PartialEq, Eq)]
pub enum Pressed {
    Done,
    /// The step at `at` was refused with `status`; a refusal past the first has been rolled back
    /// by eg_restore, as the model's group rolls back.
    Refused {
        at: usize,
        status: u8,
    },
}

/// The engine's step, logged with the group mark when `first` and accepted: its status. The model
/// is not stepped.
pub fn take(b: &mut Both, s: Step, first: bool) -> u8 {
    let (entry, hl) = b.entry_of(s.act);
    let mut regs = b.eg.regs(s.goal as u8, hl);
    regs.de = b.hook;
    let status = b.eg.call(entry, regs).status();
    if status == OK {
        let mark = if first { 0x80 } else { 0 };
        let word = match s.act {
            Act::Apply(_) => hl,
            Act::Close(_) => 0x4000 | hl,
        };
        assert_eq!(b.eg.log_append(b.log_at, s.goal as u8 | mark, word), OK);
    }
    status
}

/// One key press of `steps` as a group on both sides. The engine saves, takes each step and logs it
/// with the group mark on the first, and when a later step is refused puts the group back with
/// eg_restore. The model takes the same group. `places` are workspace bases the workspace moves
/// through, one before each entry in turn (none to stay).
pub fn press_at(b: &mut Both, steps: &[Step], ctx: &str, places: &[u16]) -> Pressed {
    let mut hop = places.iter().cycle();
    let mut go = |b: &mut Both| {
        if let Some(&to) = hop.next()
            && to != b.eg.base
        {
            b.eg.move_to(to);
        }
    };
    go(b);
    assert_eq!(b.eg.save().status(), OK, "{ctx}: save");
    let mut refused = None;
    for (i, &s) in steps.iter().enumerate() {
        go(b);
        let status = take(b, s, i == 0);
        if status != OK {
            refused = Some((i, status));
            break;
        }
    }
    let model = b.trial.group(steps);
    match (refused, model) {
        (None, Ok(())) => {
            b.show(b.screen);
            Pressed::Done
        }
        (Some((at, status)), Err(e)) => {
            assert_eq!(status, status_of(&e), "{ctx}: step {at}: {e:?}");
            if at > 0 {
                let out = b.eg.restore(b.log_at);
                assert_eq!(out.status(), OK, "{ctx}: rolling the group back");
            }
            Pressed::Refused { at, status }
        }
        (engine, model) => panic!("{ctx}: engine {engine:?}, model {model:?}"),
    }
}

pub fn press(b: &mut Both, steps: &[Step], ctx: &str) -> Pressed {
    press_at(b, steps, ctx, &[])
}

/// The whole workspace and the log's bytes.
pub fn whole(b: &mut Both) -> (Vec<u8>, Vec<u8>) {
    (b.eg.workspace(), b.eg.log_bytes(b.log_at))
}

/// What the group's undo gave: the session's live bytes and the log.
pub type Undone = (Vec<u8>, Vec<u8>);

/// The group `steps` taken, then undone by the copy; taken again and undone by eg_undo and a
/// replay from the same point. Each state is the model's after Trial::undo, the copy's is the
/// bytes the engine had before the group, and the two paths agree. The group is then taken once
/// more, so the run goes on.
pub fn undo_both_ways(b: &mut Both, steps: &[Step], ctx: &str) -> (Undone, Undone) {
    undo_both_ways_seen(b, steps, ctx, |_| {})
}

/// As `undo_both_ways`, with `taken` called on the machine once the group is taken and compared,
/// before the copy is used.
pub fn undo_both_ways_seen(
    b: &mut Both,
    steps: &[Step],
    ctx: &str,
    taken: impl FnOnce(&mut Both),
) -> (Undone, Undone) {
    let before = State::read(&mut b.eg).copied();
    let log_before = b.eg.log_bytes(b.log_at);
    assert_eq!(press(b, steps, ctx), Pressed::Done);
    b.compare(&format!("{ctx} taken"));
    assert_eq!(b.eg.var("V_SNAP"), 2, "{ctx}: the copy is valid");
    taken(b);

    let out = b.eg.restore(b.log_at);
    assert_eq!(out.status(), OK, "{ctx}: restore");
    let goal = b.trial.undo().unwrap();
    b.show(b.screen);
    assert_eq!(out.de, goal as u16, "{ctx}: restore's E and D");
    let st = State::read(&mut b.eg);
    let log_after = b.eg.log_bytes(b.log_at);
    b.compare(&format!("{ctx} restored"));
    let mut want = before.clone();
    want[k("V_SNAP")] = 0;
    let got = st.copied();
    let diff: Vec<usize> = (0..want.len()).filter(|&i| got[i] != want[i]).collect();
    assert!(
        diff.is_empty(),
        "{ctx}: bytes differ from before at {diff:?}"
    );
    assert_eq!(
        b.eg.log_bytes(b.log_at),
        log_before,
        "{ctx}: the log's bytes"
    );
    let by_copy = (st.session(), log_after);

    assert_eq!(press(b, steps, ctx), Pressed::Done);
    let out = b.eg.undo(b.log_at);
    assert_eq!(out.status(), OK, "{ctx}: undo");
    assert_eq!(out.de, goal as u16, "{ctx}: undo's E");
    assert_eq!(b.eg.replay(b.log_at, 0).status(), OK, "{ctx}: replay");
    assert_eq!(b.trial.undo().unwrap(), goal);
    b.show(b.screen);
    b.compare(&format!("{ctx} replayed"));
    let by_replay = (State::read(&mut b.eg).session(), b.eg.log_bytes(b.log_at));
    assert!(by_copy == by_replay, "{ctx}: the two paths");

    assert_eq!(press(b, steps, ctx), Pressed::Done);
    b.compare(&format!("{ctx} again"));
    (by_copy, by_replay)
}

pub struct Fx {
    pub db: Database,
    pub library: Vec<u8>,
}

impl Fx {
    pub fn new() -> Fx {
        let db = parse(SRC);
        let library = pack_all(&db);
        Fx { db, library }
    }

    /// `f` on a session of the fixture theorem `label` at `base`, with the steps of its proof.
    pub fn run<R>(&self, label: &str, base: u16, f: impl FnOnce(&mut Both, Vec<Step>) -> R) -> R {
        let grammar = Grammar::new(&self.db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&self.db, &grammar, crc(&self.library));
        let mirror = Mirror::new(&self.db, catalog.clone(), &self.library);
        let driven = drive(&catalog, self.db.find(label).unwrap()).unwrap();
        let steps: Vec<Step> = driven.trial.log().iter().map(|l| l.step).collect();
        let mut both = Both::start(&self.library, base, &mirror, label).unwrap();
        f(&mut both, steps)
    }
}

/// After every group of every fixture proof, in groups of one step and of two, at three bases.
#[test]
fn undo_by_the_copy_equals_the_replay_and_the_model_after_every_group() {
    let fx = Fx::new();
    let (mut single, mut several, mut steps_seen) = (0, 0, 0);
    for base in [WS_BELOW, WS_ACROSS, WS_ABOVE] {
        for label in ["a1i", "t1", "bk"] {
            for chunk in [1, 2] {
                fx.run(label, base, |b, steps| {
                    steps_seen += steps.len();
                    for (n, group) in steps.chunks(chunk).enumerate() {
                        let ctx = format!("{label} group {n} of {chunk} at {base:04X}");
                        undo_both_ways(b, group, &ctx);
                        if group.len() == 1 {
                            single += 1;
                        } else {
                            several += 1;
                        }
                    }
                });
            }
        }
    }
    println!("{single} groups of one step, {several} of two, {steps_seen} steps");
    assert_eq!((single, several, steps_seen), (36, 9, 54));
}

/// A second undo in a row finds no copy and changes nothing; eg_undo then gives the model's state.
#[test]
fn a_second_undo_in_a_row_gets_the_no_copy_status_and_the_replay_gives_the_models_state() {
    let fx = Fx::new();
    let mut seconds = 0;
    both_interrupt_states(|| {
        for label in ["t1", "bk"] {
            let len = fx.run(label, WS_ACROSS, |_, steps| steps.len());
            assert!(len >= 3);
            for n in 2..=len {
                fx.run(label, WS_ACROSS, |b, steps| {
                    let ctx = format!("{label} after {n} groups");
                    for step in &steps[..n] {
                        assert_eq!(press(b, &[*step], &ctx), Pressed::Done);
                    }
                    assert_eq!(b.eg.restore(b.log_at).status(), OK);
                    b.trial.undo().unwrap();
                    b.show(b.screen);
                    b.compare(&format!("{ctx} restored"));
                    let kept = whole(b);
                    let out = b.eg.restore(b.log_at);
                    assert_eq!(out.status(), NO_SNAP, "{ctx}: the second restore");
                    assert!(
                        whole(b) == kept,
                        "{ctx}: the second restore changed something"
                    );
                    assert_eq!(b.eg.undo(b.log_at).status(), OK, "{ctx}: undo");
                    assert_eq!(b.eg.replay(b.log_at, 0).status(), OK);
                    b.trial.undo().unwrap();
                    b.show(b.screen);
                    b.compare(&format!("{ctx} undone twice"));
                    seconds += 1;
                });
            }
        }
    });
    println!("{seconds} second undos");
    assert_eq!(seconds, 8);
}
