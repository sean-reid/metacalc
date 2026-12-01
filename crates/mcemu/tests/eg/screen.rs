use crate::library::shipped;
use crate::mirror::Mirror;
use crate::oracle::Both;
use crate::rig::*;
use crate::start::SRC;
use crate::support::*;
use mcedit::oracle::drive;
use mcedit::{Catalog, TermId};
use mcpack::mm::{self, Database, Grammar};

/// What a sweep of eg_unbound and eg_hyp saw.
#[derive(Debug, Default, PartialEq, Eq)]
struct Tally {
    theorems: usize,
    /// Calls of eg_unbound that answered 0, and that answered more.
    none: usize,
    some: usize,
    /// Hypotheses read back, and the theorems that have none.
    hyps: usize,
    bare: usize,
    /// The most hypotheses one theorem has.
    most: usize,
}

/// A theorem with no hypothesis, so that the count of hypotheses is 0 somewhere.
const BARE_SRC: &str = "
tz $p |- ( ps -> ( ps -> ps ) ) $= wps wps ax-k $.
";

/// Calls `f` and expects the workspace and the fixed block's base word as they were.
fn writes_nothing<R>(eg: &mut Eg, ctx: &str, f: impl FnOnce(&mut Eg) -> R) -> R {
    let (ws, base) = (eg.workspace(), eg.rig.peek(k("EG_BASE") as u16, 2));
    let out = f(eg);
    assert!(eg.workspace() == ws, "{ctx}: the entry wrote the workspace");
    assert_eq!(eg.rig.peek(k("EG_BASE") as u16, 2), base, "{ctx}: EG_BASE");
    out
}

fn model_hyps(both: &Both) -> Vec<Vec<u8>> {
    let session = both.trial.session();
    session
        .hypotheses()
        .iter()
        .map(|&(_, term): &(_, TermId)| {
            let mut out = Vec::new();
            both.mirror.resolved(session.store(), term, &mut out);
            out
        })
        .collect()
}

/// eg_unbound and eg_hyp against the model's store and hypotheses, in the state `both` is in.
/// `start` holds the hypotheses' resolved bytes and offsets as the session began with them.
fn check(both: &mut Both, ctx: &str, start: &[(Vec<u8>, u16)], tally: &mut Tally) {
    let want = both.trial.session().store().unbound().count();
    let (status, out) = writes_nothing(&mut both.eg, ctx, |eg| eg.unbound());
    assert_eq!(status, OK, "{ctx}");
    assert_eq!(usize::from(out.bc >> 8), want, "{ctx}: unbound unknowns");
    if want == 0 {
        tally.none += 1;
    } else {
        tally.some += 1;
    }
    let hyps = model_hyps(both);
    assert_eq!(hyps.len(), start.len(), "{ctx}: the count of hypotheses");
    for (i, want) in hyps.iter().enumerate() {
        let (status, out) = writes_nothing(&mut both.eg, ctx, |eg| eg.hyp(i as u8));
        assert_eq!(status, OK, "{ctx}: hypothesis {i}");
        assert_eq!(usize::from(out.bc >> 8), hyps.len(), "{ctx}: B at {i}");
        let (done, term) = both.eg.resolve(usize::from(out.hl), TERM_MAX);
        assert_eq!((done, &term), (OK, want), "{ctx}: hypothesis {i}'s term");
        assert_eq!(
            (&term, out.hl),
            (&start[i].0, start[i].1),
            "{ctx}: hypothesis {i} moved or changed"
        );
        tally.hyps += 1;
    }
    for index in [hyps.len(), hyps.len() + 1, 0x80, 0xFF] {
        let index = index.min(0xFF) as u8;
        let (status, out) = writes_nothing(&mut both.eg, ctx, |eg| eg.hyp(index));
        assert_eq!(status, NO_HYP, "{ctx}: index {index}");
        assert_eq!(
            usize::from(out.bc >> 8),
            hyps.len(),
            "{ctx}: B past the count"
        );
    }
}

/// The hypotheses of the session just started: resolved bytes and offsets.
fn start_hyps(both: &mut Both) -> Vec<(Vec<u8>, u16)> {
    let want = model_hyps(both);
    let mut out = Vec::new();
    for (i, bytes) in want.iter().enumerate() {
        let (status, regs) = both.eg.hyp(i as u8);
        assert_eq!(status, OK);
        out.push((bytes.clone(), regs.hl));
    }
    out
}

/// Every theorem of `labels`, started and driven by its own proof with the finish off, both entries
/// checked after the start and after every step.
fn sweep(db: &Database, library: &[u8], labels: &[String], bases: &[u16]) -> Tally {
    let grammar = Grammar::new(db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(db, &grammar, crc(library));
    let mirror = Mirror::new(db, catalog.clone(), library);
    let mut tally = Tally::default();
    let mut machine = Some(Eg::new(library, bases[0]));
    for (n, label) in labels.iter().enumerate() {
        let driven = drive(&catalog, db.find(label).unwrap()).unwrap();
        let mut eg = machine.take().unwrap();
        let to = bases[n % bases.len()];
        if eg.base != to {
            eg.move_to(to);
        }
        let mut both = Both::start_in(eg, &mirror, label).unwrap();
        both.quiet = true;
        let start = start_hyps(&mut both);
        tally.most = tally.most.max(start.len());
        if start.is_empty() {
            tally.bare += 1;
        }
        check(&mut both, &format!("{label} start"), &start, &mut tally);
        for (i, logged) in driven.trial.log().iter().enumerate() {
            let (status, error) = both.step(logged.step.goal, logged.step.act);
            assert_eq!((status, error), (OK, None), "{label} step {i}");
            check(&mut both, &format!("{label} step {i}"), &start, &mut tally);
        }
        tally.theorems += 1;
        machine = Some(both.eg);
    }
    tally
}

#[test]
fn the_unbound_count_and_the_hypotheses_equal_the_models_on_the_fixtures() {
    let src = format!("{SRC}{BARE_SRC}");
    let db = parse(&src);
    let library = pack_all(&db);
    let labels: Vec<String> = ["a1i", "t1", "bk", "tz"].map(String::from).to_vec();
    let tally = sweep(&db, &library, &labels, &[WS_ABOVE, WS_BELOW, WS_ACROSS]);
    println!("fixtures: {tally:?}");
    assert_eq!(
        tally,
        Tally {
            theorems: 4,
            none: 10,
            some: 4,
            hyps: 16,
            bare: 1,
            most: 2
        }
    );
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn the_unbound_count_and_the_hypotheses_equal_the_models_over_a_sample_of_the_libraries() {
    let mut seen = Vec::new();
    for (name, every, base) in [
        ("prop", 5, WS_BELOW),
        ("pred", 13, WS_ACROSS),
        ("ring", 29, WS_ABOVE),
    ] {
        let (src, bytes) = shipped(name);
        let db = mm::parse(src.into_bytes()).unwrap();
        let labels: Vec<String> = db
            .theorems()
            .enumerate()
            .filter(|(i, _)| i % every == 0)
            .map(|(_, t)| db.stmt(t).label.clone())
            .collect();
        let tally = sweep(&db, &bytes, &labels, &[base]);
        println!("{name}: {tally:?}");
        seen.push(tally);
    }
    let sample = |theorems, none, some, hyps, bare, most| Tally {
        theorems,
        none,
        some,
        hyps,
        bare,
        most,
    };
    assert_eq!(
        seen,
        [
            sample(152, 506, 150, 952, 32, 5),
            sample(87, 283, 135, 489, 28, 4),
            sample(106, 335, 379, 723, 49, 5),
        ]
    );
}

/// A session on `a1i` with the unknown table set by hand: `count` unknowns made, every binding
/// word of the table `fill`, then each of `words` placed at its index.
fn table(count: u8, fill: u16, words: &[(usize, u16)]) -> Eg {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog, &library);
    let mut eg = Eg::new(&library, WS_ABOVE);
    assert_eq!(eg.start(mirror.number("a1i")), OK);
    let at = eg.base + k("EG_UNK") as u16;
    let mut bytes: Vec<u8> = (0..255)
        .flat_map(|_| [fill as u8, (fill >> 8) as u8, 7])
        .collect();
    for &(i, word) in words {
        bytes[3 * i..3 * i + 2].copy_from_slice(&word.to_le_bytes());
    }
    eg.rig.poke(at, &bytes);
    eg.rig.poke(eg.base + k("V_NUNK") as u16, &[count]);
    eg
}

/// Unknowns made, the fill of every binding word, the words placed over it, the answer.
type Case = (u8, u16, Vec<(usize, u16)>, u8);

/// The count is the number of zero binding words among the first V_NUNK entries: both bytes of a
/// word are read, entries past the count are not, and 255 entries count to 255.
#[test]
fn the_unbound_count_reads_both_bytes_of_the_first_nunk_entries_and_no_more() {
    let cases: [Case; 10] = [
        (0, 0, vec![], 0),
        (1, 0, vec![], 1),
        (1, 0xFFFF, vec![], 0),
        (255, 0, vec![], 255),
        (255, 0xFFFF, vec![], 0),
        (255, 0xFFFF, vec![(0, 0)], 1),
        (255, 0xFFFF, vec![(254, 0)], 1),
        (255, 0, vec![(3, 0x0100), (4, 0x0005), (200, 1)], 252),
        (254, 0, vec![], 254),
        (7, 0xFFFF, vec![(6, 0), (7, 0), (254, 0)], 1),
    ];
    for (n, (count, fill, words, want)) in cases.into_iter().enumerate() {
        let mut eg = table(count, fill, &words);
        let (status, out) = writes_nothing(&mut eg, &format!("case {n}"), |eg| eg.unbound());
        assert_eq!(status, OK, "case {n}");
        assert_eq!(out.bc >> 8, u16::from(want), "case {n}: {count} made");
    }
}

#[test]
fn both_entries_answer_no_session_when_there_is_none() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let mut eg = Eg::new(&library, WS_BELOW);
    eg.rig.poke(eg.base, &vec![0; k("EG_SIZE")]);
    assert_eq!(eg.unbound().0, NO_SESSION);
    assert_eq!(eg.hyp(0).0, NO_SESSION);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog, &library);
    assert_eq!(eg.start(mirror.number("a1i")), OK);
    assert_eq!((eg.unbound().0, eg.hyp(0).0), (OK, OK));
    for state in [0xA4, 0xA6, 0, 0xFF] {
        eg.rig.poke(eg.base + k("V_STATE") as u16, &[state]);
        assert_eq!(eg.unbound().0, NO_SESSION, "state {state:02X}");
        assert_eq!(eg.hyp(0).0, NO_SESSION, "state {state:02X}");
    }
}

/// A theorem with 32 hypotheses, the most the engine takes, each of a different size, so that an
/// index that reads the wrong word gives the wrong bytes.
#[test]
fn the_thirty_second_hypothesis_is_read_and_the_thirty_third_index_is_refused() {
    let hyps: String = (0..32)
        .map(|i| {
            let open = "( ph -> ".repeat(i);
            format!("h{i} $e |- {open}ph{} $. ", " )".repeat(i))
        })
        .collect();
    let src = format!("{SRC}${{ {hyps} many $p |- ph $= h0 $. $}}");
    let db = parse(&src);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, crc(&library));
    let mirror = Mirror::new(&db, catalog, &library);
    let mut both = Both::start(&library, WS_ACROSS, &mirror, "many").unwrap();
    let start = start_hyps(&mut both);
    assert_eq!(start.len(), 32);
    let sizes: Vec<usize> = start.iter().map(|h| h.0.len()).collect();
    assert_eq!(sizes, (0..32).map(|i| 2 * i + 1).collect::<Vec<_>>());
    let mut tally = Tally::default();
    check(&mut both, "many", &start, &mut tally);
    assert_eq!((tally.hyps, tally.none), (32, 1));
    let (status, out) = both.eg.hyp(32);
    assert_eq!((status, out.bc >> 8), (NO_HYP, 32));
    assert_eq!(both.eg.hyp(31).0, OK);
}

fn within(measured: u32, expected: u32) {
    let (low, high) = (expected * 98 / 100, expected * 102 / 100);
    assert!(
        (low..=high).contains(&measured),
        "{measured} against {expected}"
    );
}

/// The cost of each entry in T-states, less the driver's own call and return, printed on every
/// run: eg_unbound over none made, 255 unbound and 255 bound, and eg_hyp on the first hypothesis
/// and past the count.
#[test]
fn the_cost_of_the_two_entries() {
    let mut eg = table(0, 0, &[]);
    let regs = eg.regs(0, 0);
    let nop = eg.call("CALL_NOP", regs).tstates;
    let mut costs = Vec::new();
    for (count, fill) in [(0u8, 0u16), (255, 0), (255, 0xFFFF)] {
        let mut eg = table(count, fill, &[]);
        costs.push(eg.unbound().1.tstates - nop);
    }
    println!(
        "eg_unbound T-states, driver {nop} left out: none made {}, 255 unbound {}, 255 bound {}",
        costs[0], costs[1], costs[2]
    );
    let mut eg = table(0, 0, &[]);
    let hyps = [eg.hyp(0).1.tstates - nop, eg.hyp(1).1.tstates - nop];
    println!(
        "eg_hyp T-states: index 0 {}, past the count {}",
        hyps[0], hyps[1]
    );
    within(costs[0], COST_NONE);
    within(costs[1], COST_UNBOUND);
    within(costs[2], COST_BOUND);
    within(hyps[0], COST_HYP);
    within(hyps[1], COST_PAST);
    assert!(costs[1] > 100 * costs[0] && costs[2] > 100 * costs[0]);
}

const COST_NONE: u32 = 158;
const COST_UNBOUND: u32 = 17_498;
const COST_BOUND: u32 = 17_498;
const COST_HYP: u32 = 207;
const COST_PAST: u32 = 102;
