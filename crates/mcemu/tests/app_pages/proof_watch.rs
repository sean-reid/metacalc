//! What each routine of the proof screen writes: a watch over RAM from 8000h armed from the entry of the
//! routine to its return, the writes sorted into the build's regions, the screen's variables by name and the
//! bytes of the frames.

use crate::checkrig::WAIT;
use crate::proof_depth::{close_fm, held};
use crate::proof_rig::*;
use crate::proof_states::with_subgoals;
use crate::sections_watch::{REGIONS, region_size};
use crate::shellrig::*;
use std::collections::{BTreeMap, BTreeSet};

const SCREEN: &str = include_str!("../../../../app/src/screen_proof.inc");

/// What a routine wrote.
#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Wrote {
    pub regions: BTreeSet<String>,
    pub vars: BTreeSet<String>,
    /// (frame from the bottom of SCR_STACK, byte).
    pub frames: BTreeSet<(usize, usize)>,
    pub other: BTreeSet<u16>,
    pub action: u8,
}

/// The names of APP_TEXT's variables in the screen's header, by address.
fn variables(p: &mut Prover) -> Vec<(u16, String)> {
    let app = &p.w.list.run.shell.app;
    let mut v: Vec<(u16, String)> = SCREEN
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|n| n.starts_with("PVW_"))
        .filter(|n| !["PVW_WALK_BUDGET", "PVW_GOAL_BUDGET", "PVW_FM_LIMIT"].contains(n))
        .filter(|n| n.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
        .filter(|n| {
            !n.starts_with("PVW_ST_")
                && !n.starts_with("PVW_C_")
                && ![
                    "PVW_WIDTH",
                    "PVW_GUTTER",
                    "PVW_TEXT",
                    "PVW_WINDOW",
                    "PVW_MODE",
                    "PVW_FOLD",
                    "PVW_UNIT",
                    "PVW_BUSY_LINE",
                    "PVW_START",
                ]
                .contains(n)
        })
        .map(|n| (app.label(n), n.to_string()))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Watches the routine at `label` from its entry, which the machine runs to, to its return.
pub fn wrote(p: &mut Prover, label: &str) -> Wrote {
    let names = variables(p);
    let run = &mut p.w.list.run;
    let at = run.shell.app.label(label);
    run.run_to_addr(label, at, WAIT);
    let sp = run.m().regs().sp;
    let b = run.m().read_ram(sp, 2);
    let ret = u16::from_le_bytes([b[0], b[1]]);
    let back = if label == "proof_key" {
        run.shell.app.label("scr_key") + ENTRY_LEN
    } else {
        ret
    };
    let app = &run.shell.app;
    let mut regions: Vec<(&str, u16, u16)> = REGIONS
        .iter()
        .map(|&r| (r, app.label(r), region_size(app, r)))
        .collect();
    let low = app.label("KERNEL_RAM_LOW");
    regions.push(("KERNEL_RAM_LOW", low, app.label("KERNEL_RAM_LOW_END") - low));
    regions.push(("FM_RAM", app.label("FM_RAM"), app.label("FM_RAM_SIZE")));
    let (stack, text) = (app.label("SCR_STACK"), app.label("APP_TEXT"));
    let statics: Vec<(std::ops::Range<u16>, &str)> = [
        ("PVW_TCCRC", 4),
        ("PVW_TCOK", 1),
        ("PVW_TC", 1),
        ("PVW_TOK", 2),
        ("PVW_GTOK", 1),
    ]
    .iter()
    .map(|&(n, size)| (app.label(n)..app.label(n) + size, n))
    .collect();
    run.m().take_writes();
    run.m().watch_writes(0x8000, 0x8000);
    if back >= 0x8000 {
        let mut steps = 0u32;
        while run.m().regs().pc != back || run.m().regs().sp != sp + 2 {
            run.m().resume(1);
            steps += 1;
            assert!(steps < 50_000_000, "{label} never returned");
        }
    } else {
        run.run_to_addr(label, back, WAIT);
    }
    let action = (run.m().regs().af >> 8) as u8;
    let writes = run.m().take_writes();
    run.m().unwatch_writes();
    let mut out = Wrote {
        action,
        ..Wrote::default()
    };
    for w in writes {
        let a = w.addr;
        if (sp.wrapping_sub(512)..sp).contains(&a) || w.pc < 0x4000 {
            continue;
        }
        let Some(&(name, base, _)) = regions.iter().find(|&&(_, b, s)| (b..b + s).contains(&a))
        else {
            out.other.insert(a);
            continue;
        };
        out.regions.insert(name.to_string());
        if name == "APP_TEXT" {
            let n = names
                .iter()
                .rev()
                .find(|(at, _)| *at <= a)
                .filter(|(_, n)| n != "PVW_VARS_END")
                .map_or_else(|| format!("APP_TEXT+{}", a - text), |(_, n)| n.clone());
            out.vars.insert(n);
        }
        if name == "SCR_VARS"
            && let Some((_, n)) = statics.iter().find(|(r, _)| r.contains(&a))
        {
            out.vars.insert(n.to_string());
        }
        if name == "SCR_STACK" {
            out.frames
                .insert((usize::from(a - stack) / 16, usize::from(a - base) % 16));
        }
    }
    assert!(
        out.other.is_empty(),
        "{label} wrote outside every region: {:x?}",
        out.other
    );
    out
}

/// What the idle calls of an open wrote, the union over the calls of each phase.
pub fn open_writes(p: &mut Prover) -> BTreeMap<u8, Wrote> {
    let mut found: BTreeMap<u8, Wrote> = BTreeMap::new();
    for _ in 0..200 {
        let phase = p.w.list.run.byte("PVW_PHASE");
        p.w.list.run.shell.at_rest();
        p.w.list.run.shell.app.poke(GATE_COUNT, &[1]);
        let w = wrote(p, "proof_idle");
        let e = found.entry(phase).or_default();
        e.regions.extend(w.regions);
        e.vars.extend(w.vars);
        e.frames.extend(w.frames);
        if phase == 9 {
            return found;
        }
        p.w.list.run.run(1_000);
    }
    panic!("the open never settled");
}

pub fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// The bytes of the one frame of SCR_STACK that was written; the frame is the top one.
pub fn frame_bytes(w: &Wrote, depth: usize) -> BTreeSet<usize> {
    assert!(
        w.frames.iter().all(|f| f.0 == depth - 1),
        "only the top frame is written"
    );
    w.frames.iter().map(|f| f.1).collect()
}

/// A phase, the regions and variables its calls write and the frame bytes.
type Phase = (
    u8,
    &'static [&'static str],
    &'static [&'static str],
    &'static [usize],
);

const WRITTEN: [Phase; 9] = [
    (
        1,
        &["APP_TEXT", "FAR_VARS", "FM_RAM", "KERNEL_RAM_LOW"],
        &["PVW_COST", "PVW_FRAME", "PVW_PHASE"],
        &[],
    ),
    (
        2,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "FM_SCRATCH",
            "KERNEL_RAM_LOW",
            "LIB_STATE",
        ],
        &["PVW_COST", "PVW_FRAME", "PVW_PHASE"],
        &[],
    ),
    (
        3,
        &[
            "APP_CRC",
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "FM_SCRATCH",
            "KERNEL_RAM_LOW",
            "LIB_STATE",
            "SCR_VARS",
        ],
        &[
            "PVW_COST",
            "PVW_FRAME",
            "PVW_PHASE",
            "PVW_TC",
            "PVW_TCCRC",
            "PVW_TCOK",
            "PVW_TEMP",
            "PVW_TOTAL",
        ],
        &[],
    ),
    (
        4,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "FM_SCRATCH",
            "KERNEL_RAM_LOW",
            "LIB_STATE",
        ],
        &["PVW_COST", "PVW_FRAME", "PVW_PHASE", "PVW_TOTAL"],
        &[],
    ),
    (
        5,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_SCRATCH",
            "KERNEL_RAM_LOW",
            "LIB_STATE",
            "SCR_STACK",
        ],
        &[
            "PVW_BY",
            "PVW_COST",
            "PVW_FRAME",
            "PVW_GOAL",
            "PVW_INDENT",
            "PVW_N",
            "PVW_PHASE",
            "PVW_PLACES",
            "PVW_SUBS",
        ],
        &[11, 12, 13, 14],
    ),
    (
        6,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "KERNEL_RAM_LOW",
            "SCR_VARS",
        ],
        &[
            "PVW_COST",
            "PVW_FLAGS",
            "PVW_FRAME",
            "PVW_I",
            "PVW_INSTORE",
            "PVW_PHASE",
            "PVW_STORED",
            "PVW_TOK",
        ],
        &[],
    ),
    (
        7,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "FM_SCRATCH",
            "KERNEL_RAM_LOW",
            "LIB_STATE",
            "SCR_VARS",
        ],
        &[
            "PVW_COST",
            "PVW_FLAGS",
            "PVW_FRAME",
            "PVW_GTOK",
            "PVW_I",
            "PVW_PHASE",
            "PVW_STORED",
            "PVW_SUBS",
            "PVW_TAKEN",
            "PVW_TOK",
        ],
        &[],
    ),
    (
        8,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "FM_SCRATCH",
            "KERNEL_RAM_LOW",
        ],
        &["PVW_COST", "PVW_FRAME", "PVW_I", "PVW_PHASE"],
        &[],
    ),
    (
        9,
        &[
            "APP_TEXT",
            "FAR_VARS",
            "FM_RAM",
            "KERNEL_RAM_LOW",
            "SCR_STACK",
        ],
        &[
            "PVW_COST",
            "PVW_FLAGS",
            "PVW_FRAME",
            "PVW_G",
            "PVW_PHASE",
            "PVW_VROWS",
        ],
        &[7, 8, 9, 10],
    ),
];

#[test]
fn each_phase_of_an_open_writes_the_regions_variables_and_frame_bytes_the_headers_name() {
    let (built, n) = with_subgoals();
    type Union = (BTreeSet<String>, BTreeSet<String>, BTreeSet<usize>);
    let mut union: BTreeMap<u8, Union> = BTreeMap::new();
    for (m, close) in [(n, true), (33, false)] {
        let built = if m == 33 {
            crate::list_rig::proofs_three()
        } else {
            built
        };
        let mut p = held(built, m);
        p.gate_loud();
        if close {
            close_fm(&mut p);
        }
        let depth = p.w.list.run.depth();
        for (phase, w) in open_writes(&mut p) {
            let got = (w.regions.clone(), w.vars.clone(), frame_bytes(&w, depth));
            let e = union.entry(phase).or_default();
            e.0.extend(got.0);
            e.1.extend(got.1);
            e.2.extend(got.2);
        }
    }
    assert_eq!(
        union.keys().copied().collect::<Vec<_>>(),
        (1..=9).collect::<Vec<u8>>(),
        "every phase was watched"
    );
    for (phase, regions, vars, bytes) in WRITTEN {
        let want = (
            set(regions),
            set(vars),
            bytes.iter().copied().collect::<BTreeSet<_>>(),
        );
        assert_eq!(union[&phase], want, "phase {phase}");
    }
}

#[test]
fn the_enter_the_draw_and_the_keys_write_the_regions_and_variables_the_headers_name() {
    let (built, n) = with_subgoals();
    let mut p = Prover::theorem(built, n);
    p.w.list.run.m().press_key(F3);
    let key = wrote(&mut p, "theorem_key");
    assert_eq!(
        (key.regions, key.action),
        (set(&["SCR_VARS"]), 2),
        "scr_new takes the frame to push"
    );
    let enter = wrote(&mut p, "proof_enter");
    assert_eq!(enter.regions, set(&["APP_TEXT"]));
    assert_eq!(enter.vars, set(&["PVW_COST", "PVW_FLAGS", "PVW_PHASE"]));
    let all = [
        "APP_CRC",
        "APP_TEXT",
        "FAR_VARS",
        "FM_SCRATCH",
        "LIB_STATE",
        "OP1",
        "UI_FRAME",
        "UI_VARS",
    ];
    let draw = wrote(&mut p, "proof_draw");
    assert_eq!(draw.regions, set(&["APP_TEXT"]), "the quiet draw");
    assert_eq!(draw.vars, set(&["PVW_FRAME", "PVW_OLD"]));
    p.gate_loud();
    let app = &mut p.w.list.run.shell.app;
    let (cost, line, fm) = (
        app.label("PVW_COST"),
        app.label("PVW_SLOW_LINE"),
        app.label("PVW_C_FM"),
    );
    p.w.list.run.shell.at_rest();
    p.w.list.run.shell.app.poke(GATE_COUNT, &[1]);
    p.w.list
        .run
        .shell
        .app
        .poke(cost, &(line - fm + 1).to_le_bytes());
    let slow = wrote(&mut p, "proof_idle");
    assert_eq!((slow.regions, slow.action), (set(&["APP_TEXT"]), 1));
    assert_eq!(slow.vars, set(&["PVW_FLAGS", "PVW_FRAME"]));
    let draw = wrote(&mut p, "proof_draw");
    let mut want = set(&all);
    want.insert("APP_STAGE".to_string());
    assert_eq!(draw.regions, want, "the pending draw");
    assert_eq!(
        draw.vars,
        set(&["PVW_FRAME", "PVW_OLD", "PVW_RIGHT", "PVW_TABLE"])
    );
    let busy = p.w.list.run.shell.app.label("PVW_BUSY_LINE");
    p.w.list.run.shell.at_rest();
    p.w.list.run.shell.app.poke(GATE_COUNT, &[1]);
    p.w.list.run.shell.app.poke(cost, &busy.to_le_bytes());
    let mark = wrote(&mut p, "proof_idle");
    assert_eq!(
        (mark.regions, mark.action),
        (set(&["APP_TEXT", "SCR_VARS"]), 1)
    );
    assert_eq!(
        mark.vars,
        set(&["PVW_COST", "PVW_FLAGS", "PVW_FRAME"]),
        "the mark's idle call"
    );
    let draw = wrote(&mut p, "proof_draw");
    println!("the mark's draw: {draw:?}");
    for (name, scan, regions, vars, bytes) in [
        (
            "up",
            UP,
            &["APP_TEXT", "SCR_STACK", "SCR_VARS"][..],
            &["PVW_NOTES", "PVW_OLD"][..],
            &[8][..],
        ),
        (
            "down",
            DOWN,
            &["APP_TEXT", "SCR_STACK", "SCR_VARS"],
            &["PVW_NOTES", "PVW_OLD"],
            &[7],
        ),
        (
            "enter",
            ENTER,
            &["APP_TEXT", "SCR_STACK"],
            &["PVW_COST", "PVW_FLAGS", "PVW_PHASE"],
            &[4, 5, 6, 7, 8, 11, 12, 13, 14],
        ),
        (
            "f1",
            F1,
            &["APP_TEXT", "SCR_STACK"],
            &["PVW_COST", "PVW_FLAGS", "PVW_PHASE"],
            &[8],
        ),
        ("f3", F3, &["SCR_VARS"], &[], &[]),
        ("clear", CLEAR, &[], &[], &[]),
    ] {
        let mut p = Prover::at(built, n);
        let depth = p.w.list.run.depth();
        p.w.list.run.run(1_000_000);
        p.w.list.run.m().press_key(scan);
        let w = wrote(&mut p, "proof_key");
        assert_eq!(w.regions, set(regions), "key {name}");
        assert_eq!(w.vars, set(vars), "key {name}");
        assert_eq!(
            frame_bytes(&w, depth).into_iter().collect::<Vec<_>>(),
            bytes,
            "key {name}"
        );
        if scan == DOWN {
            let w = wrote(&mut p, "proof_draw");
            assert_eq!(
                w.regions,
                set(&["APP_TEXT", "FAR_VARS", "UI_FRAME", "UI_VARS"]),
                "the draw of a move in view"
            );
            assert_eq!(w.vars, set(&["PVW_FRAME", "PVW_OLD"]));
        }
    }
    for (name, scan) in [
        ("up", UP),
        ("enter", ENTER),
        ("f1", F1),
        ("f3", F3),
        ("left", LEFT),
    ] {
        let mut p = held(built, n);
        p.w.list.run.run(1_000_000);
        p.w.list.run.m().press_key(scan);
        let w = wrote(&mut p, "proof_key");
        assert_eq!(
            (w.regions, w.vars, w.frames),
            (set(&[]), set(&[]), BTreeSet::new()),
            "pending key {name}"
        );
    }
}

/// The regions and variables a partial draw writes on top of the canvas, by case, from PARTIAL_CASES: the same for
/// every case that draws only highlights, and more where a row is drawn.
fn partial_writes(before: &[u8], scan: u8) -> Wrote {
    let (built, n) = crate::proof_refusals::fan31();
    let mut p = Prover::at(built, n);
    for &k in before {
        p.press(
            k,
            if k == UP {
                mcui::Key::Up
            } else {
                mcui::Key::Down
            },
        );
    }
    p.w.list.run.run(1_000_000);
    p.w.list.run.m().press_key(scan);
    let key = wrote(&mut p, "proof_key");
    assert_eq!(key.action, 1, "the key redraws");
    wrote(&mut p, "proof_draw")
}

#[test]
fn every_partial_draw_writes_the_regions_and_variables_the_headers_name() {
    let mut seen = Vec::new();
    for (case, before, scan, ..) in crate::proof_depth::PARTIAL_CASES {
        let w = partial_writes(before, scan);
        println!("{case}: {:?} {:?} {:?}", w.regions, w.vars, w.other);
        seen.push((case, w));
    }
    let canvas = ["APP_TEXT", "FAR_VARS", "UI_FRAME", "UI_VARS"];
    let drawing = [
        "APP_TEXT",
        "FAR_VARS",
        "FM_RAM",
        "FM_SCRATCH",
        "KERNEL_RAM_LOW",
        "UI_FRAME",
        "UI_VARS",
    ];
    let highlights: (&[&str], &[&str]) = (&canvas, &["PVW_FRAME", "PVW_OLD"]);
    let a_row: (&[&str], &[&str]) = (&drawing, &["PVW_FRAME", "PVW_OLD", "PVW_ROWA"]);
    let a_sub_row: (&[&str], &[&str]) =
        (&drawing, &["PVW_FRAME", "PVW_OLD", "PVW_ROWA", "PVW_TEMP"]);
    let want = [
        ("sub>sub", highlights),
        ("sub>goal, marker set", highlights),
        ("goal>sub, marker cleared", a_row),
        ("sub>sub scroll +1", a_sub_row),
        ("sub>goal, no marker", highlights),
        ("goal>goal scroll -1", a_row),
        ("sub>sub scroll -1", a_sub_row),
    ];
    assert_eq!(seen.len(), want.len());
    for ((case, w), (name, (regions, vars))) in seen.iter().zip(want) {
        assert_eq!(*case, name);
        assert_eq!(w.regions, set(regions), "{case}: regions");
        assert_eq!(w.vars, set(vars), "{case}: variables");
        assert!(w.frames.is_empty(), "{case}: the frame is not written");
    }
}
