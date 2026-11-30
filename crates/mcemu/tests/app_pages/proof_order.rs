//! A proof view's calls in order through the app's far entries on the stub OS, the library of
//! real proofs: the walk's mark, fm_drop, pw_goal and fm_put for every goal, the node tables, and
//! each call out of order refused.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::fixture;
use crate::proof_calls as calls;
use crate::proof_calls::{LIMIT, NO_TABLE, NOT_OPEN, SYNTAX, goal, goal_more, is, spare};
use crate::pw_rom::{Ring, provable};
use crate::support::SPARE_PAGE;
use mcui::Status;
use mcui::data::{Installed, Lib};

const MORE: u8 = crate::proof_calls::MORE;
const WALKS: usize = 62;

fn far(app: &mut App, name: &str, input: In) -> u8 {
    calls::far(app, name, input).status()
}

fn open(app: &mut App) {
    calls::open(app);
}

fn shape(app: &mut App, tc: u8, n: usize) -> u8 {
    calls::shape(app, tc, n).status()
}

fn find(app: &mut App) -> u8 {
    calls::find(app).status()
}

fn put(app: &mut App, built: &Done) -> u8 {
    calls::put(app, built).status()
}

fn select(app: &mut App, k: u8) -> u8 {
    calls::select(app, k).status()
}

/// The spare page with what every session writes zeroed: the ports and stack pointer it keeps, the
/// ready mark, fm's open mark, which a refusal clears, the routine's return word and the private stack.
fn page_without_session(app: &mut App) -> Vec<u8> {
    page_without(app, false)
}

/// The same, and with a goal call's own bytes zeroed too: the walk's variables and its stack.
fn page_without(app: &mut App, call: bool) -> Vec<u8> {
    let mut bytes = app.m.ram_page(SPARE_PAGE).to_vec();
    if call {
        let top = app.label("PW_STACK_TOP");
        for (from, len) in [
            (app.label("PW_VARS"), 0x80),
            (
                top - app.label("PW_STACK_ROOM"),
                usize::from(app.label("PW_STACK_ROOM")),
            ),
        ] {
            let at = usize::from(from - 0xC000);
            bytes[at..at + len].fill(0);
        }
    }
    for (label, len) in [
        ("FV_OPEN", 2),
        ("FV_THEN", 2),
        ("FV_SP", 2),
        ("FV_P5", 1),
        ("FV_IFF", 1),
        ("KV_READY", 2),
        ("FM_STACK", 0x100),
    ] {
        let at = usize::from(app.label(label) - 0xC000);
        bytes[at..at + len].fill(0);
    }
    bytes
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
    assert_eq!(
        walks.len(),
        WALKS,
        "the fixture's theorems whose walk succeeds"
    );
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
        let before = page_without_session(&mut app);
        assert_eq!(far(&mut app, entry, seeded), NOT_OPEN, "{entry}");
        let after = page_without_session(&mut app);
        let changed: Vec<usize> = (0..before.len())
            .filter(|&i| before[i] != after[i])
            .collect();
        assert!(
            changed.is_empty(),
            "{entry}: the refusal changed fm's page at {:X?}",
            changed.iter().map(|i| i + 0xC000).collect::<Vec<_>>()
        );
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
        let order: Vec<usize> = std::iter::once(count - 1).chain(0..count - 1).collect();
        let mut built_goals = Vec::new();
        for &g in &order {
            let built = goal(&mut app, g, 0);
            assert_eq!(built.status(), 0, "{} goal {g}", ring.labels[n]);
            assert_eq!(put(&mut app, &built), 0, "{} goal {g}: put", ring.labels[n]);
            goals += 1;
            built_goals.push(built);
        }
        assert_eq!(spare(&mut app, "fv_walk", 1), [1], "no table yet");
        for (i, built) in built_goals.iter().enumerate() {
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
                continue;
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
                    goal(&mut app, order[0], 0).status(),
                    NO_TABLE,
                    "pw_goal after the first table"
                );
            }
        }
    }
    println!(
        "{} theorems, {goals} goals put, {tables} tables, {refused} refused",
        walks.len()
    );
    assert_eq!(refused, 0);
    assert_eq!(goals, walks.iter().map(|w| w.1).sum::<usize>());
    assert_eq!(tables, goals);
}

#[test]
fn each_call_out_of_order_is_refused_and_never_works_on_stale_bytes() {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let mut app = App::start(proofs());
    let walks = walkable(&mut app, tc, &ring);
    let n = walks
        .iter()
        .find(|w| w.1 >= 3)
        .expect("a theorem with goals")
        .0;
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
    // A cut build, a put, then the continue.
    let g = cut_goal(&mut app, tc, n, walks.iter().find(|w| w.0 == n).unwrap().1);
    load(&mut app, "put", n);
    let before = page_without(&mut app, true);
    assert_eq!(
        goal_more(&mut app),
        NO_TABLE,
        "pw_goal_more after a put, goal {g}"
    );
    assert!(
        page_without(&mut app, true) == before,
        "the refused continue changed the store"
    );
}

/// A theorem's walk and drop, then goals until one is cut at budget 1: the number of that goal.
fn cut_goal(app: &mut App, tc: u8, n: usize, count: usize) -> usize {
    open(app);
    assert_eq!(shape(app, tc, n), 0);
    assert_eq!(far(app, "far_fm_drop", In::default()), 0);
    for g in 0..count {
        let built = goal(app, g, 1);
        match built.status() {
            MORE => return g,
            0 => assert_eq!(put(app, &built), 0),
            other => panic!("goal {g}: status {other}"),
        }
    }
    panic!("no goal of theorem {n} is cut at a budget of 1");
}

/// The load that follows a cut build: a put of one token, fm_statement or fm_assertion of the
/// theorem.
fn load(app: &mut App, how: &str, n: usize) {
    let scratch = app.label("FM_SCRATCH");
    app.poke(scratch, &[0]);
    let (entry, input) = match how {
        "put" => (
            "far_fm_put",
            In {
                bc: 0x0100,
                hl: 0,
                ..In::default()
            },
        ),
        "statement" => (
            "far_fm_statement",
            In {
                de: 0xFF,
                hl: n as u16,
                ..In::default()
            },
        ),
        _ => (
            "far_fm_assertion",
            In {
                hl: n as u16,
                ..In::default()
            },
        ),
    };
    assert_eq!(far(app, entry, input), 0, "{how}");
}

#[test]
fn a_cut_goal_build_is_refused_after_a_put_a_statement_or_an_assertion_is_loaded() {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    let mut app = App::start(proofs());
    let walks = walkable(&mut app, tc, &ring);
    let (n, count) = *walks
        .iter()
        .find(|w| w.1 >= 3)
        .expect("a theorem with goals");
    let vars = app.label("PW_VARS");
    let top = app.label("PW_STACK_TOP");
    let room = app.label("PW_STACK_ROOM");
    let scratch = app.label("FM_SCRATCH");
    let mut refused = 0;
    for how in ["none", "put", "statement", "assertion"] {
        cut_goal(&mut app, tc, n, count);
        if how != "none" {
            load(&mut app, how, n);
        }
        let page = |app: &mut App| {
            let mut bytes = app.m.ram_page(SPARE_PAGE).to_vec();
            let at = usize::from(vars - 0xC000);
            bytes[at..at + 0x80].fill(0);
            let (low, high) = (usize::from(top - room - 0xC000), usize::from(top - 0xC000));
            bytes[low..high].fill(0);
            bytes
        };
        let (before, buffer) = (page(&mut app), app.peek(scratch, 255));
        let status = goal_more(&mut app);
        if how == "none" {
            assert!(
                matches!(status, 0 | MORE),
                "an untouched build goes on: {status}"
            );
            continue;
        }
        assert_eq!(status, NO_TABLE, "pw_goal_more after {how}");
        let after = page(&mut app);
        let changed: Vec<usize> = (0..before.len())
            .filter(|&i| before[i] != after[i])
            .collect();
        assert!(
            changed.is_empty(),
            "{how}: the spare page changed at {changed:X?}"
        );
        assert_eq!(app.peek(scratch, 255), buffer, "{how}: the buffer changed");
        refused += 1;
    }
    assert_eq!(refused, 3);
}
