//! Every key the app can produce (crate::keys::PROBES) in each state of the My proofs screen in which no Yes is given: the
//! list, the question, each delete notice and the screens Open leads to. After each key the frame is the model's and neither
//! ts_delete nor the OS's delete was entered; where the screen leaves everything alone the symbol table, the free RAM, every
//! variable's bytes and the archive are as they were, and where Try opened the variables are the same by name and every
//! variable but the proof's own and the workspace is equal.

use crate::keys::PROBES;
use crate::myp_del_shell::snapped;
use crate::myp_del_watch::{key, on_proofs, probe_watching};
use crate::myp_open::Var;
use crate::myp_shots_rig::*;
use crate::myp_snap::{Snap, same};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_use::log_name;
use mcui::Key;

/// The rows of the sweeps in the list's order: a sound proof, an archived one, a foreign variable and a changed header.
fn rows() -> [Var; 4] {
    [
        sound("tp1", 2),
        sound("tp2", 2).archived(),
        foreign("tp3"),
        sound("tp4", 2).changed(),
    ]
}

fn walker_on(real: bool, row: usize) -> Walker {
    let mut w = on_proofs(real, &rows());
    for _ in 0..row {
        key_down(&mut w);
    }
    w
}

fn key_down(w: &mut Walker) {
    key(w, DOWN, Key::Down);
}

/// Where the sweep stands before each probe.
#[derive(Clone, Copy, Debug)]
enum At {
    List(usize),
    Del(usize),
    Open(usize, u8),
}

impl At {
    fn name(self) -> String {
        match self {
            At::List(r) => format!("the list on row {r}"),
            At::Del(r) => format!("Del on row {r}"),
            At::Open(r, scan) => format!("Open by {scan:02X} on row {r}"),
        }
    }

    fn row(self) -> usize {
        match self {
            At::List(r) | At::Del(r) | At::Open(r, _) => r,
        }
    }

    fn arrive(self, real: bool) -> Walker {
        let mut w = walker_on(real, self.row());
        match self {
            At::List(_) => {}
            At::Del(_) => {
                key(&mut w, F5, Key::F5);
            }
            At::Open(_, scan) => {
                let k = if scan == ENTER { Key::Enter } else { Key::F1 };
                key(&mut w, scan, k);
            }
        }
        w
    }
}

/// `now` and `before` hold the same names of variables, and every variable but the ones in `except` the same bytes.
#[track_caller]
fn same_but(what: &str, now: &Snap, before: &Snap, except: &[String]) {
    let skip =
        |v: &(u8, Vec<u8>, Vec<u8>)| except.iter().any(|n| v.1.iter().rev().eq(n.as_bytes()));
    let names = |s: &Snap| -> Vec<(u8, Vec<u8>)> {
        s.vars
            .0
            .iter()
            .filter(|v| !v.1.iter().rev().eq(b"MCWORK"))
            .map(|v| (v.0, v.1.clone()))
            .collect()
    };
    assert_eq!(names(now), names(before), "{what}: the variables by name");
    let rest = |s: &Snap| -> Vec<_> { s.vars.0.iter().filter(|v| !skip(v)).cloned().collect() };
    let (a, b) = (rest(now), rest(before));
    assert!(!b.is_empty(), "{what}: variables are compared");
    assert_eq!(a, b, "{what}: the other variables");
    assert_eq!(now.flash, before.flash, "{what}: the archive");
}

/// Every probe at every state. Del on the sound and the changed rows asks, so F1 there is Yes and is left out.
fn sweep(real: bool, states: &[At]) {
    let archived = rows().iter().any(|v| v.2);
    let own = log_name(rows()[0].0);
    let (mut keys, mut expected) = (0, 0);
    for &at in states {
        for probe in &PROBES {
            let asks = matches!(at, At::Del(r) if r == 0 || r == 3);
            expected += 1;
            if asks && probe.name == "f1" {
                expected -= 1;
                continue;
            }
            let mut w = at.arrive(real);
            let before = snapped(&mut w, archived);
            let what = format!("{}, {}", at.name(), probe.name);
            let (_, hits) = probe_watching(&mut w, probe, &at.name());
            assert_eq!(hits, [0, 0], "{what}: a delete was entered");
            let now = snapped(&mut w, archived);
            let opens_try = matches!(at, At::Open(0, _))
                || matches!(at, At::List(0)) && (probe.name == "enter" || probe.name == "f1");
            if opens_try {
                same_but(&what, &now, &before, std::slice::from_ref(&own));
            } else {
                same(&what, &now, &before);
            }
            keys += 1;
        }
    }
    assert_eq!(keys, expected, "every probe was pressed");
    assert!(keys >= states.len() * (PROBES.len() - 1), "{keys} keys");
}

fn the_list_and_del(real: bool) {
    let states: Vec<At> = (0..4).flat_map(|r| [At::List(r), At::Del(r)]).collect();
    sweep(real, &states);
}

fn open_on_each_kind_of_row(real: bool) {
    let states = [
        At::Open(0, ENTER),
        At::Open(0, F1),
        At::Open(1, ENTER),
        At::Open(1, F1),
        At::Open(2, ENTER),
        At::Open(2, F1),
        At::Open(3, ENTER),
        At::Open(3, F1),
    ];
    sweep(real, &states);
}

#[test]
fn myp_del_keys_in_the_list_and_del() {
    the_list_and_del(false);
}

#[test]
fn myp_del_keys_after_open() {
    open_on_each_kind_of_row(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_keys_in_the_list_and_del() {
    the_list_and_del(true);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_myp_del_keys_after_open() {
    open_on_each_kind_of_row(true);
}
