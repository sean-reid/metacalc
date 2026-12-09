//! A refused open puts the variable back whole: the foreign variable, the proof longer than its counted steps and the
//! proof at the size Try makes it, each refused from the theorem screen and from My proofs, then compared byte for byte
//! and by length with what it was before the key. A sound proof left at 304 bytes still opens and is cut to its steps.
//! Each body runs on the stub OS and, ignored, on the reference OS.

use crate::myp_open::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_open::{header, kept_bytes, plant, refused_in};
use crate::try_refuse::{
    FAILED, FAILED_TEXT, applying, log_for, number_in, opened_over, rejecting,
};
use crate::try_screen::{opened, same_vars, variables};
use crate::try_use::{appvar, log_name, number, saved};
use mcui::Key;

const DAMAGED: &str = "the saved proof is damaged";

fn padded(mut bytes: Vec<u8>, len: usize) -> Vec<u8> {
    assert!(bytes.len() <= len, "{} bytes to pad to {len}", bytes.len());
    bytes.resize(len, 0xA7);
    bytes
}

/// A proof of `two` that the log's own count says has one step, with a wrong sum.
fn wrong_sum(len: usize) -> Vec<u8> {
    let mut bytes = padded(one_step().1, len);
    bytes[14] ^= 1;
    bytes
}

/// A step no assertion answers to, under a right sum.
fn lost_step(len: usize) -> Vec<u8> {
    let n = number("two");
    padded(saved(&header(), n, 0xFF, &[(0x80, 0x4005)]), len)
}

/// A variable that is no proof, with zeros where a count would be.
fn foreign(len: usize) -> Vec<u8> {
    let mut bytes = vec![9u8; len];
    bytes[12..14].fill(0);
    bytes
}

/// Try from the theorem screen of `two` over `bytes`: the notice `text` and the variable as it was.
fn from_theorem(real: bool, bytes: &[u8], text: &str, notice: Option<u8>) {
    let (w, n) = kept_bytes(real, "two", bytes, false);
    assert!(bytes.len() > 16, "longer than a header");
    refused_in(w, n, bytes, text, notice);
}

/// ENTER on the row of `bytes` in My proofs: Try's notice, and the variable as it was after CLEAR.
#[track_caller]
fn from_list(real: bool, bytes: &[u8], what: &str) {
    let var = Var(number("two"), bytes.to_vec(), false);
    let mut w = on_proofs(real, std::slice::from_ref(&var));
    let before = variables(&mut w);
    let (_, held) = appvar(&mut w, &log_name(var.0)).expect("the variable");
    assert_eq!(held, bytes, "{what}: planted");
    open_refused(&mut w, ENTER, Key::Enter, what);
    assert_eq!(w.list.run.depth(), 3, "{what}: the notice over the list");
    back(&mut w, what);
    same_vars(what, &variables(&mut w), &before);
    let (_, held) = appvar(&mut w, &log_name(var.0)).expect("the variable");
    assert_eq!(held.len(), bytes.len(), "{what}: the length");
    assert_eq!(held, bytes, "{what}: the bytes");
}

fn a_foreign_variable_comes_back_whole(real: bool) {
    from_theorem(real, &foreign(40), DAMAGED, None);
}

fn a_proof_longer_than_its_steps_with_a_wrong_sum_comes_back_whole(real: bool) {
    from_list(real, &wrong_sum(100), "wrong sum, 100 bytes");
    from_theorem(real, &wrong_sum(100), DAMAGED, None);
}

fn a_step_that_does_not_replay_comes_back_whole(real: bool) {
    from_list(real, &lost_step(100), "lost step, 100 bytes");
    from_theorem(real, &lost_step(100), DAMAGED, None);
}

fn a_proof_for_another_library_or_theorem_comes_back_whole(real: bool) {
    let mut library = padded(one_step().1, 100);
    library[5] ^= 1;
    from_theorem(real, &library, "the library has changed", Some(11));
    let h = header();
    let other = padded(saved(&h, number("one"), 0xFF, &[(0x80, 0x4000)]), 100);
    from_theorem(
        real,
        &other,
        "the saved proof is for another theorem",
        Some(13),
    );
}

fn a_proof_that_uses_a_failed_theorem_comes_back_whole(real: bool) {
    let bytes = padded(log_for(rejecting(), &applying(&["bad"])), 100);
    let mut w = opened_over(real, rejecting(), &[("bad", FAILED)]);
    let n = number_in(rejecting(), "host");
    plant(&mut w, &log_name(n), &bytes);
    refused_in(w, n, &bytes, FAILED_TEXT, Some(14));
}

fn the_lengths_around_the_open_size_come_back_whole(real: bool) {
    for len in [304, 303, 120] {
        from_list(real, &wrong_sum(len), &format!("wrong sum, {len} bytes"));
        from_list(real, &lost_step(len), &format!("lost step, {len} bytes"));
        from_theorem(real, &foreign(len), DAMAGED, None);
        from_theorem(real, &wrong_sum(len), DAMAGED, None);
    }
}

/// The variable `name` as the OS holds it, which the proof is when it is cut.
fn log_of(w: &mut Walker, n: usize) -> Vec<u8> {
    appvar(w, &log_name(n)).expect("the log").1
}

fn a_sound_proof_at_the_open_size_opens_and_is_cut_to_its_steps(real: bool) {
    let finished = proof(
        "two",
        0xFE,
        &[
            (0x80, number("ax-mp") as u16),
            (0x82, 0x4001),
            (0x81, 0x4000),
        ],
    );
    for var in [one_step(), finished] {
        let steps = (var.1.len() - 16) / 3;
        let what = format!("{steps} steps");
        let long = padded(var.1.clone(), 304);
        let on_list = Var(var.0, long.clone(), false);
        let mut w = on_proofs(real, std::slice::from_ref(&on_list));
        open_settled(&mut w, ENTER, Key::Enter, &what);
        assert_eq!(log_of(&mut w, var.0).len(), 304, "{what}: open at 304");
        back(&mut w, &what);
        let cut = log_of(&mut w, var.0);
        assert_eq!(cut.len(), 16 + 3 * steps, "{what}: from the list, cut");
        assert_eq!(cut, var.1, "{what}: from the list, the proof");
        assert!(appvar(&mut w, "MCWORK").is_none(), "{what}: no workspace");

        let mut w = opened(crate::try_use::built(), real, var.0);
        plant(&mut w, &log_name(var.0), &long);
        w.list.ui.plant_proof(var.0 as u16, long.clone(), false);
        w.list.ui.press(Key::F4);
        w.list.log.push(Key::F4);
        let want = w.list.shown();
        w.tap(F4);
        crate::try_pending::settled(&mut w, &want, &what);
        assert_eq!(log_of(&mut w, var.0).len(), 304, "{what}: open at 304");
        w.tap(CLEAR);
        w.list.run.run(600_000);
        assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}: CLEAR");
        let cut = log_of(&mut w, var.0);
        assert_eq!(cut.len(), 16 + 3 * steps, "{what}: from the theorem, cut");
        assert_eq!(cut, var.1, "{what}: from the theorem, the proof");
    }
}

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}

twin!(
    myp_whole_foreign,
    on_the_reference_os_myp_whole_foreign,
    a_foreign_variable_comes_back_whole
);
twin!(
    myp_whole_sum,
    on_the_reference_os_myp_whole_sum,
    a_proof_longer_than_its_steps_with_a_wrong_sum_comes_back_whole
);
twin!(
    myp_whole_step,
    on_the_reference_os_myp_whole_step,
    a_step_that_does_not_replay_comes_back_whole
);
twin!(
    myp_whole_other,
    on_the_reference_os_myp_whole_other,
    a_proof_for_another_library_or_theorem_comes_back_whole
);
twin!(
    myp_whole_failed,
    on_the_reference_os_myp_whole_failed,
    a_proof_that_uses_a_failed_theorem_comes_back_whole
);
twin!(
    myp_whole_lengths,
    on_the_reference_os_myp_whole_lengths,
    the_lengths_around_the_open_size_come_back_whole
);
twin!(
    myp_whole_sound,
    on_the_reference_os_myp_whole_sound,
    a_sound_proof_at_the_open_size_opens_and_is_cut_to_its_steps
);
