//! Proof views built for the node cap, drawn through the app's far entries on the stub OS: a view
//! exactly at the 384 nodes, one under, one over, and one whose later, smaller subgoal would have
//! fit and is still left out. fm's kept statements, tokens, nodes and frame are compared with the
//! host model's, and the statements fm leaves out with the rows the model draws as a number and an
//! ellipsis.

use crate::app::*;
use crate::proof_calls::*;
use crate::proof_view::{Env, Mode, pair, run_view};
use crate::table;
use mcui::caps::{MAX_NODES, MAX_TOKENS, within};
use mcui::fold::Piece;
use mcui::subgoal_layouts;

const PROOFS: &str = include_str!("../fm/proofs.mm");

/// An axiom of three hypotheses and theorems that apply it to formulas of chosen sizes: a theorem
/// proves `( A -> ( B -> ( C -> A ) ) )` from `A`, `B` and `C`, each a run of negations over one
/// variable, so its goal and its three subgoals have node counts the sizes decide.
fn source(shapes: &[Shape]) -> String {
    let head = &PROOFS[..PROOFS
        .find("${\n  ax-mp.e1")
        .expect("the proofs start with ax-mp")];
    let mut src = head.to_string();
    src += "${\n  axw.1 $e |- ph $.\n  axw.2 $e |- ps $.\n  axw.3 $e |- ch $.\n";
    src += "  axw $a |- ( ph -> ( ps -> ( ch -> ph ) ) ) $.\n$}\n";
    for s in shapes {
        let [a, b, c] = s.sizes.map(|n| n - 1);
        let formula = |k: usize| format!("{}ph", "-. ".repeat(k));
        let wff = |k: usize| format!("f.0{}", " wn".repeat(k));
        src += &format!(
            "${{\n  {l}.1 $e |- {fa} $.\n  {l}.2 $e |- {fb} $.\n  {l}.3 $e |- {fc} $.\n",
            l = s.label,
            fa = formula(a),
            fb = formula(b),
            fc = formula(c)
        );
        src += &format!(
            "  {l} $p |- ( {fa} -> ( {fb} -> ( {fc} -> {fa} ) ) ) $= {wa} {wb} {wc} {l}.1 {l}.2 {l}.3 axw $.\n$}}\n",
            l = s.label,
            fa = formula(a),
            fb = formula(b),
            fc = formula(c),
            wa = wff(a),
            wb = wff(b),
            wc = wff(c)
        );
    }
    src
}

/// A view to build: the node counts of the three hypotheses, and what the model and fm must do
/// with it.
struct Shape {
    label: &'static str,
    sizes: [usize; 3],
    /// Nodes of the goal and of its subgoals together.
    nodes: usize,
    /// Statements kept, the goal counting one.
    kept: usize,
}

/// The goal has 3 + 2a + b + c nodes and the subgoals a, b and c: 3 + 3a + 2b + 2c in all.
const SHAPES: [Shape; 4] = [
    Shape {
        label: "under",
        sizes: [2, 120, 67],
        nodes: 383,
        kept: 4,
    },
    Shape {
        label: "exact",
        sizes: [3, 120, 66],
        nodes: 384,
        kept: 4,
    },
    Shape {
        label: "over",
        sizes: [2, 120, 68],
        nodes: 385,
        kept: 3,
    },
    Shape {
        label: "later",
        sizes: [2, 190, 1],
        nodes: 391,
        kept: 2,
    },
];

fn built() -> &'static Built {
    use std::sync::OnceLock;
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| {
        let library = crate::support::pack_all(&crate::support::parse(&source(&SHAPES)));
        let count = usize::from(table::header_of(&library).1);
        staged("pages-caps", &library, &[count])
    })
}

fn is_ellipsis(layout: &mcui::fold::Layout) -> bool {
    layout.pieces == [Piece::Ellipsis]
}

#[test]
fn views_at_the_node_cap_one_under_and_one_over_and_a_later_smaller_subgoal_left_out_are_drawn_as_the_model_has_them()
 {
    let built = built();
    let mut app = App::start(built);
    let env = Env::new(built.library.as_ref().unwrap());
    let mut checked = 0;
    for shape in &SHAPES {
        let n = env
            .ring
            .labels
            .iter()
            .position(|l| l == shape.label)
            .expect("the theorem is in the library");
        open(&mut app);
        assert_eq!(shape_walk(&mut app, &env, n), 0, "{}", shape.label);
        let table = Table::read(&mut app);
        let goals = env.lib.goals(n).expect("the model reads the theorem");
        let views = pair(&env, &goals, &table);
        let g = table.root();
        let view = &views[g];
        let what = shape.label;

        // The model's counts put the view where the shape says.
        let [a, b, c] = shape.sizes;
        let nodes: Vec<usize> = std::iter::once(&view.goal)
            .chain(&view.subgoals)
            .map(|e| e.len())
            .collect();
        assert_eq!(
            nodes,
            [3 + 2 * a + b + c, a, b, c],
            "{what}: nodes of the goal and each subgoal"
        );
        assert_eq!(nodes.iter().sum::<usize>(), shape.nodes, "{what}");
        let tokens: usize = std::iter::once(&view.goal)
            .chain(&view.subgoals)
            .map(|e| e.tokens().len())
            .sum();
        assert!(tokens < MAX_TOKENS, "{what}: {tokens} tokens");
        assert!(
            nodes.iter().all(|&n| n <= 255),
            "{what}: every statement is inside its own cap"
        );
        let all: Vec<&_> = std::iter::once(&view.goal).chain(&view.subgoals).collect();
        assert_eq!(
            within(&all),
            shape.nodes <= MAX_NODES,
            "{what}: the cap of {MAX_NODES} nodes decides"
        );
        let prefix = |count: usize| nodes[..count].iter().sum::<usize>();
        let fitting = (1..=4).take_while(|&k| prefix(k) <= MAX_NODES).count();
        assert_eq!(fitting, shape.kept, "{what}: statements within the cap");
        if shape.label == "later" {
            assert!(
                prefix(2) + nodes[3] <= MAX_NODES && prefix(3) > MAX_NODES,
                "{what}: the last subgoal alone would fit after the first, the second does not"
            );
            assert!(nodes[3] < nodes[2], "{what}: it is the smaller");
        }

        // What fm keeps after fm_trim and what the model draws as a number and an ellipsis.
        let run = run_view(&mut app, &env, n, g, &views, Mode::Frames);
        assert_eq!(run.kept, shape.kept, "{what}: statements fm keeps");
        assert_eq!(run.put, 4, "{what}: every statement is put");
        let refused = (shape.kept < 4).then_some(shape.kept);
        assert_eq!(run.trimmed, refused, "{what}: where fm_nodes refused");
        assert_eq!(
            run.nodes,
            prefix(shape.kept),
            "{what}: the nodes fm holds after the trim"
        );
        let rows = subgoal_layouts(&view.goal, &view.subgoals);
        assert_eq!(rows.len(), 3);
        for (k, (layout, _)) in rows.iter().enumerate() {
            assert_eq!(
                is_ellipsis(layout),
                k + 1 >= shape.kept,
                "{what}: subgoal {} is {}",
                k + 1,
                if k + 1 >= shape.kept {
                    "left out"
                } else {
                    "taken"
                }
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
}

fn shape_walk(app: &mut App, env: &Env, n: usize) -> u8 {
    shape(app, env.tc, n).status()
}
