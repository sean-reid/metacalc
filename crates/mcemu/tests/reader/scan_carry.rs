use crate::scan::primed;
use crate::scan_edges::{STACK_BELOW_RETURN, stack_used_at};
use crate::scanlib::*;
use crate::support::*;
use crate::treelibs::{number, pack_with_sections};

/// The packed table starts at A8E0h, so the entries of index 64 and up lie past a low-byte carry.
const CARRY: Place = Place {
    block: 0xA800,
    arities: 0xA8E0,
    goal: 0xA940,
};
const SYNTAX: usize = 72;
const FIRST_PAST: usize = 64;

fn arity(i: usize) -> usize {
    i % 3
}

fn text(i: usize, kids: &[String]) -> String {
    match arity(i) {
        0 => format!("K{i}"),
        1 => format!("K{i} {}", kids[0]),
        _ => format!("( {} K{i} {} )", kids[0], kids[1]),
    }
}

fn vars(n: usize) -> Vec<String> {
    ["p", "q"][..n].iter().map(|v| v.to_string()).collect()
}

/// A syntax axiom for each index, whose arity follows its index, then statements whose root and
/// first child are among indices 62 to 69, the first child alone and with a node of its own.
fn source() -> String {
    let consts: Vec<String> = (0..SYNTAX).map(|i| format!("K{i}")).collect();
    let mut src = format!(
        "$c |- wff ( ) {} $.\n$v p q $.\nwp $f wff p $.\nwq $f wff q $.\n",
        consts.join(" ")
    );
    for i in 0..SYNTAX {
        src += &format!("w{i} $a wff {} $.\n", text(i, &vars(arity(i))));
    }
    let near = 62..70;
    let child = |c: usize, inner: Option<usize>| {
        let mut kids = vars(arity(c));
        if let (Some(c2), false) = (inner, kids.is_empty()) {
            kids[0] = text(c2, &vars(arity(c2)));
        }
        text(c, &kids)
    };
    let mut n = 0;
    for r in near.clone().filter(|&r| arity(r) > 0) {
        for c in near.clone() {
            for inner in std::iter::once(None).chain(near.clone().map(Some)) {
                let kids = [child(c, inner), "q".to_string()];
                src += &format!("a{n} $a |- {} $.\n", text(r, &kids));
                n += 1;
            }
        }
    }
    src + "last $a |- p $.\n"
}

fn index_of(host: &Host, bytes: &[u8], label: &str) -> u8 {
    let n = number(bytes, label);
    host.syntax.iter().position(|&s| s == n).unwrap() as u8
}

#[test]
fn a_table_past_a_low_byte_carry_gives_the_models_hits_and_the_exact_stack() {
    let src = source();
    let bytes = pack_with_sections(&src);
    let host = Host::of(&bytes);
    let catalog = leaked_catalog(&src);
    let syntax = syntax_stmts(&catalog, &host);
    assert_eq!(host.arities.len(), SYNTAX);
    for i in 0..SYNTAX {
        assert_eq!(usize::from(index_of(&host, &bytes, &format!("w{i}"))), i);
        assert_eq!(usize::from(host.arities[i]), arity(i));
    }
    let carries = |i: usize| (CARRY.arities & 0xFF) + (i / 2) as u16 > 0xFF;
    assert!(!carries(FIRST_PAST - 1) && carries(FIRST_PAST));
    let mut rig = primed(&bytes);
    let bound = (host.conclusions.len() - 1) as u16;
    let mut kinds = std::collections::BTreeMap::new();
    let (mut goals, mut hits) = (0, 0);
    let mut stacked = std::collections::BTreeSet::new();
    for m in (0..host.conclusions.len()).step_by(3) {
        let Some(tree) = host.conclusions[m].as_ref() else {
            continue;
        };
        for goal in goals_from(&host, tree, 3) {
            if !goal_ok(&host, &goal) || goal.len() < 2 {
                continue;
            }
            let (root, first) = (usize::from(goal[0]), usize::from(goal[1]));
            let past = root >= FIRST_PAST && (FIRST_PAST..0x80).contains(&first);
            let want = model_hits(&catalog, &syntax, &goal, usize::from(bound));
            assert_eq!(
                want,
                host.expected(&goal, usize::from(bound)),
                "{goal:02X?}"
            );
            let (got, _) = rig.scan_all(CARRY, &goal, &host, bound, 700);
            assert_eq!(got, want, "goal {goal:02X?}");
            goals += 1;
            hits += got.len();
            if !past {
                continue;
            }
            let kind = (root % 2, arity(root), first % 2, arity(first));
            *kinds.entry(kind).or_insert(0usize) += 1;
            if !got.is_empty() && stacked.insert(kind) {
                for (what, budget, status) in [("found", 400, ST_OK), ("more", 1, ST_MORE)] {
                    let block = [0, bound, budget, CARRY.arities];
                    let (s, used) = stack_used_at(CARRY, &bytes, block, &goal, &host.arities);
                    assert_eq!(s, status, "{what} {goal:02X?}");
                    assert_eq!(used - 2, STACK_BELOW_RETURN, "{what} {goal:02X?}");
                }
            }
        }
    }
    println!(
        "goals {goals}, hits {hits}, kinds {kinds:?}, stacked {}",
        stacked.len()
    );
    assert_eq!(
        (goals, hits),
        (291, 2319),
        "goals and the hits the model gives them"
    );
    assert_eq!(
        (kinds.len(), stacked.len()),
        (24, 24),
        "kinds of goal past the carry"
    );
    assert!(kinds.values().all(|&n| n >= 3), "every kind has goals");
    for root in 0..2 {
        for first in 0..2 {
            for a in 0..3 {
                assert!(
                    kinds
                        .keys()
                        .any(|k| k.0 == root && k.2 == first && k.3 == a),
                    "root parity {root}, first parity {first}, first arity {a}"
                );
            }
        }
    }
}
