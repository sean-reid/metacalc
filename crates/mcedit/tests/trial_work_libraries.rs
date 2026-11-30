mod support;

use mcedit::oracle::{Failure, drive_with};
use mcedit::{Catalog, Error, MAX_CONDITIONS, MAX_FRAMES, MAX_VISITS, Trial};
use mcpack::library;
use mcpack::mm::{self, Grammar};

/// The most one step made of each kind over every replay of a library: visits, frames and
/// stored conditions, and the theorems driven.
#[derive(Debug, Default, PartialEq, Eq)]
struct Peaks {
    work: usize,
    frames: usize,
    conditions: usize,
    theorems: usize,
    steps: usize,
}

fn peaks(name: &str) -> Peaks {
    let dir = std::env::var("MCEDIT_LIBRARIES").expect("MCEDIT_LIBRARIES names the libraries");
    let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).unwrap();
    let db = mm::parse(src.clone().into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let cat = Catalog::new(&db, &grammar, library::crc32(src.as_bytes()));
    let mut peaks = Peaks::default();
    assert_eq!(
        db.syms.iter().filter(|y| y.is_var).count() <= 127,
        true,
        "{name}: the engine takes at most 127 variables"
    );
    let syntax: Vec<_> = (0..db.stmts.len() as u32)
        .map(|s| db.stmt(s))
        .filter(|st| {
            st.kind == mcpack::mm::Kind::Axiom && db.syms[st.expr[0] as usize].name != "|-"
        })
        .collect();
    assert!(syntax.len() <= 127, "{name}: at most 127 syntax axioms");
    assert!(
        syntax.iter().all(|st| st.frame.dv.is_empty()),
        "{name}: no syntax axiom has a distinct variable pair"
    );
    for theorem in db.theorems() {
        let note = |p: &mut Peaks, t: &Trial| {
            p.work = p.work.max(t.work());
            p.frames = p.frames.max(t.frames());
            p.conditions = p.conditions.max(t.counts().conditions);
        };
        let mut seen = Peaks::default();
        let driven = drive_with(&cat, theorem, |t, _| note(&mut seen, t));
        match driven {
            Ok(driven) => {
                note(&mut seen, &driven.trial);
                peaks.steps += driven.counts.len();
                peaks.theorems += 1;
            }
            Err(Failure::Session(Error::TooLarge)) => {
                panic!("{} meets a work cap", db.stmt(theorem).label)
            }
            Err(_) => continue,
        }
        peaks.work = peaks.work.max(seen.work);
        peaks.frames = peaks.frames.max(seen.frames);
        peaks.conditions = peaks.conditions.max(seen.conditions);
    }
    peaks
}

#[test]
#[ignore = "needs the exported libraries in MCEDIT_LIBRARIES"]
fn no_shipped_replay_meets_the_frames_visits_or_conditions_cap() {
    let measured: Vec<(&str, Peaks)> = ["prop", "pred", "ring"]
        .into_iter()
        .map(|name| (name, peaks(name)))
        .collect();
    for (name, p) in &measured {
        println!("{name}: {p:?}");
        assert!(p.work <= MAX_VISITS && p.frames <= MAX_FRAMES && p.conditions <= MAX_CONDITIONS);
    }
    let pins = [
        ("prop", (87, 5, 0, 756, 2474)),
        ("pred", (155, 7, 24, 1127, 4125)),
        ("ring", (685, 13, 167, 3051, 19602)),
    ];
    for ((name, p), (pinned, want)) in measured.iter().zip(pins) {
        assert_eq!(*name, pinned);
        assert_eq!(
            (p.work, p.frames, p.conditions, p.theorems, p.steps),
            want,
            "{name}"
        );
    }
}
