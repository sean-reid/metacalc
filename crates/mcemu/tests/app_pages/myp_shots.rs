//! Captures of the My proofs screen from the app on the reference OS, by keys from the Libraries screen. Each test writes
//! PNGs of what the LCD shows into the directory MYP_SHOTS_DIR names, and a line for each saying whether it is the model's
//! frame; the test fails after all its captures are written if one differs. Ignored: it needs the reference ROM.

use crate::myp_shots_rig::*;
use crate::shellrig::*;
use mcui::Key;

fn plant_tps(w: &mut crate::theorem_rig::Walker, from: usize, to: usize) {
    for n in from..=to {
        put(w, &sound(&format!("tp{n}"), 1));
    }
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_libraries_and_lists_of_each_length() {
    let (mut s, mut w) = (Shots::new("lists"), start());
    to_proofs(&mut s, &mut w);
    s.take(&mut w, "myproofs-empty");
    s.key(&mut w, CLEAR, Key::Clear);
    s.take(&mut w, "myproofs-libraries-0");
    plant_tps(&mut w, 1, 1);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-1");
    s.key(&mut w, CLEAR, Key::Clear);
    plant_tps(&mut w, 2, 3);
    s.key(&mut w, F1, Key::F1);
    s.key(&mut w, CLEAR, Key::Clear);
    s.take(&mut w, "myproofs-libraries-3");
    plant_tps(&mut w, 4, 6);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-6-first");
    s.keys(&mut w, 5, DOWN, Key::Down);
    s.take(&mut w, "myproofs-6-last");
    s.key(&mut w, CLEAR, Key::Clear);
    plant_tps(&mut w, 7, 7);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-7-first");
    s.keys(&mut w, 3, DOWN, Key::Down);
    s.take(&mut w, "myproofs-7-middle");
    s.keys(&mut w, 3, DOWN, Key::Down);
    s.take(&mut w, "myproofs-7-last");
    s.key(&mut w, CLEAR, Key::Clear);
    plant_tps(&mut w, 8, 16);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-16-first");
    s.keys(&mut w, 8, DOWN, Key::Down);
    s.take(&mut w, "myproofs-16-middle");
    s.keys(&mut w, 7, DOWN, Key::Down);
    s.take(&mut w, "myproofs-16-last");
    s.key(&mut w, CLEAR, Key::Clear);
    plant_tps(&mut w, 17, 17);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-17-first");
    s.keys(&mut w, 8, DOWN, Key::Down);
    s.take(&mut w, "myproofs-17-middle");
    s.keys(&mut w, 8, DOWN, Key::Down);
    s.take(&mut w, "myproofs-17-last");
    s.key(&mut w, CLEAR, Key::Clear);
    s.take(&mut w, "myproofs-libraries-17");
    plant_tps(&mut w, 18, 33);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-33-first");
    s.keys(&mut w, 17, DOWN, Key::Down);
    s.take(&mut w, "myproofs-33-middle");
    s.keys(&mut w, 23, DOWN, Key::Down);
    s.take(&mut w, "myproofs-33-last");
    s.finish();
}

/// The rows of every state, the sound ones with 12 steps, done, and 1 step.
fn every_state(archived: bool) -> Vec<crate::myp_open::Var> {
    let mut rows = vec![
        sound("tp1", 12),
        proof("tp2", 0xFE, 5),
        sound("tp3", 2).changed(),
        sound("tp4", 2).damaged(),
        foreign("tp5"),
        sound("tp6", 1),
    ];
    if archived {
        rows = rows
            .into_iter()
            .map(crate::myp_open::Var::archived)
            .collect();
    }
    rows
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_every_state_in_ram_and_archived() {
    let mut s = Shots::new("states");
    for (archived, name) in [(false, "ram"), (true, "archived")] {
        let mut w = start();
        for var in every_state(archived) {
            put(&mut w, &var);
        }
        to_proofs(&mut s, &mut w);
        s.take(&mut w, &format!("myproofs-states-{name}"));
    }
    s.finish();
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_long_labels_and_the_label_that_is_cut() {
    let mut s = Shots::new("labels");
    let cases = [
        (sound(OVEQ, 1), "long-1"),
        (sound(OVEQ, 96), "long-96"),
        (sound(OVEQ, 96).archived(), "long-archived-96"),
        (sound(CUT, 1), "cut-1"),
        (sound(CUT, 96), "cut-96"),
        (sound(CUT, 96).archived(), "cut-archived-96"),
        (proof(CUT, 0xFE, 3), "cut-done"),
        (sound("tp1", 0), "zero-steps"),
    ];
    for (var, name) in cases {
        let mut w = start();
        put(&mut w, &var);
        to_proofs(&mut s, &mut w);
        s.take(&mut w, &format!("myproofs-{name}"));
    }
    s.finish();
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_open_refusals_and_try_opened() {
    let mut s = Shots::new("open");
    let cases = [
        (one_step().archived(), "notice-prove-archived"),
        (one_step().changed(), "notice-prove-changed"),
        (one_step().damaged(), "notice-prove-damaged"),
        (foreign("two"), "notice-prove-foreign"),
        (one_step().badsum(), "notice-try-damaged"),
        (one_step(), "try-sound"),
        (finished(), "try-finished"),
    ];
    for (var, name) in cases {
        let mut w = start();
        put(&mut w, &var);
        to_proofs(&mut s, &mut w);
        s.key(&mut w, ENTER, Key::Enter);
        s.take(&mut w, &format!("myproofs-{name}"));
    }
    s.finish();
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_del_notices_questions_and_answers() {
    let mut s = Shots::new("del");
    for (var, name) in [
        (sound("tp1", 1).archived(), "notice-delete-archived"),
        (foreign("tp1"), "notice-delete-foreign"),
    ] {
        let mut w = start();
        put(&mut w, &var);
        to_proofs(&mut s, &mut w);
        s.key(&mut w, F5, Key::F5);
        s.take(&mut w, &format!("myproofs-{name}"));
    }
    let mut w = start();
    for var in every_state(false) {
        put(&mut w, &var);
    }
    to_proofs(&mut s, &mut w);
    for (down, name) in [(0, "sound"), (1, "done"), (2, "changed"), (1, "damaged")] {
        s.keys(&mut w, down, DOWN, Key::Down);
        s.key(&mut w, F5, Key::F5);
        s.take(&mut w, &format!("myproofs-confirm-{name}"));
        s.key(&mut w, F5, Key::F5);
        if name == "sound" {
            s.take(&mut w, "myproofs-after-no");
        }
    }
    s.finish();
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_del_cut_label_yes_and_a_variable_that_changed() {
    let mut s = Shots::new("del-yes");
    let mut w = start();
    put(&mut w, &sound(CUT, 7));
    to_proofs(&mut s, &mut w);
    s.key(&mut w, F5, Key::F5);
    s.take(&mut w, "myproofs-confirm-cut");
    s.key(&mut w, F5, Key::F5);

    let mut w = start();
    plant_tps(&mut w, 1, 3);
    to_proofs(&mut s, &mut w);
    s.keys(&mut w, 1, DOWN, Key::Down);
    s.key(&mut w, F5, Key::F5);
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-after-yes");

    let mut w = start();
    plant_tps(&mut w, 1, 1);
    to_proofs(&mut s, &mut w);
    s.key(&mut w, F5, Key::F5);
    remove(&mut w, number("tp1"));
    s.key(&mut w, F1, Key::F1);
    s.take(&mut w, "myproofs-notice-delete-changed");
    s.finish();
}

#[test]
#[ignore = "needs the reference ROM image; MYP_SHOTS_DIR names the directory of the PNGs"]
fn myp_shots_try_from_the_theorem_screen_on_an_archived_proof() {
    let mut s = Shots::new("theorem");
    let n = number("two");
    let mut w = crate::try_screen::opened(built(), true, n);
    put(&mut w, &one_step().archived());
    s.key(&mut w, F4, Key::F4);
    s.take(&mut w, "myproofs-notice-try-archived");
    s.finish();
}
