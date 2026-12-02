//! The goals the editor's engine produces while it replays proofs, put into fm as the proving
//! screen puts them: tokens, tree and trailer taken from the engine's bytes, then compared with the
//! host model's Expr of the same goal, loaded, fitted to the screen's two lines and drawn.

use crate::fit::widths_of;
use crate::fixture;
use crate::mirror::Mirror;
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::ui_support::{pack, same_frame};
use crate::unknown::*;
use crate::unknown_fold::{Found, check_records, states};
use mcedit::oracle::drive_with;
use mcedit::{Catalog, GoalId, Head, TermId, Trial};
use mcpack::mm::{self, Grammar};
use mcui::canvas::{Canvas, GUTTER, STATEMENT_WIDTH, TEXT_WIDTH};
use mcui::caps::statement_within;
use mcui::expr::{Expr, Shape};
use mcui::fold::{fit_one, fitted, layout};

/// Lines the proving screen gives the goal before it folds it.
const GOAL_ROWS: usize = 2;

/// The expression the proving screen builds of a term: a variable and an unknown are leaves, a
/// syntax node is its axiom's tokens with the children in place of its variables.
fn shape(trial: &Trial, term: TermId) -> Shape {
    let session = trial.session();
    let (store, db) = (session.store(), session.db());
    match store.head(term) {
        Some(Head::Var(var)) => Shape::leaf(&db.syms[var as usize].name),
        Some(Head::Meta(meta)) => Shape::leaf(&format!("?{meta}")),
        Some(Head::App(syntax)) => {
            let stmt = db.stmt(syntax);
            let kids = store.children(term);
            let parts = stmt.expr[1..]
                .iter()
                .map(|&sym| {
                    let slot = db.syms[sym as usize]
                        .is_var
                        .then(|| {
                            stmt.frame
                                .hyps
                                .iter()
                                .position(|&h| db.stmt(h).expr[1] == sym)
                        })
                        .flatten();
                    match slot {
                        Some(i) => shape(trial, kids[i]),
                        None => Shape::tok(&db.syms[sym as usize].name),
                    }
                })
                .collect();
            Shape::node(parts)
        }
        None => panic!("a goal's term is in the store"),
    }
}

/// The tokens a tree's bytes read as, from the library's own syntax axioms and variables: what the
/// engine's goal says, without the model's store.
fn read_tokens(m: &Mirror, bytes: &[u8], at: &mut usize) -> Vec<String> {
    let b = bytes[*at];
    *at += 1;
    match b {
        0xFF => {
            let n = bytes[*at];
            *at += 1;
            vec![format!("?{n}")]
        }
        b if b >= 0x80 => vec![m.variables[usize::from(b - 0x80)].clone()],
        i => {
            let stmt = m.db.stmt(m.syntax[usize::from(i)]);
            let kids: Vec<Vec<String>> = (0..stmt.frame.hyps.len())
                .map(|_| read_tokens(m, bytes, at))
                .collect();
            let mut out = Vec::new();
            for &sym in &stmt.expr[1..] {
                let symbol = &m.db.syms[sym as usize];
                let slot = symbol
                    .is_var
                    .then(|| {
                        stmt.frame
                            .hyps
                            .iter()
                            .position(|&h| m.db.stmt(h).expr[1] == sym)
                    })
                    .flatten();
                match slot {
                    Some(i) => out.extend(kids[i].clone()),
                    None => out.push(symbol.name.clone()),
                }
            }
            out
        }
    }
}

/// The ids fm_put takes for a goal's tokens: the library's symbol id, FFh for an unknown with its
/// number after.
fn ids_of(library: &mcpack::library::Library, names: &[String]) -> (Vec<u8>, Vec<u8>) {
    let (mut tokens, mut trailer) = (Vec::new(), Vec::new());
    for name in names {
        match name.strip_prefix('?') {
            Some(n) => {
                tokens.push(0xFF);
                trailer.push(n.parse().unwrap());
            }
            None => {
                let at = match library.constants.iter().position(|c| c == name) {
                    Some(i) => i,
                    None => {
                        library.constants.len()
                            + library
                                .variables
                                .iter()
                                .position(|v| &v.name == name)
                                .unwrap()
                    }
                };
                tokens.push(at as u8);
            }
        }
    }
    (tokens, trailer)
}

/// What fitting the goals to one screen's lines did.
#[derive(Default, Debug)]
pub struct Pass {
    pub folded: usize,
    pub clipped: usize,
    pub frames: usize,
    pub found: Found,
}

/// What a sweep of replays did.
#[derive(Default, Debug)]
pub struct Tally {
    pub theorems: usize,
    pub skipped: usize,
    pub steps: usize,
    pub with_unknowns: usize,
    pub over_caps: usize,
    pub unknowns: usize,
    /// The goal as the proving screen shows it, and as its outline's lines do.
    pub screen: Pass,
    pub outline: Pass,
}

/// Lines and width of the goal on the proving screen, and of a line of its outline.
const SCREEN: (usize, usize) = (GOAL_ROWS, STATEMENT_WIDTH);
const OUTLINE: (usize, usize) = (1, TEXT_WIDTH - 12);

/// A goal the engine had on screen before a step: its bytes and text.
struct Seen {
    step: usize,
    goal: GoalId,
    bytes: Vec<u8>,
    engine: String,
    shape: Shape,
}

fn frame_of_layout(laid: &mcui::fold::Layout, row: i16, window: (u8, u8)) -> Vec<u8> {
    let mut canvas = Canvas::default();
    let window = isize::from(window.0)..isize::from(window.1);
    canvas.layout(laid, GUTTER, isize::from(row), window);
    pack(&canvas.into_bitmap())
}

/// Fits the loaded goal to `rows` lines of `width`, cuts it, and compares the folds, the records,
/// the lines and the frames at five windows with the model's.
fn compare_fit(fm: &mut Fm, b: &Built, what: &str, (rows, width): (usize, usize), pass: &mut Pass) {
    let expr = &b.expr;
    let (hyp, concl) = widths_of(0, width);
    let out = fm.fit(rows, hyp, concl);
    assert_eq!(out.status(), 0, "{what}: fm_fit");
    let folds = fit_one(expr, width, rows);
    let flags: Vec<bool> = (0..expr.len()).map(|n| folds.is_folded(n)).collect();
    assert_eq!(fm.flags(), flags, "{what}: folds");
    let plain = layout(expr, &folds, width);
    assert_eq!(
        usize::from(out.hl),
        plain.rows(),
        "{what}: lines after the fit"
    );
    pass.found
        .add(check_records(fm, b, &states(expr, &folds), what));
    pass.folded += usize::from(flags.iter().any(|&f| f));
    let want = fitted(expr, width, rows);
    assert_eq!(want, plain.clipped(width, rows));
    if plain.rows() > rows {
        pass.clipped += 1;
        assert_eq!(fm.rows(width).status(), 0);
        let cut = fm.clip(rows, width);
        assert_eq!(cut.status(), 0, "{what}: fm_clip");
        assert_eq!(count(cut), want.rows(), "{what}: lines after the clip");
    }
    for (row, window) in windows(want.rows()) {
        fm.clear();
        let drawn = fm.draw(GUTTER, row, width, window);
        assert_eq!(drawn.status(), 0, "{what}: draw");
        let at = format!("{what}: {rows} lines of {width}, row {row}, window {window:?}");
        same_frame(&at, &fm.frame(), &frame_of_layout(&want, row, window));
        pass.frames += 1;
    }
}

/// Replays every `every`th theorem of the library `src` packed as `library`, and compares each goal
/// that holds an unknown with fm.
pub fn sweep(src: &str, library: &[u8], every: usize, tally: &mut Tally) {
    let db = mm::parse(src.as_bytes().to_vec()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog.clone(), library);
    assert!(mirror.syntax.len() < 127 && mirror.variables.len() < 127);
    let decoded = decoded(library);
    let mut fm = open(library);
    for (i, theorem) in db.theorems().enumerate() {
        if i % every != 0 {
            continue;
        }
        let label = db.stmt(theorem).label.clone();
        let mut seen: Vec<Seen> = Vec::new();
        let mut steps = 0;
        let driven = drive_with(&catalog, theorem, |trial, goal| {
            steps += 1;
            let session = trial.session();
            let term = session.goal(goal).expect("a goal on screen").term;
            let mut bytes = Vec::new();
            mirror.resolved(session.store(), term, &mut bytes);
            let engine = session.show_goal(goal).unwrap();
            if engine.contains('?') {
                let shape = shape(trial, term);
                seen.push(Seen {
                    step: steps - 1,
                    goal,
                    bytes,
                    engine,
                    shape,
                });
            }
        });
        if driven.is_err() {
            tally.skipped += 1;
            continue;
        }
        tally.theorems += 1;
        tally.steps += steps;
        for goal in seen {
            let what = format!("{label} step {} goal {}", goal.step, goal.goal);
            let expr = Expr::build(vec!["|-".into()], &goal.shape);
            let mut at = 0;
            let mut names = vec!["|-".to_string()];
            names.extend(read_tokens(&mirror, &goal.bytes, &mut at));
            assert_eq!(at, goal.bytes.len(), "{what}: the bytes are one term");
            let joined = names.join(" ");
            assert_eq!(joined, goal.engine, "{what}: the engine's text");
            assert_eq!(
                joined,
                expr.tokens().join(" "),
                "{what}: the model's tokens"
            );
            tally.with_unknowns += 1;
            let (tokens, trailer) = ids_of(&decoded, &names);
            tally.unknowns += trailer.len();
            let b = Built {
                expr,
                tokens,
                tree: goal.bytes,
                trailer,
            };
            if !statement_within(&b.expr) || 2 + b.tree.len() + b.trailer.len() > 0x300 {
                tally.over_caps += 1;
                continue;
            }
            load_one(&mut fm, &b, &what);
            compare_fit(&mut fm, &b, &what, SCREEN, &mut tally.screen);
            compare_fit(&mut fm, &b, &what, OUTLINE, &mut tally.outline);
        }
    }
}

/// What fitting to one screen's lines must have reached: floors a little under what the folds, the
/// cuts and the three states of an unknown's record measured, and the goals that needed neither.
struct Floors {
    folded: usize,
    clipped: usize,
    shown: usize,
    ellipsis: usize,
    hidden: usize,
}

/// What a sweep must have reached: the counts that are known exactly, and the floors of each pass.
struct Expect {
    name: &'static str,
    theorems: usize,
    skipped: usize,
    steps: usize,
    with_unknowns: usize,
    unknowns: usize,
    screen: Floors,
    outline: Floors,
}

fn check_pass(name: &str, goals: usize, p: &Pass, f: &Floors) {
    assert_eq!(p.frames, 5 * goals, "{name}: frames");
    assert!(
        p.folded >= f.folded,
        "{name}: goals that needed a fold: {}",
        p.folded
    );
    assert!(
        p.clipped >= f.clipped,
        "{name}: goals that needed a cut: {}",
        p.clipped
    );
    assert!(
        p.found.shown >= f.shown,
        "{name}: unknowns shown: {:?}",
        p.found
    );
    assert!(
        p.found.ellipsis >= f.ellipsis,
        "{name}: unknowns under an ellipsis: {:?}",
        p.found
    );
    assert!(
        p.found.hidden >= f.hidden,
        "{name}: unknowns hidden: {:?}",
        p.found
    );
}

fn check(e: &Expect, t: &Tally) {
    let name = e.name;
    assert_eq!(
        (t.theorems, t.skipped, t.steps),
        (e.theorems, e.skipped, e.steps),
        "{name}: the replays"
    );
    assert_eq!(
        (t.with_unknowns, t.unknowns, t.over_caps),
        (e.with_unknowns, e.unknowns, 0),
        "{name}: the goals that hold an unknown"
    );
    check_pass(
        &format!("{name} on the screen"),
        t.with_unknowns,
        &t.screen,
        &e.screen,
    );
    check_pass(
        &format!("{name} in the outline"),
        t.with_unknowns,
        &t.outline,
        &e.outline,
    );
}

fn shipped(name: &str) -> (String, Vec<u8>) {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).expect("the source reads");
    (
        src,
        std::fs::read(format!("{dir}/{name}.mclib")).expect("the library reads"),
    )
}

#[test]
fn goals_with_unknowns_from_the_fixture_replays_are_put_and_drawn_as_the_model_has_them() {
    let mut tally = Tally::default();
    sweep(&fixture::proofs_source(), &fixture::proofs(), 1, &mut tally);
    println!("fixture replays: {tally:?}");
    let expect = Expect {
        name: "fixture",
        theorems: 61,
        skipped: 1,
        steps: 183,
        with_unknowns: 57,
        unknowns: 81,
        screen: Floors {
            folded: 2,
            clipped: 0,
            shown: 57,
            ellipsis: 0,
            hidden: 20,
        },
        outline: Floors {
            folded: 6,
            clipped: 0,
            shown: 55,
            ellipsis: 0,
            hidden: 22,
        },
    };
    check(&expect, &tally);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop, pred and ring, .mm and .mclib>"]
fn goals_with_unknowns_from_every_replay_of_the_shipped_libraries_are_put_and_drawn_as_the_model_has_them()
 {
    let all = [
        Expect {
            name: "prop",
            theorems: 756,
            skipped: 0,
            steps: 2474,
            with_unknowns: 748,
            unknowns: 887,
            screen: Floors {
                folded: 3,
                clipped: 0,
                shown: 850,
                ellipsis: 0,
                hidden: 25,
            },
            outline: Floors {
                folded: 90,
                clipped: 0,
                shown: 780,
                ellipsis: 1,
                hidden: 95,
            },
        },
        Expect {
            name: "pred",
            theorems: 1127,
            skipped: 0,
            steps: 4125,
            with_unknowns: 1471,
            unknowns: 2223,
            screen: Floors {
                folded: 40,
                clipped: 0,
                shown: 2080,
                ellipsis: 5,
                hidden: 115,
            },
            outline: Floors {
                folded: 400,
                clipped: 0,
                shown: 1550,
                ellipsis: 50,
                hidden: 580,
            },
        },
        Expect {
            name: "ring",
            theorems: 3051,
            skipped: 0,
            steps: 19616,
            with_unknowns: 11965,
            unknowns: 30471,
            screen: Floors {
                folded: 1900,
                clipped: 0,
                shown: 22400,
                ellipsis: 1300,
                hidden: 6500,
            },
            outline: Floors {
                folded: 6900,
                clipped: 0,
                shown: 11400,
                ellipsis: 2150,
                hidden: 16600,
            },
        },
    ];
    for e in &all {
        let (src, bytes) = shipped(e.name);
        let started = std::time::Instant::now();
        let mut tally = Tally::default();
        sweep(&src, &bytes, 1, &mut tally);
        println!("{}: {tally:?} in {:?}", e.name, started.elapsed());
        check(e, &tally);
    }
}
