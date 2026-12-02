//! What an unknown costs fm: fm_put, fm_nodes, fm_draw of a full window, fm_fit and the pass that
//! applies a fold, for a statement whose every variable is an unknown against the same statement
//! with its variables, and the bytes of fm's stack the entries reach on such a statement.

use crate::fixture;
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::unknown::*;
use crate::unknown_fold::fold_cases;
use mcui::canvas::{GUTTER, STATEMENT_WIDTH};

/// A statement as fm_put takes it: the symbol ids, the tree and the numbers after it.
#[derive(Clone)]
pub struct Raw {
    pub tokens: Vec<u8>,
    pub tree: Vec<u8>,
    pub trailer: Vec<u8>,
}

impl Raw {
    fn of(b: &Built) -> Raw {
        Raw {
            tokens: b.tokens.clone(),
            tree: b.tree.clone(),
            trailer: b.trailer.clone(),
        }
    }

    fn stage(&self, fm: &mut Fm) -> Regs {
        fm.stage_unknowns(&self.tokens, &self.tree, &self.trailer)
    }
}

/// A library statement as its tokens and tree give it, and the same with each variable an unknown
/// of a number of its own. A variable is a token with an id past the constants and a tree byte of
/// 80h and over; the number is the variable's own, so a tree and its tokens agree in any order.
fn pair(bytes: &[u8], n: u16, k: u8) -> (Raw, Raw) {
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

#[derive(Clone, Copy, PartialEq, Debug)]
enum Entry {
    Put,
    Fold,
    Draw,
    Fit,
}

/// The bytes of fm's stack an entry reaches on each statement, put alone in the store, found by
/// filling the stack with a mark first and counting what the call overwrote, with two marks.
fn reached(bytes: &[u8], raws: &[Raw], entry: Entry) -> usize {
    let mut deepest = 0;
    for mark in [0xA5u8, 0x5A] {
        let mut fm = Fm::new(bytes);
        let top = fm.rig.label("FM_STACK_TOP") - SPARE_BASE;
        let low = usize::from(fm.rig.label("FM_STACK") - SPARE_BASE);
        let fill = |fm: &mut Fm| fm.rig.m.ram_page(SPARE_PAGE)[low..usize::from(top)].fill(mark);
        let used = |fm: &mut Fm| {
            let page = fm.rig.m.ram_page(SPARE_PAGE);
            let unused = page[low..usize::from(top)]
                .iter()
                .take_while(|&&b| b == mark)
                .count();
            usize::from(top) - low - unused
        };
        for raw in raws {
            assert_eq!(fm.drop_all().status(), 0);
            let regs = raw.stage(&mut fm);
            if entry == Entry::Put {
                fill(&mut fm);
                assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0);
                deepest = deepest.max(used(&mut fm));
                continue;
            }
            assert_eq!(fm.rig.call("FM_PUT", regs).status(), 0);
            assert_eq!(fm.select(0xFF).status(), 0);
            let nodes = count(fm.nodes());
            let some = |fm: &mut Fm, every: usize| {
                for node in (0..nodes.min(120)).step_by(every) {
                    assert_eq!(fm.fold(node, 2).status(), 0);
                }
            };
            match entry {
                Entry::Fold => {
                    fill(&mut fm);
                    some(&mut fm, 1);
                }
                Entry::Draw => {
                    some(&mut fm, 3);
                    fill(&mut fm);
                    for (x, row, width, window) in [(GUTTER, 1, 94, (1, 7)), (1, 0, 30, (0, 8))] {
                        assert_eq!(fm.draw(x, row, width, window).status(), 0);
                    }
                }
                _ => {
                    fill(&mut fm);
                    assert_eq!(fm.fit(2, 94, 94).status(), 0);
                    assert_eq!(fm.fit(1, 30, 30).status(), 0);
                }
            }
            deepest = deepest.max(used(&mut fm));
        }
    }
    deepest
}

fn stack_figures(bytes: &[u8], raws: &[Raw]) -> (usize, usize, usize, usize) {
    (
        reached(bytes, raws, Entry::Put),
        reached(bytes, raws, Entry::Fold),
        reached(bytes, raws, Entry::Fit),
        reached(bytes, raws, Entry::Draw),
    )
}

#[test]
fn the_entries_reach_this_much_of_fms_stack_on_a_statement_with_unknowns() {
    let bytes = fixture::nodes_library();
    let (plain, long) = pair(&bytes, number_of(&bytes, "longest"), 0xFF);
    let lab = lab();
    let cases: Vec<Raw> = fold_cases()
        .iter()
        .map(|(_, t)| Raw::of(&lab.build(t)))
        .collect();
    let (long_got, case_got) = (
        stack_figures(&bytes, &[long]),
        stack_figures(&lab.bytes, &cases),
    );
    let variables = stack_figures(&bytes, &[plain]);
    println!(
        "fm's stack, bytes reached by fm_put, fm_fold, fm_fit, fm_draw: {long_got:?} on the longest \
         statement with unknowns, {case_got:?} on the fold cases, {variables:?} on the longest \
         with variables; the header says {}",
        header_figure("The tests measure")
    );
    assert_eq!(
        long_got,
        (14, 8, 20, 12),
        "the longest statement with unknowns"
    );
    assert_eq!(case_got, (14, 8, 24, 12), "the fold cases");
    assert_eq!(
        variables,
        (14, 8, 14, 12),
        "the longest statement with variables"
    );
    for got in [long_got, case_got, variables] {
        assert!(got.0.max(got.1).max(got.2).max(got.3) < 256);
    }
}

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
}
