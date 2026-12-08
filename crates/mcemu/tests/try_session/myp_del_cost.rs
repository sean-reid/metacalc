//! What Del, No and Yes cost on the My proofs screen and the stack each key uses, printed on passing runs and pinned: the key and
//! the draw that follows it, with 16 proofs on the reference OS at 6 MHz and on the stub OS.

use crate::myp_del_rig::*;
use crate::myp_frames::mixed;
use crate::myp_rig::*;
use crate::rig::k;
use crate::screen::{KEY_F2, KEY_F5, PUSH, REDRAW, depth};

/// What the keys of one run measured: a name, T-states, stack bytes.
pub type Figure = (&'static str, u32, u16);

fn pushed_kind(s: &mut Screen) -> &'static str {
    let text = pushed(s)[2] as usize;
    match text {
        t if t == k("TYT_DEL_ARCHIVED") => "Del on an archived row",
        t if t == k("TYT_DEL_FOREIGN") => "Del on a foreign row",
        other => panic!("Del pushed an unexpected notice, text {other}"),
    }
}

/// Every key and draw of the question's life with 16 proofs, the cursor on the first row, which is sound.
pub fn measure(real: bool) -> Vec<Figure> {
    let plants = mixed(16);
    let mut s = open_items(real, &items_of(&plants), &plants);
    s.draw();
    let mut out: Vec<Figure> = Vec::new();
    let mut notices = std::collections::BTreeMap::new();
    for row in 0..16 {
        if row > 0 {
            down(&mut s, 1);
        }
        let (answer, back) = s.key(KEY_F5);
        s.ui.press(mcui::Key::F5);
        if answer == REDRAW {
            let name = if out.iter().any(|f| f.0 == "Del asks") {
                "Del asks, later rows"
            } else {
                "Del asks"
            };
            out.push((name, back.tstates, depth(&back)));
            let q = s.draw();
            out.push(("the question's draw", q.tstates, depth(&q)));
            let (stay, other) = s.key(KEY_F2);
            assert_eq!(stay, 0, "another key stays");
            out.push(("a key the question ignores", other.tstates, depth(&other)));
            let (no, back) = s.key(KEY_F5);
            assert_eq!(no, REDRAW, "No");
            s.ui.press(mcui::Key::F5);
            out.push(("No", back.tstates, depth(&back)));
            let l = s.draw();
            out.push(("the list's draw after No", l.tstates, depth(&l)));
        } else {
            assert_eq!(answer, PUSH, "a notice");
            let kind = pushed_kind(&mut s);
            notices.insert(kind, (back.tstates, depth(&back)));
            s.ui.press(mcui::Key::Enter);
        }
    }
    for (kind, (t, d)) in notices {
        out.push((kind, t, d));
    }
    let mut s = open_items(real, &items_of(&plants), &plants);
    s.draw();
    ask(&mut s, &plants[0], "the first row");
    let (answer, yes) = s.key(crate::screen::KEY_F1);
    s.ui.press(mcui::Key::F1);
    assert_eq!(answer, REDRAW);
    out.push(("Yes", yes.tstates, depth(&yes)));
    let d = s.draw();
    out.push(("the list's draw after Yes", d.tstates, depth(&d)));
    s.same_frame("after Yes");
    out
}

/// The stack each key and draw uses, the caller's return address counted: the same on every row, and the same on the two OSes
/// but where the OS's own find and delete run.
const STACK: [(&str, u16, u16); 9] = [
    ("Del asks", 26, 40),
    ("the question's draw", 28, 28),
    ("a key the question ignores", 8, 8),
    ("No", 8, 8),
    ("the list's draw after No", 30, 30),
    ("Del on a foreign row", 14, 14),
    ("Del on an archived row", 14, 14),
    ("Yes", 30, 44),
    ("the list's draw after Yes", 30, 30),
];

/// The first row's figures on the reference OS with 16 proofs; Del's cost depends on where the row's variable lies in the table.
const TSTATES: [(&str, u32); 9] = [
    ("Del asks", 7_273),
    ("the question's draw", 60_280),
    ("a key the question ignores", 412),
    ("No", 560),
    ("the list's draw after No", 154_350),
    ("Del on a foreign row", 1_344),
    ("Del on an archived row", 1_315),
    ("Yes", 253_526),
    ("the list's draw after Yes", 161_447),
];

fn check(real: bool) {
    let figures = measure(real);
    let os = if real {
        "the reference OS"
    } else {
        "the stub OS"
    };
    for f in &figures {
        println!(
            "{os}: {:<28} {:>8} T-states, {:>3} bytes of stack",
            f.0, f.1, f.2
        );
    }
    for (name, stub, reference) in STACK {
        let seen: Vec<u16> = figures
            .iter()
            .filter(|f| f.0 == name || (name == "Del asks" && f.0 == "Del asks, later rows"))
            .map(|f| f.2)
            .collect();
        assert!(!seen.is_empty(), "{name} was measured");
        let want = if real { reference } else { stub };
        assert!(
            seen.iter().all(|&d| d == want),
            "{name}: {seen:?} bytes of stack, {want} expected on {os}"
        );
    }
    if real {
        for (name, want) in TSTATES {
            let got = figures.iter().find(|f| f.0 == name).expect("measured").1;
            assert!(
                u64::from(got.abs_diff(want)) * 50 <= u64::from(want),
                "{name}: {got} T-states against {want}, past 2%"
            );
        }
    }
}

#[test]
fn what_del_no_and_yes_cost_on_the_stub_os() {
    check(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn what_del_no_and_yes_cost_on_the_reference_os() {
    check(true);
}
