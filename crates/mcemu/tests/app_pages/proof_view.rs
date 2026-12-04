//! A proof view of every goal, through the app's far entries in the order fm's header gives: the
//! walk, the find, fm_drop, pw_goal and fm_put for the goal and then each subgoal, fm_nodes for
//! each statement in order, fm_trim at the first refusal, fm_fit_each, fm_draw. What fm then holds
//! and draws is compared with the host model's GoalView and proof view.

use crate::app::*;
use crate::proof_calls::*;
use crate::pw_rom::{Ring, provable};
use crate::ui_support::{pack, same_frame};
use mcpack::mm::Node;
use mcui::canvas::{Canvas, GUTTER, MARGIN, STATEMENT_WIDTH, TEXT_WIDTH, text_width};
use mcui::caps::{statement_within, subgoals_within};
use mcui::data::{GoalView, Goals, Installed, Lib};
use mcui::expr::Expr;
use mcui::fold::{Folds, layout};
use mcui::{Status, goal_layout, subgoal_layouts};
use std::rc::Rc;

/// The rows a goal is fitted to.
const GOAL_ROWS: usize = 3;

/// A library, the model's reading of it, and the names of its symbols by id.
pub struct Env {
    pub lib: Lib,
    pub ring: Ring,
    pub tc: u8,
    names: Vec<String>,
}

impl Env {
    pub fn new(bytes: &[u8]) -> Env {
        let ring = Ring::of(bytes);
        let library = mcpack::library::decode(bytes).unwrap();
        let status = vec![Status::Unchecked; ring.labels.len()];
        let installed = Installed {
            name: "library".into(),
            bytes: bytes.to_vec(),
        };
        let names = library
            .constants
            .iter()
            .cloned()
            .chain(library.variables.iter().map(|v| v.name.clone()))
            .collect();
        Env {
            lib: Lib::new(installed, status).expect("the model loads the library"),
            ring,
            tc: provable(bytes),
            names,
        }
    }
}

/// The model's view of every goal of a theorem, by the walk's goal number.
pub fn pair(env: &Env, goals: &Goals, table: &Table) -> Vec<GoalView> {
    fn go(
        env: &Env,
        goals: &Goals,
        table: &Table,
        g: usize,
        node: &Rc<Node>,
        out: &mut Vec<Option<GoalView>>,
    ) {
        let view = env.lib.view(goals, node);
        let subs = table.subgoals(g);
        assert_eq!(node.children.len(), subs.len(), "goal {g}: its subgoals");
        if let Some(seen) = &out[g] {
            assert_eq!(seen.goal.tokens(), view.goal.tokens(), "goal {g} twice");
            assert_eq!(seen.by, view.by, "goal {g} twice");
            return;
        }
        out[g] = Some(view);
        for (child, &sub) in node.children.iter().zip(subs) {
            go(env, goals, table, usize::from(sub), child, out);
        }
    }
    let mut out: Vec<Option<GoalView>> = (0..table.goals).map(|_| None).collect();
    go(env, goals, table, table.root(), &goals.root, &mut out);
    out.into_iter()
        .enumerate()
        .map(|(g, v)| v.unwrap_or_else(|| panic!("goal {g} is not reached from the root")))
        .collect()
}

/// (first token, last token, depth) of each node, as the layout of the unfolded expression gives it.
pub fn spans(expr: &Expr) -> Vec<(usize, usize, usize)> {
    let laid = layout(expr, &Folds::none(expr), 94);
    let mut spans = vec![(usize::MAX, 0); expr.len()];
    for piece in 0..laid.pieces.len() {
        let span = &mut spans[laid.owner(piece)];
        *span = (span.0.min(piece), span.1.max(piece));
    }
    for node in (0..expr.len()).rev() {
        for &child in expr.children(node) {
            let inner = spans[child];
            spans[node] = (spans[node].0.min(inner.0), spans[node].1.max(inner.1));
        }
    }
    (0..expr.len())
        .map(|n| (spans[n].0, spans[n].1, expr.depth(n)))
        .collect()
}

/// How far a view goes: the node tables, then the fit and the draw, then the frame compared.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Nodes,
    Drawn,
    Frames,
}

/// What one view left, and what it cost.
#[derive(Default)]
pub struct Run {
    /// The goal's own kind, 0 replaced, 1 hypothesis, 2 root.
    pub kinds: Vec<u8>,
    pub put: usize,
    pub kept: usize,
    /// The statement fm_trim took the store back to, when a node table was refused.
    pub trimmed: Option<usize>,
    pub tokens: usize,
    pub nodes: usize,
    pub spent: Spent,
    pub folded_rows: Vec<usize>,
    /// The T-states of each statement's fm_draw, the goal first.
    pub drawn: Vec<u64>,
    /// The T-states of each fm_nodes call that succeeded, and the tokens and nodes of each statement kept.
    pub node_calls: Vec<u64>,
    pub stmt: Vec<(u64, u64)>,
}

pub fn indent(subgoals: usize) -> usize {
    text_width(&format!("{subgoals}.")) + 2
}

/// The frame the model's proof view draws for the goal and the subgoals it takes, nothing else.
fn model_frame(view: &GoalView, taken: usize) -> Vec<u8> {
    let mut canvas = Canvas::default();
    let goal = goal_layout(&view.goal, false);
    canvas.layout(&goal, GUTTER, 1, 1..1 + GOAL_ROWS as isize);
    let rows = goal.rows();
    let subs = subgoal_layouts(&view.goal, &view.subgoals);
    for (k, (sub, indent)) in subs.iter().enumerate().take(taken) {
        let row = (1 + rows + 1 + k) as isize;
        canvas.layout(sub, MARGIN + indent, row, row..row + 1);
    }
    pack(&canvas.into_bitmap())
}

/// Runs the view of goal `g` of theorem `n` in the order and compares what fm holds with the
/// model: its tokens and nodes for every statement kept, and the statements left out. Beyond
/// `Mode::Nodes` it fits and draws too, and `Mode::Frames` compares the frame.
pub fn run_view(
    app: &mut App,
    env: &Env,
    n: usize,
    g: usize,
    views: &[GoalView],
    mode: Mode,
) -> Run {
    let mut run = Run::default();
    open(app);
    let walk = shape(app, env.tc, n);
    assert_eq!(walk.status(), 0, "{}", env.ring.labels[n]);
    run.spent.walk = u64::from(walk.tstates);
    let table = Table::read(app);
    let found = find(app);
    assert_eq!(found.status(), 0, "{}: find", env.ring.labels[n]);
    run.spent.find = u64::from(found.tstates);
    let dropped = drop_walk(app);
    assert_eq!(dropped.status(), 0, "{}: fm_drop", env.ring.labels[n]);
    run.spent.drop = u64::from(dropped.tstates);

    let view = &views[g];
    let order: Vec<usize> = std::iter::once(g)
        .chain(table.subgoals(g).iter().map(|&s| usize::from(s)))
        .collect();
    let what = |i: usize| format!("{} goal {g} statement {i}", env.ring.labels[n]);
    for (i, &sg) in order.iter().enumerate() {
        let built = goal(app, sg, 0);
        run.spent.goals += u64::from(built.tstates);
        assert_eq!(built.status(), 0, "{}: pw_goal", what(i));
        let placed = put(app, &built);
        run.spent.puts += u64::from(placed.tstates);
        if placed.status() == LIMIT {
            break;
        }
        assert_eq!(placed.status(), 0, "{}: fm_put", what(i));
        run.kinds.push((built.regs.bc & 0xFF) as u8);
        run.put += 1;
    }
    run.kept = run.put;
    for i in 0..run.put {
        assert_eq!(
            select(app, if i == 0 { 0xFF } else { (i - 1) as u8 }).status(),
            0
        );
        let built = nodes(app);
        run.spent.nodes += u64::from(built.tstates);
        if built.status() == LIMIT {
            let cut = trim(app, i as u8);
            run.spent.trims += u64::from(cut.tstates);
            assert_eq!(cut.status(), 0, "{}: fm_trim", what(i));
            assert_eq!(
                usize::from(cut.regs.bc >> 8),
                i,
                "{}: statements left",
                what(i)
            );
            run.trimmed = Some(i);
            run.kept = i;
            break;
        }
        assert_eq!(built.status(), 0, "{}: fm_nodes", what(i));
        run.node_calls.push(u64::from(built.tstates));
    }
    let statements: Vec<&Expr> = std::iter::once(&view.goal).chain(&view.subgoals).collect();
    let want = if statement_within(&view.goal) {
        1 + subgoals_within(&view.goal, &view.subgoals)
    } else {
        0
    };
    assert_eq!(run.kept, want, "{}: the statements kept", what(0));
    assert_eq!(
        run.kinds.len(),
        run.put,
        "{}: every statement put has its kind",
        what(0)
    );
    for (i, expr) in statements.iter().copied().enumerate().take(run.kept) {
        let have = held(app, i);
        let ids: Vec<&str> = have
            .ids
            .iter()
            .map(|&id| env.names[usize::from(id)].as_str())
            .collect();
        assert_eq!(ids, expr.tokens(), "{}: tokens", what(i));
        assert_eq!(have.nodes, spans(expr), "{}: nodes", what(i));
        run.tokens += ids.len();
        run.nodes += have.nodes.len();
        run.stmt.push((ids.len() as u64, have.nodes.len() as u64));
    }
    if mode != Mode::Nodes {
        let width = TEXT_WIDTH - indent(view.subgoals.len());
        let fit = fit_each(app, GOAL_ROWS, width, STATEMENT_WIDTH);
        run.spent.fit = u64::from(fit.tstates);
        assert_eq!(fit.status(), 0, "{}: fm_fit_each", what(0));
        far(app, "far_ui_clear", In::default());
        let rows = goal_layout(&view.goal, false).rows();
        let subs = subgoal_layouts(&view.goal, &view.subgoals);
        for i in 0..run.kept {
            assert_eq!(
                select(app, if i == 0 { 0xFF } else { (i - 1) as u8 }).status(),
                0
            );
            let (x, row, w, window) = if i == 0 {
                (GUTTER, 1, STATEMENT_WIDTH, (1u8, 1 + GOAL_ROWS as u8))
            } else {
                let row = 1 + rows + i;
                (
                    MARGIN + indent(view.subgoals.len()),
                    row,
                    width,
                    (row as u8, row as u8 + 1),
                )
            };
            let counted = far(
                app,
                "far_fm_rows",
                In {
                    de: (w as u16) << 8,
                    ..In::default()
                },
            );
            assert_eq!(counted.status(), 0, "{}: fm_rows", what(i));
            let lines = usize::from(counted.regs.bc >> 8);
            let want = if i == 0 { rows } else { subs[i - 1].0.rows() };
            assert_eq!(lines, want, "{}: the lines fm_rows counts", what(i));
            run.folded_rows.push(lines);
            let drawn = far(
                app,
                "far_fm_draw",
                In {
                    hl: row as u16,
                    de: ((w as u16) << 8) | x as u16,
                    bc: (u16::from(window.0) << 8) | u16::from(window.1),
                    ..In::default()
                },
            );
            run.spent.draw += u64::from(drawn.tstates);
            run.drawn.push(u64::from(drawn.tstates));
            assert_eq!(drawn.status(), 0, "{}: fm_draw", what(i));
        }
        if mode == Mode::Frames {
            let got = app.frame();
            same_frame(&what(0), &got, &model_frame(view, run.kept - 1));
        }
    }
    run
}

/// What every goal of every walkable theorem gave.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub theorems: usize,
    pub refused: usize,
    pub views: usize,
    pub replaced: usize,
    pub hypotheses: usize,
    pub roots: usize,
    pub whole: usize,
    pub left_out: usize,
    pub statements_left_out: usize,
    pub trimmed: usize,
    pub put_refused: usize,
    pub tokens: usize,
    pub nodes: usize,
}

/// The sizes of the views by tokens, for the sample: (tokens, theorem, goal).
pub type Sizes = Vec<(usize, usize, usize)>;

/// The T-states of the whole sequence of each view: (T-states, theorem, goal).
pub type Sizes64 = Vec<(u64, usize, usize)>;

/// The T-states of the entries of every view: the whole sequence, fm_drop, the mean fm_put of a
/// view, each fm_trim and fm_fit_each.
#[derive(Default)]
pub struct Costs {
    pub whole: Sizes64,
    /// Per view: its theorem, goal and the T-states of each entry.
    pub spent: Vec<(usize, usize, Spent)>,
    pub drop: Vec<u64>,
    pub puts: Vec<u64>,
    pub trims: Vec<u64>,
    pub fit: Vec<u64>,
    /// fm_draw of the goal, and of each subgoal's one line.
    pub goal_draw: Vec<u64>,
    pub row_draw: Vec<u64>,
    /// Per view: tokens and nodes of the statements kept and the T-states of fm_fit_each.
    pub fits: Vec<(u64, u64, u64)>,
    /// Per fm_nodes call: the statement's tokens and nodes and the T-states.
    pub node_calls: Vec<(u64, u64, u64)>,
}

/// Every goal of the theorems in `range` of `env`'s library.
pub fn every_goal(
    app: &mut App,
    env: &Env,
    range: std::ops::Range<usize>,
    sizes: &mut Sizes,
    costs: &mut Costs,
) -> Counts {
    let mut counts = Counts::default();
    for &n in env.ring.theorems.iter().filter(|n| range.contains(n)) {
        open(app);
        let walked = shape(app, env.tc, n);
        let goals = env.lib.goals(n);
        let goals = match goals {
            Ok(goals) => goals,
            Err(why) => {
                let syntax = walked.status() == SYNTAX;
                assert!(
                    walked.status() == 0 || syntax,
                    "{}: status {}",
                    env.ring.labels[n],
                    walked.status()
                );
                assert_eq!(
                    syntax,
                    why == "it proves a syntax statement",
                    "{}: {why}",
                    env.ring.labels[n]
                );
                counts.refused += 1;
                continue;
            }
        };
        assert_eq!(walked.status(), 0, "{}", env.ring.labels[n]);
        let table = Table::read(app);
        let views = pair(env, &goals, &table);
        counts.theorems += 1;
        for g in 0..table.goals {
            let run = run_view(app, env, n, g, &views, Mode::Drawn);
            counts.views += 1;
            counts.replaced += usize::from(run.kinds[0] == 0);
            counts.hypotheses += usize::from(run.kinds[0] == 1);
            counts.roots += usize::from(run.kinds[0] == 2);
            let all = 1 + views[g].subgoals.len();
            counts.whole += usize::from(run.kept == all);
            counts.left_out += usize::from(run.kept < all);
            counts.statements_left_out += all - run.kept;
            counts.trimmed += usize::from(run.trimmed.is_some());
            counts.put_refused += usize::from(run.put < all);
            counts.tokens += run.tokens;
            counts.nodes += run.nodes;
            sizes.push((run.tokens, n, g));
            costs.whole.push((run.spent.all(), n, g));
            costs.spent.push((n, g, run.spent));
            costs.drop.push(run.spent.drop);
            costs.fit.push(run.spent.fit);
            costs
                .fits
                .push((run.tokens as u64, run.nodes as u64, run.spent.fit));
            for (&(tokens, nodes), &t) in run.stmt.iter().zip(&run.node_calls) {
                costs.node_calls.push((tokens, nodes, t));
            }
            costs.goal_draw.push(run.drawn[0]);
            costs.row_draw.extend_from_slice(&run.drawn[1..]);
            costs.puts.push(run.spent.puts / run.put as u64);
            if run.trimmed.is_some() {
                costs.trims.push(run.spent.trims);
            }
        }
    }
    counts
}

/// Views spread over the sizes: the smallest, the median, each decile and the largest, once each.
pub fn sample(sizes: &mut Sizes) -> Vec<(usize, usize, usize)> {
    sizes.sort();
    let last = sizes.len() - 1;
    let mut at: Vec<usize> = (0..=10).map(|d| last * d / 10).collect();
    at.push(last / 2);
    at.sort_unstable();
    at.dedup();
    at.into_iter().map(|i| sizes[i]).collect()
}

/// The sampled views again, fitted and drawn.
pub fn frames_of(app: &mut App, env: &Env, picked: &[(usize, usize, usize)]) -> usize {
    let mut drawn = 0;
    for &(_, n, g) in picked {
        open(app);
        assert_eq!(shape(app, env.tc, n).status(), 0);
        let goals = env.lib.goals(n).unwrap();
        let views = pair(env, &goals, &Table::read(app));
        let run = run_view(app, env, n, g, &views, Mode::Frames);
        assert!(!run.folded_rows.is_empty());
        drawn += 1;
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checking_frames::proofs;
    use crate::fixture;

    /// What every goal of the fixture proofs gave, exactly.
    const FIXTURE: Counts = Counts {
        theorems: 62,
        refused: 0,
        views: 203,
        replaced: 71,
        hypotheses: 70,
        roots: 62,
        whole: 203,
        left_out: 0,
        statements_left_out: 0,
        trimmed: 0,
        put_refused: 0,
        tokens: 3960,
        nodes: 2177,
    };

    #[test]
    fn every_goal_of_the_fixture_proofs_is_put_and_built_as_the_model_has_it_and_a_sample_is_drawn()
    {
        let bytes = fixture::proofs();
        let env = Env::new(&bytes);
        let mut app = App::start(proofs());
        let mut sizes = Sizes::new();
        let counts = every_goal(
            &mut app,
            &env,
            0..usize::MAX,
            &mut sizes,
            &mut Costs::default(),
        );
        println!("{counts:?}");
        assert_eq!(counts, FIXTURE);
        let picked = sample(&mut sizes);
        assert!(picked.len() >= 8, "{} views sampled", picked.len());
        let drawn = frames_of(&mut app, &env, &picked);
        assert_eq!(drawn, picked.len());
    }

    fn lcd_differs(app: &mut App) -> usize {
        let frame = app.frame();
        let lcd = app.m.lcd_ram();
        (0..64 * 96)
            .filter(|&i| {
                let (y, x) = (i / 96, i % 96);
                lcd.pixel(x, y) != (frame[y * 12 + x / 8] & (0x80 >> (x % 8)) != 0)
            })
            .count()
    }

    #[test]
    fn a_put_statement_marks_the_rows_it_draws_so_the_masked_blit_sends_them() {
        let bytes = fixture::proofs();
        let env = Env::new(&bytes);
        let mut app = App::start(proofs());
        let (dirty, sent) = (app.label("ui_dirty"), app.label("ui_sent"));
        let n = env
            .ring
            .theorems
            .iter()
            .copied()
            .find(|&n| {
                open(&mut app);
                shape(&mut app, env.tc, n).status() == 0 && env.lib.goals(n).is_ok()
            })
            .expect("a walkable theorem");
        open(&mut app);
        assert_eq!(shape(&mut app, env.tc, n).status(), 0);
        let table = Table::read(&mut app);
        assert_eq!(drop_walk(&mut app).status(), 0);
        let built = goal(&mut app, table.root(), 0);
        assert_eq!(built.status(), 0);
        assert_eq!(put(&mut app, &built).status(), 0);
        assert_eq!(select(&mut app, 0xFF).status(), 0);
        assert_eq!(nodes(&mut app).status(), 0);
        assert_eq!(
            fit_each(&mut app, GOAL_ROWS, TEXT_WIDTH, STATEMENT_WIDTH).status(),
            0
        );
        far(&mut app, "far_ui_clear", In::default());
        app.poke(dirty, &[0xFF]);
        far(&mut app, "far_ui_blit", In::default());
        assert_eq!(app.peek(dirty, 1), [0], "the blit took every mark");
        assert_eq!(lcd_differs(&mut app), 0, "a blank frame is on the LCD");
        let width = (STATEMENT_WIDTH as u16) << 8;
        let rows = far(
            &mut app,
            "far_fm_rows",
            In {
                de: width,
                ..In::default()
            },
        );
        assert_eq!(rows.status(), 0);
        let input = In {
            hl: 1,
            de: width | GUTTER as u16,
            bc: (1 << 8) | (1 + GOAL_ROWS as u16),
            ..In::default()
        };
        assert_eq!(far(&mut app, "far_fm_draw", input).status(), 0);
        let marked = app.peek(dirty, 1)[0];
        assert!(marked != 0 && marked != 0xFF, "rows marked: {marked:02X}");
        let blank = app.peek(sent, 1)[0];
        assert!(
            lcd_differs(&mut app) > 0,
            "the statement is not on the LCD yet"
        );
        far(&mut app, "far_ui_blit", In::default());
        assert_eq!(app.peek(sent, 1), [marked], "the blit sent the marked rows");
        assert_ne!(blank, marked);
        assert_eq!(lcd_differs(&mut app), 0, "the LCD holds the frame");
    }
}
