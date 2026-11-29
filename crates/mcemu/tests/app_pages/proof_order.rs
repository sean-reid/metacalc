//! A proof view's calls in order through the app's far entries on the stub OS, the library of
//! real proofs: the walk's mark, fm_drop, pw_goal and fm_put for every goal, the node tables, and
//! each call out of order refused.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::fixture;
use crate::pw_rom::{BLOCK_AT, MARK, Ring, provable};
use crate::support::SPARE_PAGE;
use mcui::Status;
use mcui::data::{Installed, Lib};

const NOT_OPEN: u8 = 1;
const NO_TABLE: u8 = 48;
const SYNTAX: u8 = 42;
const MORE: u8 = 45;
const LIMIT: u8 = 10;

fn spare(app: &mut App, label: &str, len: usize) -> Vec<u8> {
    let at = usize::from(app.label(label) - 0xC000);
    app.m.ram_page(SPARE_PAGE)[at..at + len].to_vec()
}

fn word(app: &mut App, label: &str) -> u16 {
    let b = spare(app, label, 2);
    u16::from_le_bytes([b[0], b[1]])
}

fn is(app: &mut App, name: &str, label: &str) -> bool {
    let want = app.label(label);
    word(app, name) == want
}

fn far(app: &mut App, name: &str, input: In) -> u8 {
    app.far(name, input).status()
}

fn open(app: &mut App) {
    assert_eq!(far(app, "far_fm_open", In::default()), 0);
    assert!(is(app, "kv_ready", "FM_OWNED"));
}

fn shape(app: &mut App, tc: u8, n: usize) -> u8 {
    app.poke(BLOCK_AT, &[MARK; 8]);
    let input = In {
        a: tc,
        de: BLOCK_AT,
        hl: n as u16,
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_shape", input)
}

fn find(app: &mut App) -> u8 {
    app.poke(BLOCK_AT, &[MARK; 47]);
    let input = In {
        hl: 1,
        de: BLOCK_AT,
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_find", input)
}

/// A goal built into FM_SCRATCH, where fm_put reads the tokens.
fn goal(app: &mut App, g: usize, budget: u16) -> Done {
    let buffer = app.label("FM_SCRATCH");
    app.poke(buffer, &[MARK; 255]);
    let input = In {
        a: g as u8,
        bc: budget,
        de: buffer,
        f: 0xFF,
        ..In::default()
    };
    app.far("far_pw_goal", input)
}

fn goal_more(app: &mut App) -> u8 {
    let input = In {
        bc: 0,
        de: app.label("FM_SCRATCH"),
        f: 0xFF,
        ..In::default()
    };
    far(app, "far_pw_goal_more", input)
}

fn put(app: &mut App, built: &Done) -> u8 {
    let input = In {
        bc: built.regs.bc & 0xFF00,
        hl: built.regs.hl,
        ..In::default()
    };
    far(app, "far_fm_put", input)
}

fn select(app: &mut App, k: u8) -> u8 {
    let input = In {
        de: u16::from(k),
        ..In::default()
    };
    far(app, "far_fm_select", input)
}

/// The theorems whose walk succeeds, with their goal counts.
fn walkable(app: &mut App, tc: u8, ring: &Ring) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for &n in &ring.theorems {
        open(app);
        match shape(app, tc, n) {
            0 => out.push((n, usize::from(spare(app, "pv_goals", 1)[0]))),
            SYNTAX => {}
            other => panic!("{}: status {other}", ring.labels[n]),
        }
    }
    out
}

#[test]
fn a_walk_marks_fm_walked_and_every_fm_entry_but_fm_drop_then_refuses_and_a_find_answers_48() {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let mut app = App::start(proofs());
    let walks = walkable(&mut app, tc, &ring);
    assert!(walks.len() >= 8, "{} walks", walks.len());
    let n = walks[0].0;
    for entry in [
        "far_fm_nodes",
        "far_fm_select",
        "far_fm_fit",
        "far_fm_put",
        "far_fm_fit_each",
        "far_fm_trim",
    ] {
        open(&mut app);
        assert_eq!(shape(&mut app, tc, n), 0);
        assert!(is(&mut app, "kv_ready", "FM_WALKED"), "{entry}");
        let seeded = In {
            a: 0x55,
            bc: 0x0101,
            de: 0x0101,
            hl: 1,
            f: 0xFF,
        };
        assert_eq!(far(&mut app, entry, seeded), NOT_OPEN, "{entry}");
        assert!(
            is(&mut app, "kv_ready", "FM_OWNED"),
            "{entry}: the refusal marks fm's own"
        );
        assert_eq!(find(&mut app), NO_TABLE, "{entry}: a find after it");
        assert_eq!(
            far(&mut app, "far_fm_drop", In::default()),
            NOT_OPEN,
            "{entry}: then fm_drop"
        );
    }
}

#[test]
fn a_view_in_order_puts_every_goal_and_builds_the_conclusions_nodes_as_the_model_has_them() {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let status = vec![Status::Unchecked; ring.labels.len()];
    let lib = Lib::new(
        Installed {
            name: "proofs".into(),
            bytes: bytes.clone(),
        },
        status,
    )
    .unwrap();
    let mut app = App::start(proofs());
    let walks = walkable(&mut app, tc, &ring);
    let (mut goals, mut tables, mut refused) = (0, 0, 0);
    for &(n, count) in &walks {
        open(&mut app);
        assert_eq!(shape(&mut app, tc, n), 0);
        assert_eq!(
            find(&mut app),
            0,
            "{}: a find while the mark is the walk's",
            ring.labels[n]
        );
        assert_eq!(far(&mut app, "far_fm_drop", In::default()), 0);
        assert!(is(&mut app, "kv_ready", "FM_OWNED"));
        assert_eq!(spare(&mut app, "fv_walk", 1), [1], "a walk's drop");
        assert_eq!(find(&mut app), NO_TABLE, "a find after fm_drop");
        // The goal first: the table orders the root last, a view the goal first.
        for (i, g) in std::iter::once(count - 1).chain(0..count - 1).enumerate() {
            let built = goal(&mut app, g, 0);
            assert_eq!(built.status(), 0, "{} goal {g}", ring.labels[n]);
            assert_eq!(put(&mut app, &built), 0, "{} goal {g}: put", ring.labels[n]);
            goals += 1;
            let k = if i == 0 { 0xFF } else { (i - 1) as u8 };
            assert_eq!(select(&mut app, k), 0);
            let out = app.far("far_fm_nodes", In::default());
            assert!(
                matches!(out.status(), 0 | LIMIT),
                "{}: nodes {}",
                ring.labels[n],
                out.status()
            );
            if out.status() == LIMIT {
                refused += 1;
                break;
            }
            tables += 1;
            if i == 0 {
                let want = lib.statement(n).conclusion.len();
                assert_eq!(
                    usize::from(out.regs.bc >> 8),
                    want,
                    "{}: the conclusion's nodes",
                    ring.labels[n]
                );
                assert_eq!(
                    usize::from(built.regs.bc >> 8),
                    lib.statement(n).conclusion.tokens().len()
                );
                assert_eq!(spare(&mut app, "fv_walk", 1), [0], "a node table clears it");
                assert_eq!(
                    goal(&mut app, g, 0).status(),
                    NO_TABLE,
                    "pw_goal after the first table"
                );
            }
            if i == 0 && count > 1 {
                // The table is built, so the rest of the goals are refused: a new view walks again.
                break;
            }
        }
    }
    println!(
        "{} theorems, {goals} goals put, {tables} tables, {refused} refused",
        walks.len()
    );
    assert_eq!(refused, 0);
    assert_eq!(tables, walks.len());
}

#[test]
fn each_call_out_of_order_is_refused_and_never_works_on_stale_bytes() {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let mut app = App::start(proofs());
    let walks = walkable(&mut app, tc, &ring);
    let (n, count) = *walks
        .iter()
        .find(|w| w.1 >= 3)
        .expect("a theorem with goals");
    let begin = |app: &mut App| {
        open(app);
        assert_eq!(shape(app, tc, n), 0);
    };
    // pw_goal before fm_drop.
    begin(&mut app);
    assert_eq!(
        goal(&mut app, 0, 0).status(),
        NO_TABLE,
        "pw_goal after a walk"
    );
    // pw_goal after fm_open with no walk.
    open(&mut app);
    assert_eq!(
        goal(&mut app, 0, 0).status(),
        NO_TABLE,
        "pw_goal after fm_open"
    );
    // A find after a put.
    begin(&mut app);
    assert_eq!(far(&mut app, "far_fm_drop", In::default()), 0);
    let built = goal(&mut app, 0, 0);
    assert_eq!(built.status(), 0);
    assert_eq!(put(&mut app, &built), 0);
    assert_eq!(find(&mut app), NO_TABLE, "a find after a put");
    // pw_goal_more after a finished build and a put: refused as after a find.
    let after_put = goal_more(&mut app);
    begin(&mut app);
    assert_eq!(find(&mut app), 0);
    let after_find = goal_more(&mut app);
    assert_ne!(after_put, 0);
    assert_eq!(after_put, after_find, "the same refusal as after a find");
    // fm_put with no drop after a walk.
    begin(&mut app);
    let first = In {
        bc: 0x0200,
        hl: 1,
        ..In::default()
    };
    assert_eq!(far(&mut app, "far_fm_put", first), NOT_OPEN);
    // A second walk without a drop, then a drop.
    begin(&mut app);
    assert_eq!(shape(&mut app, tc, n), 0);
    assert!(
        is(&mut app, "kv_ready", "FM_WALKED"),
        "a walk over a walk keeps the mark"
    );
    assert_eq!(far(&mut app, "far_fm_drop", In::default()), 0);
    // A cut build left pending, then a put refused as the build is not done is not asked: the
    // build goes on with pw_goal_more, which a put in between ends.
    let cut = goal(&mut app, 0, 1);
    assert!(matches!(cut.status(), 0 | MORE));
    assert_eq!(spare(&mut app, "fv_walk", 1), [1]);
    let _ = count;
}
