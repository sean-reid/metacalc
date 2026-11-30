//! What the proof view's entries cost on the reference OS at 6 MHz, ignored in the default run:
//! fm_put of a root goal against fm_statement of the same statement, each with a cold and a warm
//! width cache, fm_drop on both marks, fm_trim, and fm_fit_each for a median and the worst view of
//! ring. The same calls on the stub OS are printed beside each figure. A figure is pinned within 2
//! percent above and 5 percent below what was measured, so a cold path that stopped measuring
//! fails the floor.

use crate::app::*;
use crate::built::shipped_staged;
use crate::list_real::RING;
use crate::list_rig::Lister;
use crate::proof_calls::*;
use crate::proof_view::*;
use crate::pw_rom::near;

/// The view whose fm_fit_each costs about the median of ring's 20,000 views (44,673), and the one
/// that costs most (3,157,826), as (theorem, goal).
const MEDIAN_VIEW: (&str, usize) = ("isrng", 8);
const WORST_VIEW: (&str, usize) = ("isrng", 48);

/// The figures of one theorem's root goal, as (name, T-states) in the order they are taken.
type Figures = Vec<(String, u32)>;

fn tokens_of(app: &mut App, i: usize) -> Vec<u8> {
    held(app, i).ids
}

/// fm_statement and fm_put of the conclusion of theorem `n`, cold then warm, and fm_drop on both
/// marks. The two loads hold the same token records.
fn statement_and_put(app: &mut App, env: &Env, n: usize, name: &str) -> Figures {
    let mut out = Figures::new();
    let mut take = |what: &str, done: &Done| {
        assert_eq!(done.status(), 0, "{name}: {what}");
        out.push((format!("{name} {what}"), done.tstates));
    };
    let load = |app: &mut App| {
        far(
            app,
            "far_fm_statement",
            In {
                hl: n as u16,
                de: 0xFF,
                ..In::default()
            },
        )
    };
    open(app);
    let cold = load(app);
    take("fm_statement, cold cache", &cold);
    let stored = tokens_of(app, 0);
    let warm = load(app);
    take("fm_statement, warm cache", &warm);
    let dropped = drop_walk(app);
    take("fm_drop on FM_OWNED", &dropped);

    open(app);
    assert_eq!(shape(app, env.tc, n).status(), 0, "{name}: walk");
    let table = Table::read(app);
    assert_eq!(find(app).status(), 0);
    let dropped = drop_walk(app);
    take("fm_drop on FM_WALKED", &dropped);
    let built = goal(app, table.root(), 0);
    assert_eq!(built.status(), 0);
    let placed = put(app, &built);
    take("fm_put, cold cache", &placed);
    assert_eq!(tokens_of(app, 0), stored, "{name}: the same token records");
    assert_eq!(trim(app, 0).status(), 0);
    let built = goal(app, table.root(), 0);
    assert_eq!(built.status(), 0);
    let placed = put(app, &built);
    take("fm_put, warm cache", &placed);
    assert_eq!(tokens_of(app, 0), stored, "{name}: warm, the same records");
    out
}

/// fm_trim at 1 and at 0 of a store of every statement of view `g` of theorem `n`, tables built.
fn trims(app: &mut App, env: &Env, n: usize, g: usize) -> Figures {
    open(app);
    assert_eq!(shape(app, env.tc, n).status(), 0);
    let table = Table::read(app);
    assert_eq!(find(app).status(), 0);
    assert_eq!(drop_walk(app).status(), 0);
    let order: Vec<usize> = std::iter::once(g)
        .chain(table.subgoals(g).iter().map(|&s| usize::from(s)))
        .collect();
    assert!(order.len() >= 3, "{} statements", order.len());
    for &sg in &order {
        let built = goal(app, sg, 0);
        assert_eq!(built.status(), 0);
        assert_eq!(put(app, &built).status(), 0);
    }
    for i in 0..order.len() {
        assert_eq!(
            select(app, if i == 0 { 0xFF } else { (i - 1) as u8 }).status(),
            0
        );
        assert_eq!(nodes(app).status(), 0);
    }
    let mid = trim(app, 1);
    assert_eq!((mid.status(), mid.regs.bc >> 8), (0, 1));
    let all = trim(app, 0);
    assert_eq!(all.status(), 0);
    vec![
        (
            format!("fm_trim at 1 of {} statements", order.len()),
            mid.tstates,
        ),
        ("fm_trim at 0".to_string(), all.tstates),
    ]
}

fn fit_of(app: &mut App, env: &Env, theorem: &str, g: usize) -> (Figures, usize) {
    let n = env.ring.labels.iter().position(|l| l == theorem).unwrap();
    open(app);
    assert_eq!(shape(app, env.tc, n).status(), 0);
    let goals = env.lib.goals(n).unwrap();
    let views = pair(env, &goals, &Table::read(app));
    let run = run_view(app, env, n, g, &views, Mode::Drawn);
    let label = format!("fm_fit_each, {theorem} goal {g} ({} tokens)", run.tokens);
    (vec![(label, run.spent.fit as u32)], run.tokens)
}

fn everything(app: &mut App, env: &Env, median: usize, largest: usize) -> Figures {
    let labels = &env.ring.labels;
    let mut all = Figures::new();
    all.extend(statement_and_put(
        app,
        env,
        median,
        &format!("median {}", labels[median]),
    ));
    all.extend(statement_and_put(
        app,
        env,
        largest,
        &format!("largest {}", labels[largest]),
    ));
    let n = labels.iter().position(|l| l == WORST_VIEW.0).unwrap();
    all.extend(trims(app, env, n, WORST_VIEW.1));
    all.extend(fit_of(app, env, MEDIAN_VIEW.0, MEDIAN_VIEW.1).0);
    all.extend(fit_of(app, env, WORST_VIEW.0, WORST_VIEW.1).0);
    all
}

/// What each figure measured on the reference OS at 6 MHz, in the order they are taken: the two
/// theorems' statement, drop, drop on a walk and put figures, then the trims, then the fits.
const PINNED: [(&str, u32); 16] = [
    ("fm_statement, cold cache", 42_923),
    ("fm_statement, warm cache", 13_599),
    ("fm_drop on FM_OWNED", 7_484),
    ("fm_drop on FM_WALKED", 7_582),
    ("fm_put, cold cache", 14_686),
    ("fm_put, warm cache", 8_102),
    ("fm_statement, cold cache", 82_184),
    ("fm_statement, warm cache", 44_847),
    ("fm_drop on FM_OWNED", 7_484),
    ("fm_drop on FM_WALKED", 7_582),
    ("fm_put, cold cache", 53_035),
    ("fm_put, warm cache", 36_278),
    ("fm_trim at 1 of 3 statements", 1_734),
    ("fm_trim at 0", 1_343),
    ("fm_fit_each, isrng goal 8 (20 tokens)", 44_564),
    ("fm_fit_each, isrng goal 48 (354 tokens)", 3_157_826),
];

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_entries_of_a_proof_view_cost_this_much_on_the_reference_os_and_the_stub() {
    let mut list = Lister::on_rom(RING);
    let bytes = list.built.library.clone().unwrap();
    let env = Env::new(&bytes);
    let library = mcpack::library::decode(&bytes).unwrap();
    let mut walkable: Vec<usize> = env
        .ring
        .theorems
        .iter()
        .copied()
        .filter(|&n| env.lib.goals(n).is_ok())
        .collect();
    walkable.sort_by_key(|&n| (library.assertions[n].conclusion.len(), n));
    let (median, largest) = (walkable[walkable.len() / 2], *walkable.last().unwrap());
    let rom = everything(&mut list.run.shell.app, &env, median, largest);
    let mut stub = App::start(shipped_staged());
    let on_stub = everything(&mut stub, &env, median, largest);
    assert_eq!(rom.len(), on_stub.len());
    for ((what, rom), (_, stub)) in rom.iter().zip(&on_stub) {
        println!("{what}: reference OS {rom}, stub {stub}");
    }
    assert_eq!(rom.len(), PINNED.len(), "one pin for each figure");
    for ((what, got), (name, pin)) in rom.iter().zip(&PINNED) {
        assert!(what.ends_with(name), "{what} is pinned as {name}");
        near(what, *got, *pin);
    }
    for pair in rom.chunks(6).take(2) {
        assert!(
            pair[0].1 > pair[1].1,
            "{}: the cold load measures",
            pair[0].0
        );
        assert!(
            pair[4].1 > pair[5].1,
            "{}: the cold put measures",
            pair[4].0
        );
    }
}
