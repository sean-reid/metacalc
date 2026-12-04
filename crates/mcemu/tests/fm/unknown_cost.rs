//! What an unknown costs fm: fm_put, fm_nodes, fm_draw of a full window, fm_fit and the pass that
//! applies a fold, for a statement whose every variable is an unknown against the same statement
//! with its variables, and the six-row frame with the cursor on the dearest node.

use crate::fixture;
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::unknown::*;
use mcui::canvas::{GUTTER, STATEMENT_WIDTH};

/// A statement as fm_put takes it: the symbol ids, the tree and the numbers after it.
#[derive(Clone)]
pub struct Raw {
    pub tokens: Vec<u8>,
    pub tree: Vec<u8>,
    pub trailer: Vec<u8>,
}

impl Raw {
    pub fn of(b: &Built) -> Raw {
        Raw {
            tokens: b.tokens.clone(),
            tree: b.tree.clone(),
            trailer: b.trailer.clone(),
        }
    }

    pub fn stage(&self, fm: &mut Fm) -> Regs {
        fm.stage_unknowns(&self.tokens, &self.tree, &self.trailer)
    }
}

/// A library statement as its tokens and tree give it, and the same with each variable an unknown
/// of a number of its own. A variable is a token with an id past the constants and a tree byte of
/// 80h and over; the number is the variable's own, so a tree and its tokens agree in any order.
pub fn pair(bytes: &[u8], n: u16, k: u8) -> (Raw, Raw) {
    let constants = decoded(bytes).constants.len();
    let (ids, tree) = Fm::new(bytes)
        .parts(n, k)
        .expect("the statement has a tree");
    let plain = Raw {
        tokens: ids.clone(),
        tree: tree.clone(),
        trailer: Vec::new(),
    };
    let leaves = tree.iter().filter(|&&b| b >= 0x80).count();
    let variables = ids
        .iter()
        .filter(|&&id| usize::from(id) >= constants)
        .count();
    assert_eq!(leaves, variables, "a leaf for each variable token");
    assert!(leaves > 0);
    assert!(
        tree.iter().all(|&b| b != 0x7F && b != 0xFF),
        "one byte nodes"
    );
    let number = |variable: usize| (variable * 37 % 255) as u8;
    let trailer: Vec<u8> = ids
        .iter()
        .filter(|&&id| usize::from(id) >= constants)
        .map(|&id| number(usize::from(id) - constants))
        .collect();
    let tokens = ids
        .iter()
        .map(|&id| {
            if usize::from(id) >= constants {
                0xFF
            } else {
                id
            }
        })
        .collect();
    let mut unknown_tree = Vec::new();
    for &b in &tree {
        if b >= 0x80 {
            unknown_tree.extend([0xFF, number(usize::from(b - 0x80))]);
        } else {
            unknown_tree.push(b);
        }
    }
    let unknown = Raw {
        tokens,
        tree: unknown_tree,
        trailer,
    };
    (plain, unknown)
}

/// The T-states of each entry, less the call's own overhead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Costs {
    pub put: u32,
    pub nodes: u32,
    pub draw: u32,
    pub fold: u32,
    pub fit: u32,
}

/// Runs `raw` through the entries on a machine of its own: the node that hides most tokens under
/// the root is folded, found from the table, and the same node is folded in a pair's other half.
fn costs(bytes: &[u8], raw: &Raw, fold: Option<usize>) -> (Costs, usize) {
    let mut fm = Fm::new(bytes);
    assert_eq!(fm.drop_all().status(), 0);
    let zero = fm.rig.call("CALL_NOP", Regs::default()).tstates;
    let regs = raw.stage(&mut fm);
    let put = fm.rig.call("FM_PUT", regs);
    assert_eq!(put.status(), 0, "fm_put");
    assert_eq!(fm.select(0xFF).status(), 0);
    let nodes = fm.nodes();
    assert_eq!(
        nodes.status(),
        0,
        "fm_nodes, {} unknowns",
        raw.trailer.len()
    );
    let table = fm.table(count(nodes));
    let wide = (1..table.len())
        .filter(|&i| table[i].0 < table[i].1)
        .max_by_key(|&i| table[i].1 - table[i].0)
        .expect("a node under the root that holds tokens");
    let node = fold.unwrap_or(wide);
    fm.clear();
    let drawn = fm.draw(GUTTER, 1, STATEMENT_WIDTH, (1, 7));
    assert_eq!(drawn.status(), 0, "fm_draw");
    assert_eq!(fm.rows(94).status(), 0);
    assert_eq!(fm.fold(node, 1).status(), 0, "fm_fold");
    let after = fm.rows(94);
    assert_eq!(after.status(), 0);
    let cached = fm.rows(94);
    assert_eq!(cached.status(), 0);
    let fit = fm.fit(2, STATEMENT_WIDTH, STATEMENT_WIDTH);
    assert_eq!(fit.status(), 0, "fm_fit");
    let costs = Costs {
        put: put.tstates - zero,
        nodes: nodes.tstates - zero,
        draw: drawn.tstates - zero,
        fold: after.tstates - cached.tstates,
        fit: fit.tstates - zero,
    };
    (costs, node)
}

/// The ceilings of one statement's costs, and the floors of the ones that must be the slow path.
pub struct Pins {
    pub name: &'static str,
    pub unknowns: Costs,
    pub variables: Costs,
    pub floors: Costs,
}

/// A pin is a measurement; the ceiling is 2 percent above it.
fn ceiling(measured: u32) -> u32 {
    measured + measured / 50
}

fn show(name: &str, u: &Costs, v: &Costs) {
    let pct = |u: u32, v: u32| 100.0 * (f64::from(u) - f64::from(v)) / f64::from(v);
    println!(
        "unknown cost, {name}: fm_put {} against {} ({:+.1}%), fm_nodes {} against {} ({:+.1}%), \
         fm_draw {} against {} ({:+.1}%), the pass of a fold {} against {} ({:+.1}%), \
         fm_fit {} against {} ({:+.1}%)",
        u.put,
        v.put,
        pct(u.put, v.put),
        u.nodes,
        v.nodes,
        pct(u.nodes, v.nodes),
        u.draw,
        v.draw,
        pct(u.draw, v.draw),
        u.fold,
        v.fold,
        pct(u.fold, v.fold),
        u.fit,
        v.fit,
        pct(u.fit, v.fit),
    );
}

fn measure(bytes: &[u8], n: u16, k: u8, pins: &Pins) {
    let (plain, unknown) = pair(bytes, n, k);
    let (v, node) = costs(bytes, &plain, None);
    let (u, _) = costs(bytes, &unknown, Some(node));
    show(pins.name, &u, &v);
    let name = pins.name;
    let each = |c: &Costs| {
        [
            ("fm_put", c.put),
            ("fm_nodes", c.nodes),
            ("fm_draw", c.draw),
            ("the fold's pass", c.fold),
            ("fm_fit", c.fit),
        ]
    };
    let rows = each(&u)
        .into_iter()
        .zip(each(&pins.unknowns))
        .zip(each(&pins.floors))
        .zip(each(&v).into_iter().zip(each(&pins.variables)));
    for ((((what, got), (_, pin)), (_, floor)), ((_, plain), (_, plain_pin))) in rows {
        assert!(
            got <= ceiling(pin),
            "{name}: {what} took {got}, ceiling {}",
            ceiling(pin)
        );
        assert!(got >= floor, "{name}: {what} took {got}, floor {floor}");
        assert!(
            plain <= ceiling(plain_pin),
            "{name}: {what} with variables took {plain}, ceiling {}",
            ceiling(plain_pin)
        );
        if what != "fm_draw" {
            assert!(
                got > plain,
                "{name}: {what}: unknowns {got}, variables {plain}"
            );
        }
    }
}

const LONGEST: Pins = Pins {
    name: "the fixture's longest statement",
    unknowns: Costs {
        put: 177372,
        nodes: 448980,
        draw: 148029,
        fold: 186623,
        fit: 14416019,
    },
    variables: Costs {
        put: 119069,
        nodes: 424780,
        draw: 156146,
        fold: 74846,
        fit: 7797176,
    },
    floors: Costs {
        put: 173000,
        nodes: 440000,
        draw: 145000,
        fold: 182000,
        fit: 14127000,
    },
};

#[test]
fn an_unknown_costs_what_the_pins_say_on_the_fixtures_longest_statement() {
    let bytes = fixture::nodes_library();
    measure(&bytes, number_of(&bytes, "longest"), 0xFF, &LONGEST);
}

/// The budget of one frame, 50 ms at 6 MHz.
const BUDGET: u32 = 300_000;

/// fm_draw of the six content rows with the cursor on each node of `raw` in turn, put alone: asserts
/// the draw with the cursor on the dearest node is within a ceiling 2 percent over `pin` and the
/// budget, and costs more than with no cursor.
fn cursor_frame(name: &str, bytes: &[u8], raw: &Raw, pin: u32) {
    let mut fm = Fm::new(bytes);
    assert_eq!(fm.drop_all().status(), 0);
    let zero = fm.rig.call("CALL_NOP", Regs::default()).tstates;
    let regs = raw.stage(&mut fm);
    assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    let nodes = count(fm.nodes());
    assert!(
        count(fm.rows(STATEMENT_WIDTH)) >= 6,
        "a statement of six rows"
    );
    fm.clear();
    let plain = fm.draw(GUTTER, 1, STATEMENT_WIDTH, (1, 7));
    assert_eq!(plain.status(), 0);
    let plain = plain.tstates - zero;
    let mut worst = (0, 0);
    for node in 0..nodes {
        assert_eq!(fm.cursor(node as u8).status(), 0);
        fm.clear();
        let drawn = fm.draw(GUTTER, 1, STATEMENT_WIDTH, (1, 7));
        assert_eq!(drawn.status(), 0);
        if drawn.tstates - zero > worst.1 {
            worst = (node, drawn.tstates - zero);
        }
    }
    println!(
        "unknown cost, {name}: fm_draw of six rows with the cursor on node {} of {nodes}: {} \
         against {plain} with none",
        worst.0, worst.1
    );
    assert!(worst.1 > plain, "{name}: the cursor adds to the draw");
    assert!(
        worst.1 <= ceiling(pin),
        "{name}: {} over {}",
        worst.1,
        ceiling(pin)
    );
    assert!(worst.1 < BUDGET, "{name}: {} against {BUDGET}", worst.1);
}

const LONGEST_CURSOR: u32 = 171240;

#[test]
fn a_six_row_frame_with_the_cursor_on_the_dearest_node_of_a_statement_with_unknowns_is_in_budget() {
    let bytes = fixture::nodes_library();
    let (_, unknown) = pair(&bytes, number_of(&bytes, "longest"), 0xFF);
    cursor_frame(
        "the fixture's longest statement",
        &bytes,
        &unknown,
        LONGEST_CURSOR,
    );
}

const RING_CURSOR: u32 = 154949;

const RING: Pins = Pins {
    name: "ring's largest statement",
    unknowns: Costs {
        put: 119146,
        nodes: 348670,
        draw: 130569,
        fold: 105906,
        fit: 1364905,
    },
    variables: Costs {
        put: 75436,
        nodes: 334230,
        draw: 149355,
        fold: 33621,
        fit: 638540,
    },
    floors: Costs {
        put: 116000,
        nodes: 341000,
        draw: 127000,
        fold: 103000,
        fit: 1337000,
    },
};

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding ring.mclib>"]
fn an_unknown_costs_what_the_pins_say_on_a_statement_the_size_of_rings_largest() {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    let bytes = std::fs::read(format!("{dir}/ring.mclib")).expect("the library reads");
    let (n, k, tokens) = statements(&decoded(&bytes))
        .into_iter()
        .max_by_key(|(_, _, t)| t.len())
        .unwrap();
    println!(
        "ring's largest statement: {k} of assertion {n}, {} tokens",
        tokens.len()
    );
    measure(&bytes, n, k, &RING);
    let fixed = [
        (
            "the pass with unknowns",
            "ring's largest statement that pass takes",
            RING.unknowns.fold,
        ),
        (
            "the pass with variables",
            "105,906 against",
            RING.variables.fold,
        ),
        (
            "fm_fit with unknowns",
            "33,621 and fm_fit",
            RING.unknowns.fit,
        ),
        (
            "fm_fit with variables",
            "1,364,905 against",
            RING.variables.fit,
        ),
    ];
    for (what, after, pin) in fixed {
        assert_eq!(header_figure(after), pin, "the header's {what}");
    }
    let (_, unknown) = pair(&bytes, n, k);
    cursor_frame("ring's largest statement", &bytes, &unknown, RING_CURSOR);
    assert_eq!(
        heaviest_six_row_statements(&bytes, 1),
        [(n, k)],
        "ring's largest statement is the one whose six rows cost most to draw"
    );
}
