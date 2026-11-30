mod support;

use mcedit::oracle::{End, Failure, Unfinished, drive, drive_with, verify_spliced};
use mcedit::{AutoOrder, AutoOutcome, Cap, Catalog, Counts, Finish, GoalId, MAX_ASSIGNS, Trial};
use mcpack::library;
use mcpack::mm::{self, Grammar};
use std::sync::OnceLock;
use std::time::Instant;
use support::snapshot;

const NAMES: [&str; 3] = ["prop", "pred", "ring"];

#[derive(Debug, PartialEq, Eq)]
enum Ended {
    Finished,
    Refused(Cap, usize),
    Search(usize),
    Stuck,
    Unknowns(usize),
    Rule,
}

struct Entry {
    label: String,
    ended: Ended,
    steps: usize,
    counts: Counts,
    finish: Finish,
    verified: bool,
    closed_by_hypothesis: usize,
    closed_otherwise: usize,
}

#[derive(Default)]
struct AutoStats {
    goals: usize,
    found: usize,
    nothing: usize,
    stopped: usize,
    attempts: usize,
}

struct Lib {
    name: &'static str,
    /// Theorems whose own proof the reference check accepts.
    entries: Vec<Entry>,
    skipped: usize,
    verified: usize,
    failures: Vec<String>,
    candidate_order: AutoStats,
    database_order: AutoStats,
}

fn dir() -> String {
    std::env::var("MCEDIT_LIBRARIES").expect("MCEDIT_LIBRARIES names the exported libraries")
}

fn run(name: &'static str) -> Lib {
    let src = std::fs::read_to_string(format!("{}/{name}.mm", dir())).unwrap();
    let db = mm::parse(src.clone().into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let cat = Catalog::new(&db, &grammar, library::crc32(src.as_bytes()));
    let mut lib = Lib {
        name,
        entries: Vec::new(),
        skipped: 0,
        verified: 0,
        failures: Vec::new(),
        candidate_order: AutoStats::default(),
        database_order: AutoStats::default(),
    };
    let started = Instant::now();
    for theorem in db.theorems() {
        let label = db.stmt(theorem).label.clone();
        let mut measured = (AutoStats::default(), AutoStats::default());
        let driven = if name == "ring" {
            drive_with(&cat, theorem, |t, goal| auto_both(t, goal, &mut measured))
        } else {
            drive(&cat, theorem)
        };
        let driven = match driven {
            Ok(d) => d,
            Err(Failure::Original(_)) => {
                lib.skipped += 1;
                continue;
            }
            Err(e) => {
                lib.failures.push(format!("{label}: {e:?}"));
                continue;
            }
        };
        for (to, from) in [
            (&mut lib.candidate_order, &measured.0),
            (&mut lib.database_order, &measured.1),
        ] {
            to.goals += from.goals;
            to.found += from.found;
            to.nothing += from.nothing;
            to.stopped += from.stopped;
            to.attempts += from.attempts;
        }
        let mut passed = false;
        let bytes = driven.trial.save(None);
        match Trial::open(cat.clone(), &bytes) {
            Err(e) => lib.failures.push(format!("{label}: open {e:?}")),
            Ok((opened, screen)) => {
                if screen.is_some() || snapshot(&opened) != snapshot(&driven.trial) {
                    lib.failures
                        .push(format!("{label}: the opened session differs"));
                }
                if driven.end == End::Finished {
                    let verified = opened
                        .export()
                        .map_err(|e| format!("{e:?}"))
                        .and_then(|f| verify_spliced(&src, &db, &f).map_err(|e| format!("{e:?}")));
                    match verified {
                        Ok(()) => {
                            passed = true;
                            lib.verified += 1;
                        }
                        Err(e) => lib.failures.push(format!("{label}: export {e}")),
                    }
                }
            }
        }
        lib.entries.push(Entry {
            label,
            ended: match driven.end {
                End::Finished => Ended::Finished,
                End::Refused { cap, step } => Ended::Refused(cap, step),
                End::Search { step } => Ended::Search(step),
                End::Stuck { .. } => Ended::Stuck,
                End::Unfinished(Unfinished::Unknowns(n)) => Ended::Unknowns(n),
                End::Unfinished(Unfinished::Rule) => Ended::Rule,
            },
            steps: driven.trial.log().len(),
            counts: driven.trial.counts(),
            finish: driven.finish,
            verified: passed,
            closed_by_hypothesis: driven.closed_by_hypothesis,
            closed_otherwise: driven.closed_otherwise,
        });
    }
    println!(
        "{name}: {} theorems, {} skipped, {} failures in {:?}",
        lib.entries.len(),
        lib.skipped,
        lib.failures.len(),
        started.elapsed()
    );
    lib
}

/// Auto in both orders on a goal with no unknown, leaving the trial as it was.
fn auto_both(t: &mut Trial, goal: GoalId, stats: &mut (AutoStats, AutoStats)) {
    let term = t.session().goal(goal).unwrap().term;
    if !t.session().store().is_ground(term) {
        return;
    }
    for (order, to) in [
        (AutoOrder::Candidates, &mut stats.0),
        (AutoOrder::Database, &mut stats.1),
    ] {
        let run = t.auto_ordered(goal, order, || false).unwrap();
        to.goals += 1;
        to.attempts += run.attempts;
        match run.outcome {
            AutoOutcome::Found(_) => to.found += 1,
            AutoOutcome::Nothing => to.nothing += 1,
            AutoOutcome::Stopped => to.stopped += 1,
        }
    }
}

fn libs() -> &'static [Lib] {
    static LIBS: OnceLock<Vec<Lib>> = OnceLock::new();
    LIBS.get_or_init(|| NAMES.iter().map(|&n| run(n)).collect())
}

fn lib(name: &str) -> &'static Lib {
    libs().iter().find(|l| l.name == name).unwrap()
}

fn spread(name: &str, what: &str, mut v: Vec<usize>) -> [usize; 4] {
    v.sort_unstable();
    let at = |p: usize| v[(v.len() - 1) * p / 100];
    let out = [at(50), at(90), at(99), v[v.len() - 1]];
    println!(
        "{name} {what}: median {} p90 {} p99 {} max {}",
        out[0], out[1], out[2], out[3]
    );
    out
}

fn labels(lib: &Lib, keep: impl Fn(&Ended) -> bool) -> Vec<&str> {
    lib.entries
        .iter()
        .filter(|e| keep(&e.ended))
        .map(|e| e.label.as_str())
        .collect()
}

fn proofs(name: &str) -> usize {
    let path = format!("{}/{name}.proofs", dir());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.trim().parse().unwrap()
}

fn refused(lib: &Lib) -> Vec<(&str, Cap, usize)> {
    lib.entries
        .iter()
        .filter_map(|e| match e.ended {
            Ended::Refused(cap, step) => Some((e.label.as_str(), cap, step)),
            _ => None,
        })
        .collect()
}

fn unfinished(lib: &Lib) -> Vec<(&str, usize)> {
    lib.entries
        .iter()
        .filter_map(|e| match e.ended {
            Ended::Unknowns(n) => Some((e.label.as_str(), n)),
            _ => None,
        })
        .collect()
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn the_numbering_is_the_librarys() {
    for name in NAMES {
        let src = std::fs::read_to_string(format!("{}/{name}.mm", dir())).unwrap();
        let db = mm::parse(src.into_bytes()).unwrap();
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let cat = Catalog::new(&db, &grammar, 0);
        let bytes = std::fs::read(format!("{}/{name}.mclib", dir())).unwrap();
        let assertions = library::read(&bytes).unwrap();
        let expected = match name {
            "prop" => 779,
            "pred" => 1171,
            "ring" => 3326,
            other => panic!("no count for {other}"),
        };
        assert_eq!(assertions.len(), expected, "{name}");
        assert_eq!(cat.assertion_count(), assertions.len(), "{name}");
        for (n, a) in assertions.iter().enumerate() {
            let id = cat.assertion(n).unwrap();
            assert_eq!(db.stmt(id).label, a.label, "{name} {n}");
            assert_eq!(cat.number(id), Some(n), "{name} {n}");
        }
    }
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn every_theorems_log_opens_to_the_session_the_direct_path_gave_and_exports() {
    for (name, theorems, finished, closed) in [
        ("prop", 756, 756, (311, 0)),
        ("pred", 1127, 1127, (456, 0)),
        ("ring", 3051, 3037, (1060, 0)),
    ] {
        let l = lib(name);
        assert_eq!(l.failures, Vec::<String>::new(), "{name}");
        assert_eq!(l.skipped, 0, "{name}");
        assert_eq!(l.entries.len(), theorems, "{name}");
        assert_eq!(proofs(name), theorems, "{name}");
        assert_eq!(
            labels(l, |e| *e == Ended::Finished).len(),
            finished,
            "{name}"
        );
        assert_eq!(l.verified, finished, "{name}");
        let by_hypothesis: usize = l.entries.iter().map(|e| e.closed_by_hypothesis).sum();
        let otherwise: usize = l.entries.iter().map(|e| e.closed_otherwise).sum();
        assert_eq!((by_hypothesis, otherwise), closed, "{name}");
    }
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn the_caps_refuse_exactly_these_theorems() {
    assert_eq!(refused(lib("prop")), []);
    assert_eq!(refused(lib("pred")), []);
    assert_eq!(
        refused(lib("ring")),
        [
            ("oprabidw", Cap::Heap, 77),
            ("tfrlem1", Cap::Heap, 69),
            ("tfrlem11", Cap::Heap, 71),
            ("tz7.44-2", Cap::Heap, 77),
            ("00id", Cap::Heap, 73),
            ("mul02lem1", Cap::Heap, 71),
            ("addrid", Cap::Goals, 84),
            ("cnegex", Cap::Heap, 77),
            ("grprcan", Cap::Heap, 49),
            ("rnglz", Cap::Goals, 87),
            ("rglcom4d", Cap::Heap, 57),
            ("ringcom", Cap::Heap, 63),
        ]
    );
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn only_opabbii_and_relopabi_end_stuck_on_a_bare_unknown() {
    assert_eq!(
        labels(lib("prop"), |e| *e == Ended::Stuck),
        Vec::<&str>::new()
    );
    assert_eq!(
        labels(lib("pred"), |e| *e == Ended::Stuck),
        Vec::<&str>::new()
    );
    assert_eq!(
        labels(lib("ring"), |e| *e == Ended::Stuck),
        ["opabbii", "relopabi"]
    );
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn notnotri_closes_its_bare_unknown_with_a_hypothesis_and_finishes() {
    let src = std::fs::read_to_string(format!("{}/ring.mm", dir())).unwrap();
    let db = mm::parse(src.into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let cat = Catalog::new(&db, &grammar, 1);
    let mut bare = Vec::new();
    let driven = drive_with(&cat, db.find("notnotri").unwrap(), |t, goal| {
        bare.push(t.session().is_bare(goal));
    })
    .unwrap();
    assert_eq!(bare, [false, false, true]);
    assert_eq!(driven.end, End::Finished);
    let last = driven.trial.log().last().unwrap().step;
    assert_eq!(
        (last.goal, matches!(last.act, mcedit::Act::Close(_))),
        (1, true)
    );
}

const BACKED_UP: [&str; 13] = [
    "aev",
    "aev2",
    "uniprg",
    "unissb",
    "solin",
    "dmsnopg",
    "fo2nd",
    "tfrlem9a",
    "rdgseg",
    "domtr",
    "sbth",
    "peano5nni",
    "reldmsets",
];

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn the_finish_leaves_no_theorem_unfinished_and_stops_at_no_cap() {
    for name in NAMES {
        assert_eq!(unfinished(lib(name)), [], "{name}");
        assert_eq!(
            labels(lib(name), |e| *e == Ended::Rule),
            Vec::<&str>::new(),
            "{name}"
        );
        assert_eq!(
            labels(lib(name), |e| matches!(e, Ended::Search(_))),
            Vec::<&str>::new(),
            "{name}"
        );
    }
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn only_these_theorems_back_up_finish_and_pass_the_check_and_the_most_assigns_is_measured() {
    for (name, backed, worst) in [
        ("prop", &[][..], ("tru", 1)),
        ("pred", &BACKED_UP[..2], ("aev2", 63)),
        ("ring", &BACKED_UP[..], ("solin", 324)),
    ] {
        let l = lib(name);
        let backed_up: Vec<&str> = l
            .entries
            .iter()
            .filter(|e| e.finish.backups > 0)
            .map(|e| e.label.as_str())
            .collect();
        assert_eq!(backed_up, backed, "{name}");
        for label in backed {
            let e = l.entries.iter().find(|e| e.label == *label).unwrap();
            assert_eq!(
                (&e.ended, e.verified),
                (&Ended::Finished, true),
                "{name} {label}"
            );
        }
        let top = l.entries.iter().max_by_key(|e| e.finish.assigns).unwrap();
        println!(
            "{name}: most assigns {} by {}",
            top.finish.assigns, top.label
        );
        assert_eq!((top.label.as_str(), top.finish.assigns), worst, "{name}");
        assert!(top.finish.assigns < MAX_ASSIGNS, "{name}");
    }
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn the_proofs_that_need_a_compound_term_end_stuck_or_as_another_valid_proof() {
    use mcedit::oracle::replay_database;
    for name in NAMES {
        let src = std::fs::read_to_string(format!("{}/{name}.mm", dir())).unwrap();
        let strict = replay_database(&src, |_| true, |_, _| false, false).unwrap();
        let needing: Vec<&str> = strict.failures.iter().map(|f| f.0.as_str()).collect();
        let ends: Vec<(&str, &Ended)> = needing
            .iter()
            .map(|n| {
                (
                    *n,
                    &lib(name)
                        .entries
                        .iter()
                        .find(|e| e.label == *n)
                        .unwrap()
                        .ended,
                )
            })
            .collect();
        let expected: Vec<(&str, &Ended)> = match name {
            "ring" => vec![("opabbii", &Ended::Stuck), ("mpt0", &Ended::Finished)],
            _ => vec![],
        };
        assert_eq!(ends, expected, "{name}");
    }
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn goals_unknowns_and_heap_bytes_stay_under_the_caps() {
    for (name, goals, unknowns, heap, finished_heap) in [
        ("prop", 14, 33, 229, 229),
        ("pred", 50, 157, 939, 939),
        ("ring", 96, 244, 1399, 1390),
    ] {
        let l = lib(name);
        let g = spread(
            name,
            "goals",
            l.entries.iter().map(|e| e.counts.goals).collect(),
        );
        let u = spread(
            name,
            "unknowns",
            l.entries.iter().map(|e| e.counts.unknowns).collect(),
        );
        let h = spread(
            name,
            "heap",
            l.entries.iter().map(|e| e.counts.heap).collect(),
        );
        assert_eq!((g[3], u[3], h[3]), (goals, unknowns, heap), "{name}");
        spread(name, "steps", l.entries.iter().map(|e| e.steps).collect());
        let done: Vec<usize> = l
            .entries
            .iter()
            .filter(|e| e.ended == Ended::Finished)
            .map(|e| e.counts.heap)
            .collect();
        assert_eq!(
            spread(name, "heap of finished proofs", done)[3],
            finished_heap,
            "{name}"
        );
    }
}

#[test]
#[ignore = "needs the exported libraries; run through scripts/require-tests.sh"]
fn auto_finds_more_in_candidate_order_than_in_database_order() {
    let r = lib("ring");
    for (order, a) in [
        ("candidate", &r.candidate_order),
        ("database", &r.database_order),
    ] {
        println!(
            "auto, {order} order, on every goal with no unknown in ring: {} goals, found {}, nothing {}, stopped {}, {} attempts",
            a.goals, a.found, a.nothing, a.stopped, a.attempts
        );
    }
    let key = |a: &AutoStats| (a.goals, a.found, a.nothing, a.stopped, a.attempts);
    assert_eq!(key(&r.candidate_order), (7651, 2848, 101, 4702, 2718673));
    assert_eq!(key(&r.database_order), (7651, 835, 99, 6717, 3416810));
}
