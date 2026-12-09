//! The stack of the Try screen where a step or a replay leaves no goal open and the finish runs: Aply ending a proof with
//! nothing to bind and with an unknown to bind, a replay's last slice that goes into the finish, and one idle slice of a
//! finish the engine left cut, and each of them again with the engine's finish refused, which takes the step back.

use crate::app::{Built, KERNEL_PAGE};
use crate::rig::*;
use crate::screen::*;
use crate::stack_entry::{Entry, keep, narrow, off};
use crate::step::{bases, built as step_built, engine, entered, log_of, source as step_source};
use crate::support::{pack_all, parse};
use crate::vars_rig::carry;
use crate::vars_rig::*;
use std::sync::OnceLock;

/// The step library with an axiom that closes `( ph -> ph )`, one that closes `( ph -> ( ps -> ch ) )` and leaves ph and ps
/// unknown in a goal `( ?2 -> ( ?1 -> ps ) )`, a rule whose hypothesis `( ph -> ps )` leaves ph unknown in the goal it opens,
/// and the theorems they end.
fn source() -> String {
    format!(
        "{}\n$v ch $.\nwch $f wff ch $.\nax-id $a |- ( ph -> ph ) $.\nax-t $a |- ( ph -> ( ps -> ch ) ) $.\n\
         ${{ g1.1 $e |- ( ph -> ps ) $. g1 $a |- ps $. $}}\n\
         tend $p |- ( ph -> ph ) $= wph ax-id $.\ntnv $p |- ps $= wps ax-id $.\n",
        step_source()
    )
}

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| crate::app::around("try-finish", &pack_all(&parse(&source()))))
}

/// The idle calls the scan needs, then Aply of `ax` with the cursor set on its row: the key's result.
fn aply(c: &mut Caller, at: u16, n: u16, ax: &str) -> Back {
    let mut scanned = false;
    for _ in 0..10_000 {
        if !carry(&off(c, "try_idle_far", 0xA5, at)) {
            scanned = true;
            break;
        }
    }
    assert!(scanned, "the scan of the goal ends");
    let ax = number_in(&source(), ax);
    let (work, _) = bases(c, n);
    let block = c
        .m()
        .read_ram(work + k("EG_SIZE") as u16, k("CB_LIST") + 3 * 255);
    let row = (0..usize::from(block[2]))
        .find(|&i| {
            u16::from_le_bytes([block[k("CB_LIST") + 3 * i], block[k("CB_LIST") + 3 * i + 1]]) == ax
        })
        .expect("the axiom is in the list");
    c.m().load_ram(at + 12, &[row as u8]);
    off(c, "try_key_far", KEY_ENTER, at)
}

fn finished(c: &mut Caller, at: u16, n: u16, what: &str) {
    assert_eq!(frame_bytes(c, at)[5], 0xFF, "{what}: no goal on screen");
    let (_, log) = bases(c, n);
    assert_eq!(c.m().read_ram(log + 11, 1)[0], 0xFE, "{what}: finished");
}

fn aply_ends(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&source(), "tend");
    let (mut c, at) = entered(real, built(), n);
    narrow(&mut c);
    let back = aply(&mut c, at, n, "ax-id");
    assert_eq!(back.status(), REDRAW, "Aply lands");
    finished(&mut c, at, n, "Aply ending a proof");
    keep(out, "key, Aply ending a proof, nothing to bind", back);

    let n = number_in(&source(), "tnv");
    let (mut c, at) = entered(real, built(), n);
    narrow(&mut c);
    for _ in 0..2 {
        let opens = aply(&mut c, at, n, "g1");
        assert_eq!(opens.status(), REDRAW, "g1 lands");
        assert_ne!(frame_bytes(&mut c, at)[5], 0xFF, "g1 leaves a goal open");
    }
    let back = aply(&mut c, at, n, "ax-t");
    assert_eq!(back.status(), REDRAW, "Aply lands");
    finished(&mut c, at, n, "Aply ending a proof with an unknown");
    keep(out, "key, Aply ending a proof, an unknown to bind", back);
}

/// The log of `tnv` with g1 twice and then ax-t applied, as a saved proof.
fn tnv_log(c: &mut Caller, n: u16) -> Vec<u8> {
    let (g1, t) = (number_in(&source(), "g1"), number_in(&source(), "ax-t"));
    let (_, log) = bases(c, n);
    let header = c.m().read_ram(log, 16);
    log_of(&header, n, 0xFF, &[(0x80, g1), (0x81, g1), (0x82, t)])
}

/// A saved proof of `tnv` of three steps, entered: the third idle call applies the last step and goes into the finish.
fn replay_into_finish(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&source(), "tnv");
    let (mut c, _) = entered(real, built(), n);
    let bytes = tnv_log(&mut c, n);
    let mut c = caller_on(built(), real);
    let var = format!("MP{n:04X}");
    make(&mut c, &var, bytes.len(), 0);
    let at = entry_of(&mut c, &var).3;
    c.m().load_ram(at + 2, &bytes);
    narrow(&mut c);
    let frame = put_frame(&mut c, n);
    assert_eq!(off(&mut c, "try_enter_far", 0xA5, frame).status(), 0);
    assert_eq!(frame_bytes(&mut c, frame)[4], 2, "the frame replays");
    for slice in 1..=2 {
        let back = off(&mut c, "try_idle_far", 0xA5, frame);
        assert!(carry(&back), "slice {slice} applies g1 and goes on");
    }
    let last = off(&mut c, "try_idle_far", 0xA5, frame);
    assert!(!carry(&last), "the last slice lands");
    finished(&mut c, frame, n, "the replay's last slice");
    keep(out, "idle, a replay's last slice into the finish", last);
}

/// The session of `tnv` replayed by the engine alone, the finish started with a budget of one visit so that it is cut, and the
/// frame at the finish's phase: the idle call that goes on with it.
fn idle_finish(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&source(), "tnv");
    let (mut c, frame) = entered(real, built(), n);
    let (work, log) = bases(&mut c, n);
    let bytes = tnv_log(&mut c, n);
    c.m().load_ram(log, &bytes);
    let len = bytes.len() as u16;
    assert_eq!(engine(&mut c, "eg_open", 0, log, len, 0, work).status(), 0);
    assert_eq!(engine(&mut c, "eg_replay", 0, log, 0, 0, work).status(), 0);
    let cut = engine(&mut c, "eg_finish", 1, 0, 1, 0, work);
    assert_eq!(
        usize::from(cut.status()),
        k("EG_MORE"),
        "the finish is cut after one visit"
    );
    c.m().load_ram(frame + 4, &[5]);
    c.m().load_ram(frame + 5, &[0xFF]);
    narrow(&mut c);
    let back = off(&mut c, "try_idle_far", 0xA5, frame);
    finished(&mut c, frame, n, "the idle slice of the finish");
    keep(out, "idle, a slice of a pending finish", back);
}

pub fn entries(real: bool, out: &mut Vec<Entry>) {
    aply_ends(real, out);
    replay_into_finish(real, out);
    idle_finish(real, out);
    keys_refused(real, out);
    idle_refused(real, out);
    reopen_refused(real, out);
}

const TEXT_SEARCH: u8 = 22;

/// From the next call of eg_finish the engine answers EG_SEARCH without a visit: the finish is refused whatever the proof.
fn refuse_finish(c: &mut Caller) {
    let at = usize::from(c.app.label("eg_finish") - 0x4000);
    let search = k("EG_SEARCH") as u8;
    c.m().load_flash(KERNEL_PAGE, at, &[0x3E, search, 0xC9]);
}

/// The notice of the refusal is on top, titled by the step's kind (`text` + 1 for an apply), and the frame is on a goal again.
#[track_caller]
fn taken_back(c: &mut Caller, at: u16, back: &Back, apply: bool, what: &str) {
    assert_eq!(back.status(), PUSH, "{what}: a notice");
    assert_eq!(
        pushed(c)[..3],
        [KIND_NOTICE, NOTICE_TRY, TEXT_SEARCH + u8::from(apply)],
        "{what}: the refusal's notice"
    );
    assert_ne!(frame_bytes(c, at)[5], 0xFF, "{what}: a goal is back");
}

fn keys_refused(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&source(), "tend");
    let (mut c, at) = entered(real, built(), n);
    narrow(&mut c);
    refuse_finish(&mut c);
    let back = aply(&mut c, at, n, "ax-id");
    taken_back(&mut c, at, &back, true, "Aply");
    keep(out, "key, Aply, the finish refused", back);

    let idi = number_in(&step_source(), "idi");
    let (mut c, at) = entered(real, step_built(), idi);
    narrow(&mut c);
    off(&mut c, "try_key_far", KEY_F2, at);
    refuse_finish(&mut c);
    let back = off(&mut c, "try_key_far", KEY_ENTER, at);
    taken_back(&mut c, at, &back, false, "Use");
    keep(out, "key, Use, the finish refused", back);
}

fn idle_refused(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&source(), "tnv");
    let (mut c, frame) = entered(real, built(), n);
    let (work, log) = bases(&mut c, n);
    let bytes = tnv_log(&mut c, n);
    c.m().load_ram(log, &bytes);
    let len = bytes.len() as u16;
    assert_eq!(engine(&mut c, "eg_open", 0, log, len, 0, work).status(), 0);
    assert_eq!(engine(&mut c, "eg_replay", 0, log, 0, 0, work).status(), 0);
    let cut = engine(&mut c, "eg_finish", 1, 0, 1, 0, work);
    assert_eq!(usize::from(cut.status()), k("EG_MORE"), "the finish is cut");
    c.m().load_ram(frame + 4, &[5]);
    c.m().load_ram(frame + 5, &[0xFF]);
    narrow(&mut c);
    refuse_finish(&mut c);
    let back = off(&mut c, "try_idle_far", 0xA5, frame);
    taken_back(&mut c, frame, &back, true, "the idle slice");
    keep(out, "idle, a slice of a pending finish, refused", back);
}

fn reopen_refused(real: bool, out: &mut Vec<Entry>) {
    let n = number_in(&source(), "tnv");
    let (mut c, _) = entered(real, built(), n);
    let bytes = tnv_log(&mut c, n);
    let mut c = caller_on(built(), real);
    let var = format!("MP{n:04X}");
    make(&mut c, &var, bytes.len(), 0);
    let at = entry_of(&mut c, &var).3;
    c.m().load_ram(at + 2, &bytes);
    narrow(&mut c);
    let frame = put_frame(&mut c, n);
    assert_eq!(off(&mut c, "try_enter_far", 0xA5, frame).status(), 0);
    for slice in 1..=2 {
        let back = off(&mut c, "try_idle_far", 0xA5, frame);
        assert!(carry(&back), "slice {slice} applies g1 and goes on");
    }
    refuse_finish(&mut c);
    let back = off(&mut c, "try_idle_far", 0xA5, frame);
    taken_back(&mut c, frame, &back, true, "the reopen");
    keep(out, "idle, a replay's last slice, the finish refused", back);
}
