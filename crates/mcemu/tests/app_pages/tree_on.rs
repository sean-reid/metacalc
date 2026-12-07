//! ON pressed while the Tree view has rows still to draw, and while the list fills under the view. ON reaches no screen and
//! stops nothing: the work goes on and ends at the model's settled frame. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::frame_rig::set_forced_draw;
use crate::theorem_rig::*;
use crate::tree_arrows::open_partway;
use crate::tree_keys::scanning_tree;
use crate::tree_wake::{asleep, pending, settle};
use crate::try_tree::both;
use crate::try_tree_go::seven_rows;
use mcemu::Machine;

fn on_while(w: &mut Walker, what: &str) {
    let (bits, scan) = pending(w);
    assert!(
        bits != 0 || scan.is_some_and(|s| !s.1),
        "{what}: work is pending when ON goes in: {bits:02X} {scan:?}"
    );
    let keys = w.list.run.scr_keys();
    let on = w.list.run.shell.app.label("APP_ON");
    w.list.run.m().press_key(Machine::KEY_ON);
    let mut seen = false;
    for _ in 0..30 {
        w.list.run.run(50_000);
        seen |= w.list.run.peek(on, 1)[0] == 1;
    }
    assert!(seen, "{what}: the shell saw ON before its release");
    w.list.run.m().release_key(Machine::KEY_ON);
    w.list.run.run(900_000);
    assert_eq!(w.list.run.scr_keys(), keys, "{what}: ON reached no screen");
    assert!(!asleep(w), "{what}: ON did not power the OS down");
    settle(w, what);
    assert_eq!(w.list.run.top_kind(), crate::try_screen::KIND_TRY, "{what}");
}

fn on_during_the_work(real: bool) {
    let _plain = set_forced_draw(false);
    let (mut w, _) = seven_rows(real);
    open_partway(&mut w, "rows waiting", 2);
    on_while(&mut w, "rows waiting");
    let (mut w, _, _) = scanning_tree(real, 1);
    on_while(&mut w, "list filling");
}

both!(on_stub, on_real, on_during_the_work);
