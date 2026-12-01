//! What the proof screen costs on the reference OS at 6 MHz, ignored in the default run: every node of every
//! theorem the model shows in prop, pred and ring (one library, three stages), each open and each move timed from
//! the key to the end of the blit by calling the screen's own routines, as theorem_real.rs does for the theorem
//! screen. The calls are the shell's (the key, the enter, the idle calls, the draw and the blit, scr_patch stored
//! 0 before each); the frames are not put through the rig.

use crate::app::*;
use crate::list_real::RING;
use crate::proof_calls::Spent;
use crate::proof_cost_parts::{OpenParts, median_of, phase_name, print_parts, profile};
use crate::proof_rig::KIND_PROOF;
use crate::proof_view::{Costs, Env, Sizes, every_goal};
use crate::pw_rom::Ring;
use crate::theorem_real::{Rom, measure, timed_frame_split};
use crate::theorem_rig::lib_of;
use std::collections::BTreeMap;

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 3;
const ENTER: u8 = 5;
const CLEAR: u8 = 6;
const MOVE_BUDGET: u32 = 300_000;
const OPEN_BUDGET: u32 = 1_800_000;
/// 200 ms at 6 MHz.
const LINE: u64 = 1_200_000;

/// The median over the sample's 1,043 opens of what each part of an open cost, in T-states.
const PHASES: [(&str, u64); 11] = [
    ("pending draw", 47_439),
    ("pending blit", 73_787),
    ("FM", 8_018),
    ("WALK0", 66_233),
    ("FIND", 11_105),
    ("DROP", 8_229),
    ("BUILD", 222_322),
    ("NODES", 95_182),
    ("FIT", 66_632),
    ("settled draw", 143_257),
    ("settled blit", 73_787),
];

/// What one open cost and showed.
struct Open {
    total: u64,
    marked: bool,
    account: u16,
    theorem: usize,
    place: u32,
    goal: u16,
    parts: Vec<(&'static str, u32)>,
}

#[derive(Default)]
struct Meter {
    theorems: usize,
    nodes: usize,
    opens: Vec<Open>,
    moves: BTreeMap<String, Vec<u32>>,
    /// Per phase: the T-states of each idle call.
    calls: BTreeMap<u8, Vec<u32>>,
    pops: Vec<u32>,
    marks_drawn: usize,
    /// The same theorems' views as proof_view.rs's sequence costs them.
    views: BTreeMap<(usize, usize), Spent>,
}

fn read(rom: &mut Rom, name: &str, n: usize) -> Vec<u8> {
    let app = &mut rom.list.run.shell.app;
    let at = app.label(name);
    app.peek(at, n)
}

fn put(rom: &mut Rom, name: &str, bytes: &[u8]) {
    let app = &mut rom.list.run.shell.app;
    let at = app.label(name);
    app.poke(at, bytes);
}

fn frame_of(rom: &Rom) -> u16 {
    rom.stack + 48
}

fn pos(rom: &mut Rom) -> (u8, bool, u16) {
    let at = frame_of(rom);
    let f = rom.list.run.shell.app.peek(at, 16);
    (f[7], f[8] & 1 == 1, u16::from_le_bytes([f[9], f[10]]))
}

fn call(rom: &mut Rom, label: &str, a: u8) -> Done {
    put(rom, "scr_patch", &[0]);
    let hl = frame_of(rom);
    let app = &mut rom.list.run.shell.app;
    let at = app.label(label);
    measure(
        app,
        at,
        In {
            a,
            hl,
            ..In::default()
        },
    )
}

/// The idle calls of an open and the draws they ask for, until the view is settled.
fn settle(
    rom: &mut Rom,
    m: &mut Meter,
    mut total: u64,
    theorem: usize,
    mut parts: Vec<(&'static str, u32)>,
) {
    let mut marked = false;
    for _ in 0..2_000 {
        let phase = read(rom, "PS_PHASE", 1)[0];
        let d = call(rom, "proof_idle", 0);
        total += u64::from(d.tstates);
        m.calls.entry(phase).or_default().push(d.tstates);
        parts.push((phase_name(phase), d.tstates));
        let (action, more) = (d.status(), d.regs.af & 1 == 1);
        if action == 1 {
            let patch = read(rom, "scr_patch", 1)[0];
            let (both, draw, blit) = timed_frame_split(&mut rom.list.run.shell.app);
            total += u64::from(both);
            let (dn, bn) = if patch == 2 {
                ("mark draw", "mark blit")
            } else {
                ("settled draw", "settled blit")
            };
            parts.push((dn, draw));
            parts.push((bn, blit));
            if patch == 2 {
                assert!(!marked, "the mark is drawn once");
                marked = true;
                m.marks_drawn += 1;
            } else {
                assert_eq!(patch, 0);
            }
        }
        if !more {
            assert_eq!(action, 1, "an open ends in a redraw");
            assert_eq!(read(rom, "PS_PHASE", 1)[0], 0, "settled");
            let f = rom.list.run.shell.app.peek(frame_of(rom), 16);
            let place = u32::from(f[4]) | u32::from(f[5]) << 8 | u32::from(f[6]) << 16;
            let account = u16::from_le_bytes(read(rom, "PS_COST", 2).try_into().unwrap());
            m.opens.push(Open {
                total,
                marked,
                account,
                theorem,
                place,
                goal: u16::from(read(rom, "PS_GOAL", 1)[0]),
                parts,
            });
            return;
        }
    }
    panic!("the open never settled");
}

/// The frame written for the root of `theorem`, entered and drawn pending, and its open.
fn open_root(rom: &mut Rom, m: &mut Meter, theorem: usize) {
    let stage = rom.frame()[1];
    let n = (theorem as u16).to_le_bytes();
    let mut frame = [0u8; 16];
    frame[..4].copy_from_slice(&[KIND_PROOF, stage, n[0], n[1]]);
    let app = &mut rom.list.run.shell.app;
    app.poke(rom.stack + 48, &frame);
    app.poke(rom.count, &[4]);
    app.poke(rom.tag, &[0, 0]);
    let entered = call(rom, "proof_enter", 0);
    let (pending, draw, blit) = timed_frame_split(&mut rom.list.run.shell.app);
    let parts = vec![
        ("key or enter", entered.tstates),
        ("pending draw", draw),
        ("pending blit", blit),
    ];
    settle(
        rom,
        m,
        u64::from(entered.tstates) + u64::from(pending),
        theorem,
        parts,
    );
}

/// A key on the settled view that opens another: the key, the pending frame, the idle calls.
fn open_by(rom: &mut Rom, m: &mut Meter, key: u8, theorem: usize) {
    let d = call(rom, "proof_key", key);
    assert_eq!(d.status(), 1, "the key redraws");
    let (pending, draw, blit) = timed_frame_split(&mut rom.list.run.shell.app);
    let parts = vec![
        ("key or enter", d.tstates),
        ("pending draw", draw),
        ("pending blit", blit),
    ];
    settle(
        rom,
        m,
        u64::from(d.tstates) + u64::from(pending),
        theorem,
        parts,
    );
}

fn case_of(was: (u8, bool, u16), now: (u8, bool, u16)) -> String {
    let who = |on: bool| if on { "goal" } else { "sub" };
    let delta = i32::from(now.2) - i32::from(was.2);
    if delta != 0 {
        return format!("{}>{} scroll {delta:+}", who(was.1), who(now.1));
    }
    match (was.1, now.1, now.2 == 0) {
        (false, false, _) => "sub>sub".into(),
        (false, true, true) => "sub>goal, marker set".into(),
        (false, true, false) => "sub>goal, no marker".into(),
        (true, false, true) => "goal>sub, marker cleared".into(),
        (true, false, false) => "goal>sub, no marker".into(),
        _ => panic!("a move that changes nothing"),
    }
}

/// UP and DOWN until neither moves, each move timed with its frame.
fn moves(rom: &mut Rom, m: &mut Meter) {
    for key in [DOWN, UP, DOWN] {
        loop {
            let was = pos(rom);
            let d = call(rom, "proof_key", key);
            if d.status() != 1 {
                assert_eq!(was, pos(rom), "a key that stays changes nothing");
                break;
            }
            let frame = timed_frame_split(&mut rom.list.run.shell.app).0;
            let now = pos(rom);
            m.moves
                .entry(case_of(was, now))
                .or_default()
                .push(d.tstates + frame);
        }
    }
}

/// The settled node and every node below it.
fn visit(rom: &mut Rom, m: &mut Meter, theorem: usize) {
    m.nodes += 1;
    moves(rom, m);
    let n = usize::from(read(rom, "PS_N", 1)[0]);
    for k in 0..n {
        let at = frame_of(rom);
        let frame = rom.list.run.shell.app.peek(at, 16);
        let mut f = frame.clone();
        f[7] = k as u8;
        f[8] &= !1;
        rom.list.run.shell.app.poke(at, &f);
        open_by(rom, m, ENTER, theorem);
        visit(rom, m, theorem);
        open_by(rom, m, LEFT, theorem);
    }
}

fn percentile(sorted: &[u64], per: usize) -> u64 {
    sorted[(sorted.len() - 1) * per / 100]
}

fn report(m: &Meter) {
    println!(
        "theorems {}, nodes {}, opens {}, moves {}, pops {}",
        m.theorems,
        m.nodes,
        m.opens.len(),
        m.moves.values().map(Vec::len).sum::<usize>(),
        m.pops.len()
    );
    let parts: Vec<OpenParts> = m
        .opens
        .iter()
        .map(|o| (o.theorem, o.goal, o.parts.as_slice()))
        .collect();
    print_parts(&parts, &m.views);
    let mut all: Vec<u64> = m.opens.iter().map(|o| o.total).collect();
    all.sort_unstable();
    let worst = m.opens.iter().max_by_key(|o| o.total).unwrap();
    let slow = all.iter().filter(|&&t| t > u64::from(OPEN_BUDGET)).count();
    println!(
        "opens, key to settled frame: median {}, p90 {}, p99 {}, worst {} (theorem {} place {}), over {OPEN_BUDGET} {slow}, with the mark {}",
        percentile(&all, 50),
        percentile(&all, 90),
        percentile(&all, 99),
        worst.total,
        worst.theorem,
        worst.place + 1,
        m.opens.iter().filter(|o| o.marked).count()
    );
    let missed = m
        .opens
        .iter()
        .filter(|o| o.total > LINE && !o.marked)
        .count();
    let false_alarm = m
        .opens
        .iter()
        .filter(|o| o.total <= LINE && o.marked)
        .count();
    println!("over {LINE} with no mark {missed}, under it with the mark {false_alarm}");
    let line_account = u16::try_from(LINE / 256).unwrap();
    println!(
        "accounts over the line without the mark {}",
        m.opens
            .iter()
            .filter(|o| o.account > line_account && !o.marked)
            .count()
    );
    for (case, v) in &m.moves {
        let mut v: Vec<u64> = v.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        println!(
            "move {case}: {} median {}, p99 {}, worst {}, over {MOVE_BUDGET} {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 99),
            v[v.len() - 1],
            v.iter().filter(|&&x| x > u64::from(MOVE_BUDGET)).count()
        );
    }
    for (phase, v) in &m.calls {
        let mut v: Vec<u64> = v.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        let mean = v.iter().sum::<u64>() / v.len() as u64;
        println!(
            "phase {phase}: {} calls, mean {mean}, median {}, p99 {}, worst {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 99),
            v[v.len() - 1]
        );
    }
    if !m.pops.is_empty() {
        let mut v: Vec<u64> = m.pops.iter().map(|&x| u64::from(x)).collect();
        v.sort_unstable();
        println!(
            "pop to the theorem screen's frame: {} median {}, p99 {}, worst {}",
            v.len(),
            percentile(&v, 50),
            percentile(&v, 99),
            v[v.len() - 1]
        );
    }
}

/// The theorems of the ring library the model shows, every `step`th from `start`.
fn theorems(rom: &Rom, start: usize, step: usize) -> Vec<usize> {
    let bytes = rom.list.built.library.clone().unwrap();
    let ring = Ring::of(&bytes);
    let lib = lib_of(rom.list.built);
    ring.theorems
        .iter()
        .copied()
        .filter(|&n| lib.goals(n).is_ok())
        .enumerate()
        .filter(|(i, _)| i % step == start)
        .map(|(_, n)| n)
        .collect()
}

fn walk(start: usize, step: usize) -> Meter {
    let mut rom = Rom::open(RING);
    let mut m = Meter::default();
    let list = theorems(&rom, start, step);
    {
        let mut other = Rom::open(RING);
        let bytes = other.list.built.library.clone().unwrap();
        let env = Env::new(&bytes);
        let (mut sizes, mut costs) = (Sizes::new(), Costs::default());
        for &n in &list {
            every_goal(
                &mut other.list.run.shell.app,
                &env,
                n..n + 1,
                &mut sizes,
                &mut costs,
            );
        }
        for (n, g, s) in costs.spent {
            m.views.insert((n, g), s);
        }
    }
    for n in list {
        rom.open_at(n);
        open_root(&mut rom, &mut m, n);
        m.theorems += 1;
        visit(&mut rom, &mut m, n);
        let d = call(&mut rom, "proof_key", CLEAR);
        assert_eq!(d.status(), 3, "CLEAR pops");
        let at = rom.stack + 32;
        let app = &mut rom.list.run.shell.app;
        app.poke(rom.count, &[3]);
        app.poke(rom.tag, &[0, 0]);
        let enter = app.label("theorem_enter");
        let entered = measure(
            app,
            enter,
            In {
                hl: at,
                ..In::default()
            },
        );
        assert_eq!(entered.status(), 0);
        let frame = timed_frame_split(app).0;
        m.pops.push(d.tstates + entered.tstates + frame);
    }
    m
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_a_sample_of_theorems_costs_this_much() {
    let m = walk(0, 37);
    report(&m);
    assert_eq!(
        (m.theorems, m.nodes, m.opens.len(), m.pops.len()),
        (83, 563, 1043, 83)
    );
    let counts: Vec<(&str, usize)> = m.moves.iter().map(|(k, v)| (k.as_str(), v.len())).collect();
    assert_eq!(
        counts,
        [
            ("goal>goal scroll -1", 6),
            ("goal>sub, marker cleared", 296),
            ("sub>goal, marker set", 291),
            ("sub>goal, no marker", 5),
            ("sub>sub", 540),
            ("sub>sub scroll +1", 12),
        ]
    );
    for (case, v) in &m.moves {
        let worst = u64::from(*v.iter().max().unwrap());
        let least = u64::from(*v.iter().min().unwrap());
        assert!(worst < u64::from(MOVE_BUDGET), "{case}: {worst}");
        assert!(least > 15_000, "{case}: a draw of nothing is under {least}");
    }
    let parts: Vec<OpenParts> = m
        .opens
        .iter()
        .map(|o| (o.theorem, o.goal, o.parts.as_slice()))
        .collect();
    for (label, want) in PHASES {
        let got = median_of(&parts, label);
        assert!(
            got.abs_diff(want) <= want / 50,
            "{label}: median {got} against {want} within 2 percent"
        );
    }
    let marked = m.opens.iter().filter(|o| o.marked).count();
    assert!(
        (380..=410).contains(&marked),
        "{marked} opens show the mark"
    );
    let line = u16::try_from(LINE / 256).unwrap();
    assert!(m.opens.iter().all(|o| o.marked || o.account <= line));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_the_theorems_0_of_3_cost_this_much() {
    report(&walk(0, 3));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_the_theorems_1_of_3_cost_this_much() {
    report(&walk(1, 3));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_every_open_and_move_of_the_theorems_2_of_3_cost_this_much() {
    report(&walk(2, 3));
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn on_the_reference_os_the_pending_and_the_settled_draw_and_the_scan_for_the_turnstile_cost_this_much()
 {
    let mut rom = Rom::open(RING);
    let mut m = Meter::default();
    let list = theorems(&rom, 0, 37);
    let n = list[list.len() / 2];
    rom.open_at(n);
    let stage = rom.frame()[1];
    let k = (n as u16).to_le_bytes();
    let mut frame = [0u8; 16];
    frame[..4].copy_from_slice(&[KIND_PROOF, stage, k[0], k[1]]);
    let app = &mut rom.list.run.shell.app;
    app.poke(rom.stack + 48, &frame);
    app.poke(rom.count, &[4]);
    app.poke(rom.tag, &[0, 0]);
    call(&mut rom, "proof_enter", 0);
    let tc = call(&mut rom, "proof_tc", 0).tstates;
    println!("proof_tc alone: {tc}");
    let at = rom.list.run.shell.app.label("scr_draw");
    for what in ["the pending frame's draw", "the settled frame's draw"] {
        if what.contains("settled") {
            settle(&mut rom, &mut m, 0, n, Vec::new());
        }
        put(&mut rom, "scr_patch", &[0]);
        if what.contains("settled") {
            for label in ["app_error_open", "scr_idle"] {
                let t = call(&mut rom, label, 0).tstates;
                println!("the shell's {label} at rest: {t}");
            }
            put(&mut rom, "scr_patch", &[0]);
        }
        let app = &mut rom.list.run.shell.app;
        println!("{what}:");
        for (path, t, calls) in profile(app, at, In::default(), 2).iter().take(14) {
            println!("  {path}: {t} T-states, {calls} calls");
        }
    }
}
