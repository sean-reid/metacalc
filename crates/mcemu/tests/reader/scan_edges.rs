use crate::isolation::{Allowed, offset, pattern, prime, stray};
use crate::scan::straddling;
use crate::scan::*;
use crate::scanlib::*;
use crate::secrig::ST_NONE;
use crate::sections::pack_with_sections;
use crate::stackfree;
use crate::support::*;
use crate::treelibs::axioms;

fn allowed() -> Allowed {
    let mut allowed = Allowed::of(DEFAULT);
    allowed.extra.push((APP_PAGE, READER.block, 0x180));
    allowed
}

/// The state block's scratch: every byte lib_scan may write, as (label, length).
const SCRATCH_OF_SCAN: [(&str, usize); 28] = [
    ("LR_DEST", 2),
    ("LR_OFF", 3),
    ("LR_OLD5", 1),
    ("LR_IFF", 1),
    ("LR_PAGE1", 1),
    ("LR_N2", 1),
    ("LR_SRC", 2),
    ("LR_N1", 2),
    ("LR_XA", 3),
    ("LR_BUFP", 2),
    ("LR_SCRATCH", 2),
    ("LR_HDR", 4),
    ("LR_TR", 3),
    ("LR_XB", 1),
    ("LR_SR", 2),
    ("LR_SID", 1),
    ("LR_SBASE", 1),
    ("LR_WANT", 2),
    ("LR_ENT", 3),
    ("LR_LEN", 1),
    ("LR_CNT", 1),
    ("LR_K", 1),
    ("LR_N", 2),
    ("LR_Q", 2),
    ("LR_CN", 2),
    ("LR_XC", 2),
    ("LS_TS", 3),
    ("LS_TE", 3),
];

fn state_block(rig: &mut Rig) -> Vec<u8> {
    rig.named(
        "LIB_STATE",
        usize::from(label_in(DEFAULT, "LIB_STATE_SIZE")),
    )
}

fn scratch_mask() -> Vec<bool> {
    let size = usize::from(label_in(DEFAULT, "LIB_STATE_SIZE"));
    let state = label_in(DEFAULT, "LIB_STATE");
    let mut mask = vec![false; size];
    for (name, len) in SCRATCH_OF_SCAN {
        let at = usize::from(label_in(DEFAULT, name) - state);
        mask[at..at + len].iter_mut().for_each(|b| *b = true);
    }
    mask
}

/// Everything a run leaves the same but the caller's block, the bounce buffer, the stack bytes the
/// driver owns and the scratch of the state block.
fn assert_isolated(rig: &mut Rig, state_before: &[u8], ctx: &str) {
    let found = stray(rig, &allowed());
    assert!(found.is_empty(), "{ctx}: {found:x?}");
    let after = state_block(rig);
    let mask = scratch_mask();
    let changed: Vec<usize> = (0..after.len())
        .filter(|&i| after[i] != state_before[i] && !mask[i])
        .collect();
    assert!(
        changed.is_empty(),
        "{ctx}: state bytes {changed:x?} changed"
    );
    let spare = rig.m.ram_page(SPARE_PAGE).to_vec();
    let bounce = offset(label_in(DEFAULT, "LIB_BOUNCE"), 0xC000);
    for (at, &byte) in spare.iter().enumerate() {
        if !(bounce..bounce + 256).contains(&at) {
            assert_eq!(
                byte,
                pattern(SPARE_PAGE, at),
                "{ctx}: spare page byte {at:#x}"
            );
        }
    }
}

fn small() -> (Vec<u8>, Host) {
    let bytes = scan_library(300, 0);
    let host = Host::of(&bytes);
    (bytes, host)
}

pub fn primed_rig(bytes: &[u8]) -> Rig {
    let mut rig = Rig::with_library(bytes);
    rig.m.out_port(5, 0);
    prime(&mut rig);
    rig.open_ok();
    rig
}

pub fn goal_of(host: &Host, m: usize, id: u8) -> Vec<u8> {
    goals_from(host, host.conclusions[m].as_ref().unwrap(), id)
        .into_iter()
        .find(|g| goal_ok(host, g))
        .unwrap()
}

#[test]
fn a_scan_writes_only_the_callers_block_the_bounce_buffer_and_the_readers_scratch() {
    let (bytes, host) = small();
    let mut rig = primed_rig(&bytes);
    let before = state_block(&mut rig);
    let bound = (host.conclusions.len() - 1) as u16;
    let mut hits = 0;
    for goal in some_goals(&host, 29).iter().take(12) {
        hits += rig.scan_all(READER, goal, &host, bound, 37).0.len();
    }
    assert_eq!(hits, 1559, "the candidates the twelve scans find");
    assert_isolated(&mut rig, &before, "a scan");
    let after = state_block(&mut rig);
    let mask = scratch_mask();
    assert!(
        (0..after.len()).any(|i| mask[i] && after[i] != before[i]),
        "the scratch was used"
    );
    let bounce = offset(label_in(DEFAULT, "LIB_BOUNCE"), 0xC000);
    let spare = rig.m.ram_page(SPARE_PAGE)[bounce..bounce + 256].to_vec();
    assert_ne!(
        spare,
        (0..256)
            .map(|i| pattern(SPARE_PAGE, bounce + i))
            .collect::<Vec<_>>()
    );
}

fn goal_bytes_in_the_bounce(rig: &mut Rig, goal: &[u8], arities: &[u8]) {
    let bounce = label_in(DEFAULT, "LIB_BOUNCE");
    let now =
        rig.m.ram_page(SPARE_PAGE)[offset(bounce, 0xC000)..offset(bounce, 0xC000) + 256].to_vec();
    assert_eq!(
        &now[..goal.len()],
        goal,
        "the goal is copied to the bounce buffer"
    );
    assert_eq!(
        &now[192..],
        &pack(arities)[..],
        "the arities are packed four bits each after it"
    );
}

#[test]
fn the_goal_and_the_arities_are_copied_to_the_bounce_buffer_and_nowhere_else_on_the_spare_page() {
    let (bytes, host) = small();
    let mut rig = primed_rig(&bytes);
    let goal = goal_of(&host, 77, 5);
    let s = rig.scan_call(
        READER,
        [0, 250, 1, READER.arities],
        &goal,
        Some(&host.arities),
        None,
    );
    assert!(s.status == ST_MORE || s.status == ST_OK);
    goal_bytes_in_the_bounce(&mut rig, &goal, &host.arities);
    let found = stray(&mut rig, &allowed());
    assert!(found.is_empty(), "{found:x?}");
    assert!(
        host.arities.iter().all(|&a| a <= 15),
        "every arity of the library fits four bits"
    );
}

/// Ports 5 and 7 and the interrupt state, as the caller had them, on every exit.
#[test]
fn ports_and_interrupts_are_the_callers_on_every_exit() {
    let (bytes, host) = small();
    let bound = (host.conclusions.len() - 1) as u16;
    let (goal, want) = goal_with_hits(&host, usize::from(bound), 3);
    for ei in [false, true] {
        for port5 in [0u8, 4] {
            let mut rig = Rig::with_library(&bytes);
            rig.open_ok();
            rig.ei = ei;
            rig.sp = if port5 == 0 { 0 } else { 0xAF00 };
            rig.m.out_port(5, port5);
            let (p5, p7) = (rig.m.in_port(5), rig.m.in_port(7));
            let cases: [PortCase; 7] = [
                (
                    "found",
                    [0, bound, 99, READER.arities],
                    goal.clone(),
                    &host.arities,
                    ST_OK,
                ),
                (
                    "more",
                    [0, bound, 1, READER.arities],
                    goal.clone(),
                    &host.arities,
                    ST_MORE,
                ),
                (
                    "end, walked",
                    [0, 0, u16::MAX, READER.arities],
                    goal.clone(),
                    &host.arities,
                    ST_END,
                ),
                (
                    "end at once",
                    [host.walk(&goal).len() as u16, bound, 1, READER.arities],
                    goal.clone(),
                    &host.arities,
                    ST_END,
                ),
                (
                    "arg",
                    [0, bound, 0, READER.arities],
                    goal.clone(),
                    &host.arities,
                    ST_ARG,
                ),
                (
                    "index",
                    [0, 5000, 1, READER.arities],
                    goal.clone(),
                    &host.arities,
                    ST_INDEX,
                ),
                (
                    "found late",
                    [
                        host.place(&goal, usize::from(want[1])),
                        bound,
                        99,
                        READER.arities,
                    ],
                    goal.clone(),
                    &host.arities,
                    ST_OK,
                ),
            ];
            for (what, block, goal, table, status) in cases {
                let s = rig.scan_call(READER, block, &goal, Some(table), None);
                assert_eq!(s.status, status, "{what}");
                let ctx = format!("{what}, interrupts {ei}, port 5 {port5}");
                assert_eq!(s.out.iff, u8::from(ei), "{ctx}: interrupts");
                assert_eq!((s.out.port5, s.out.port7), (p5, p7), "{ctx}: ports");
                assert_eq!(
                    s.out.af & 0x40 != 0,
                    status == 0,
                    "{ctx}: Z is set exactly when A is 0"
                );
            }
        }
    }
}

type PortCase<'a> = (&'a str, [u16; 4], Vec<u8>, &'a [u8], u8);
type RefusalCase<'a> = (&'a str, Place, [u16; 4], Vec<u8>, u16, u8);

const ST_ARG: u8 = 2;
const ST_INDEX: u8 = 5;

/// A call with an interrupt arriving in the middle of it is held until the call returns.
#[test]
fn an_interrupt_that_arrives_during_a_scan_waits_for_the_return() {
    let (bytes, host) = small();
    let goal = some_goals(&host, 11)
        .into_iter()
        .max_by_key(|g| host.expected(g, 280).first().copied().unwrap_or(280))
        .unwrap();
    let mut rig = Rig::with_library(&bytes);
    rig.open_ok();
    rig.install_handler();
    rig.ei = true;
    let plain = rig.scan_call(
        READER,
        [0, 280, 250, READER.arities],
        &goal,
        Some(&host.arities),
        None,
    );
    assert!(plain.status == ST_MORE || plain.status == ST_OK);
    let spent = plain.out.tstates;
    assert!(
        spent > 10_000,
        "a call long enough to be hit in the middle: {spent}"
    );
    for after in (1..=12).map(|i| spent * i / 13) {
        rig.poke(
            READER.block,
            &[
                0,
                0,
                24,
                1,
                250,
                0,
                READER.arities as u8,
                (READER.arities >> 8) as u8,
            ],
        );
        let (out, taken) = rig.call_interrupted(
            "LIB_SCAN",
            Regs {
                a: 0xA5,
                bc: goal.len() as u16,
                de: READER.goal,
                hl: READER.block,
                ..Regs::default()
            },
            after,
        );
        assert!(
            taken >= 1,
            "the interrupt is taken, after the return, at {after}"
        );
        assert_eq!(out.status(), plain.status);
        assert_eq!(out.hl, plain.hl, "the answer is the same");
        assert_eq!(out.iff, 1);
    }
}

fn code_of(name: &str) -> usize {
    usize::from(label_in(DEFAULT, name) - DEFAULT.org)
}

#[test]
fn nothing_between_the_spare_page_going_in_and_coming_out_touches_the_stack() {
    let code = DEFAULT.code;
    let (win, refused) = (code_of("LSC_WIN"), code_of("LSC_REFUSED"));
    let (looped, end) = (code_of("LSC_LOOP"), code_of("LSC_WIN_END"));
    assert_eq!(code[win..win + 2], [0x3E, 3], "ld a,LIB_SPARE_PAGE");
    assert_eq!(
        code[win + 2..win + 4],
        [0xD3, 5],
        "the port 5 write that maps the spare page"
    );
    assert_eq!(
        code[end - 2..end],
        [0xD3, 5],
        "the port 5 write that restores the caller's"
    );
    assert_eq!(
        code[code_of("LSC_DI")],
        0xF3,
        "interrupts go off before anything is mapped"
    );
    for (from, to) in [(win + 4, refused), (looped, end)] {
        let found = stackfree::breaks(code, from, to, &["shadow registers"]);
        assert!(found.is_empty(), "{from:#x}..{to:#x}: {found:x?}");
    }
    let di = code_of("LSC_DI");
    let found = stackfree::breaks(code, di, win, &["shadow registers"]);
    assert!(
        found.is_empty(),
        "from the DI to the port 5 write: {found:x?}"
    );
    assert!(win > di);
}

#[test]
fn the_stack_check_sees_a_push_put_in_the_window() {
    let (win, looped) = (code_of("LSC_WIN"), code_of("LSC_LOOP"));
    for at in [win + 4, looped] {
        let mut code = DEFAULT.code.to_vec();
        code[at] = 0xC5;
        let found = stackfree::breaks(
            &code,
            win + 4,
            code_of("LSC_REFUSED"),
            &["shadow registers"],
        );
        let found2 =
            stackfree::breaks(&code, looped, code_of("LSC_WIN_END"), &["shadow registers"]);
        assert!(!found.is_empty() || !found2.is_empty(), "a push at {at:#x}");
    }
}

const NO_TREES: &str = "$c wff |- ( ) -> $.\n$v p q $.\nwp $f wff p $.\nwq $f wff q $.\nax-a $a |- ( p -> q ) $.\nax-b $a |- p $.\n";

#[test]
fn a_library_without_trees_is_nothing_there_and_one_with_too_many_syntax_axioms_is_refused() {
    let all: Vec<_> = (0..parse(NO_TREES).stmts.len() as u32).collect();
    let none = mcpack::library::pack_kernel(&parse(NO_TREES), &all).unwrap();
    let mut rig = primed_rig(&none);
    assert_eq!(rig.sections().1 & 4, 0, "no trees section");
    let s = rig.scan_call(READER, [0, 10, 5, READER.arities], &[0x80], Some(&[]), None);
    assert_eq!(s.status, ST_NONE);
    let many = axioms(130);
    let arities: Vec<u8> = decoded(&many)
        .sections
        .unwrap()
        .trees
        .unwrap()
        .syntax
        .iter()
        .map(|s| s.arity as u8)
        .collect();
    assert_eq!(arities.len(), 130);
    let mut rig = primed_rig(&many);
    let s = rig.scan_call(
        READER,
        [0, 10, 5, READER.arities],
        &[0x80],
        Some(&arities),
        None,
    );
    assert_eq!(
        s.status, ST_REFUSED,
        "the engine takes 127 syntax axioms at most"
    );
}

#[test]
fn every_refusal_of_the_header_leaves_the_block_and_the_ports_alone() {
    let (bytes, host) = small();
    let bound = (host.conclusions.len() - 1) as u16;
    let goal = goal_of(&host, 61, 3);
    let state = label_in(DEFAULT, "LIB_STATE");
    let table = host.arities.clone();
    let whole = |block: u16, goal_at: u16, arities: u16| Place {
        block,
        goal: goal_at,
        arities,
    };
    let good = [0u16, bound, 4, READER.arities];
    let at = |a: u16| Place {
        arities: a,
        ..READER
    };
    let mut cases: Vec<RefusalCase> = vec![
        ("length 0", READER, good, goal.clone(), 0, ST_ARG),
        ("length 193", READER, good, vec![0x80; 193], 0, ST_ARG),
        (
            "length 256 + n",
            READER,
            good,
            goal.clone(),
            goal.len() as u16 + 256,
            ST_ARG,
        ),
        (
            "block in bank C",
            whole(0xC100, READER.goal, READER.arities),
            [0, bound, 4, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "block across the end of bank B",
            whole(0xBFFC, READER.goal, READER.arities),
            [0, bound, 4, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "block in the state",
            whole(state + 0x20, READER.goal, READER.arities),
            [0, bound, 4, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "goal in bank C",
            whole(READER.block, 0xC100, READER.arities),
            good,
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "goal in the state",
            whole(READER.block, state + 0x10, READER.arities),
            good,
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "arities in bank C",
            at(0xC200),
            [0, bound, 4, 0xC200],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "arities across bank B's end",
            at(0xBFC1),
            [0, bound, 4, 0xBFC1],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "arities in the state",
            at(state + 0x100),
            [0, bound, 4, state + 0x100],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "budget 0",
            READER,
            [0, bound, 0, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_ARG,
        ),
        (
            "bound at the count",
            READER,
            [0, host.conclusions.len() as u16, 4, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_INDEX,
        ),
        (
            "bound past the count",
            READER,
            [0, 60000, 4, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_INDEX,
        ),
        (
            "next past the bound",
            READER,
            [bound + 1, bound, 4, READER.arities],
            goal.clone(),
            goal.len() as u16,
            ST_INDEX,
        ),
        ("a bare unknown", READER, good, vec![0xFF, 7], 2, ST_ARG),
        ("a node with no child", READER, good, vec![0x00], 1, ST_ARG),
        (
            "a byte after the term",
            READER,
            good,
            vec![0x80, 0x80],
            2,
            ST_ARG,
        ),
        (
            "an unknown without its id",
            READER,
            good,
            vec![0x01, 0x80, 0xFF],
            3,
            ST_ARG,
        ),
        (
            "an index past the table",
            READER,
            good,
            vec![0x7E],
            1,
            ST_ARG,
        ),
    ];
    cases.push((
        "a goal that ends early",
        READER,
        good,
        goal[..goal.len() - 1].to_vec(),
        goal.len() as u16 - 1,
        ST_ARG,
    ));
    let mut seen = std::collections::BTreeSet::new();
    for (what, place, block, goal, bc, status) in cases {
        let mut rig = primed_rig(&bytes);
        let before = state_block(&mut rig);
        let (p5, p7) = (rig.m.in_port(5), rig.m.in_port(7));
        let regs = Regs {
            a: 0xA5,
            bc,
            de: place.goal,
            hl: place.block,
            ..Regs::default()
        };
        let mut put = Vec::new();
        for w in block {
            put.extend(w.to_le_bytes());
        }
        let in_state = |a: u16| (state..state + 0x2D5).contains(&a);
        let raw = !(0x8000..0xBFF8).contains(&place.block)
            || in_state(place.block)
            || in_state(place.goal)
            || in_state(place.arities);
        let s = if !raw {
            rig.scan_call(place, block, &goal, Some(&table), Some(regs))
        } else {
            let out = rig.call("LIB_SCAN", regs);
            Scan {
                status: out.status(),
                hl: out.hl,
                out,
                next: 0,
                budget: 0,
            }
        };
        assert_eq!(s.status, status, "{what}");
        assert_eq!(
            (s.out.port5, s.out.port7, s.out.iff),
            (p5, p7, 0),
            "{what}: ports"
        );
        if !raw {
            let after = rig.peek(READER.block, 8);
            assert_eq!(after, put, "{what}: the block is as the caller left it");
        }
        let mask = scratch_mask();
        let after = state_block(&mut rig);
        assert!(
            (0..after.len()).all(|i| mask[i] || after[i] == before[i]),
            "{what}: a refusal writes only scratch of the state block"
        );
        let spare = rig.m.ram_page(SPARE_PAGE).to_vec();
        let bounce = offset(label_in(DEFAULT, "LIB_BOUNCE"), 0xC000);
        assert!(
            spare
                .iter()
                .enumerate()
                .all(|(i, &b)| b == pattern(SPARE_PAGE, i) || (bounce..bounce + 256).contains(&i)),
            "{what}"
        );
        seen.insert(status);
    }
    assert_eq!(seen, [ST_ARG, ST_INDEX].into_iter().collect());
}

#[test]
fn a_call_before_the_library_is_open_answers_closed() {
    let (bytes, host) = small();
    let mut rig = Rig::with_library(&bytes);
    let s = rig.scan_call(
        READER,
        [0, 100, 5, READER.arities],
        &[0x80],
        Some(&host.arities),
        None,
    );
    assert_eq!(s.status, 4);
}

#[test]
fn a_goal_of_192_bytes_is_scanned_and_one_of_193_is_refused() {
    let mut src = String::from(crate::sections::GRAMMAR);
    for n in [3usize, 190, 191, 192] {
        src += &format!("ax-n{n} $a |- {}p $.\n", "-. ".repeat(n));
    }
    src += &format!("ax-w $a |- {}( p -> q ) $.\n", "-. ".repeat(190));
    src += "ax-t $a |- ( p -> p ) $.\n";
    // 253 negations over a variable are 255 symbols, the most a statement has, and a tree of 254
    // bytes, the first with a long header: as a conclusion and as a hypothesis before a short one
    src += &format!("ax-n253 $a |- {}p $.\n", "-. ".repeat(253));
    src += &format!(
        "${{\nh1 $e |- {}p $.\nax-lh $a |- ( p -> q ) $.\n$}}\n",
        "-. ".repeat(253)
    );
    src += "ax-bound $a |- p $.\n";
    let bytes = pack_with_sections(&src);
    let host = Host::of(&bytes);
    let count = host.conclusions.len();
    let bound = (count - 1) as u16;
    let mut rig = primed_rig(&bytes);
    let number = |label: &str| {
        crate::support::decoded(&bytes)
            .assertions
            .iter()
            .position(|a| a.label == label)
            .unwrap() as u16
    };
    let wn = 0u8;
    let nots = |n: usize| vec![wn; n];
    let mut whole191 = nots(191);
    whole191.push(0x80);
    assert_eq!(whole191.len(), 192);
    let (found, _) = rig.scan_all(READER, &whole191, &host, bound, 100);
    assert_eq!(found, host.expected(&whole191, usize::from(bound)));
    for label in ["ax-n3", "ax-n190", "ax-n191"] {
        assert!(found.contains(&number(label)), "{label}");
    }
    assert!(
        !found.contains(&number("ax-n192")),
        "192 negations need a longer goal"
    );
    let mut deep = nots(190);
    deep.extend([0xFF, 9]);
    assert_eq!(deep.len(), 192);
    let (found, _) = rig.scan_all(READER, &deep, &host, bound, 100);
    for label in ["ax-n3", "ax-n190", "ax-n191", "ax-n192", "ax-w"] {
        assert!(
            found.contains(&number(label)),
            "an unknown below 190 negations matches {label}"
        );
    }
    assert_eq!(found, host.expected(&deep, usize::from(bound)));
    let mut long = nots(192);
    long.push(0x80);
    let s = rig.scan_call(
        READER,
        [0, bound, 5, READER.arities],
        &long,
        Some(&host.arities),
        None,
    );
    assert_eq!((s.status, long.len()), (ST_ARG, 193), "193 bytes");
    // the long headers: a conclusion and a hypothesis of 254 bytes, with the long header
    let lens: Vec<usize> = host
        .conclusions
        .iter()
        .map(|c| c.as_ref().map_or(0, Vec::len))
        .collect();
    assert_eq!(
        lens.iter().filter(|&&l| l > 253).count(),
        1,
        "one conclusion of 254 bytes"
    );
    let mut goals = vec![vec![1u8, 0x80, 0x81], deep.clone(), whole191.clone()];
    goals.push({
        let mut g = nots(100);
        g.extend([0xFF, 2]);
        g
    });
    goals.push(vec![0, 0xFF, 1]);
    for goal in goals {
        let (found, _) = rig.scan_all(READER, &goal, &host, bound, 100);
        assert_eq!(
            found,
            host.expected(&goal, usize::from(bound)),
            "{goal:02X?}"
        );
        assert!(!found.is_empty());
    }
    let (found, _) = rig.scan_all(READER, &deep, &host, bound, 100);
    assert!(found.contains(&number("ax-n253")), "{found:?}");
    assert!(
        !found.contains(&number("ax-lh")),
        "its conclusion is the last tree, not its hypothesis"
    );
    let (found, _) = rig.scan_all(READER, &[1, 0x80, 0x81], &host, bound, 100);
    assert!(found.contains(&number("ax-lh")) && found.contains(&number("ax-t")));
}

#[test]
fn rows_that_cross_the_end_of_a_chunk_are_read_at_every_offset_into_the_entry() {
    let mut seen = std::collections::BTreeMap::new();
    for extra in 0..6 {
        let bytes = scan_library(4150, extra);
        let host = Host::of(&bytes);
        let bound = (host.conclusions.len() - 1) as u16;
        let straddle = straddling(&bytes);
        let mut rig = primed_rig(&bytes);
        for &(m, before) in &straddle {
            assert!(host.order.contains(&(m as u16)) && m < usize::from(bound));
            let goal = host.conclusions[m].clone().unwrap();
            let want = host.expected(&goal, usize::from(bound));
            assert!(
                want.contains(&(m as u16)),
                "assertion {m} fits its own conclusion"
            );
            let (found, calls) = rig.scan_all(READER, &goal, &host, bound, 5000);
            assert_eq!(found, want, "{extra} extra syntax axioms, row {m}");
            assert!(calls >= 1);
            seen.insert(before, m);
            let place = host
                .walk(&goal)
                .iter()
                .position(|&n| usize::from(n) == m)
                .unwrap() as u16;
            let s = rig.scan_call(READER, [place, bound, 8, READER.arities], &goal, None, None);
            assert_eq!(
                (s.status, s.hl, s.next, s.budget),
                (ST_OK, m as u16, place + 1, 0),
                "a call that starts at the straddling row reads it"
            );
        }
    }
    assert_eq!(
        seen.keys().copied().collect::<Vec<_>>(),
        [1, 2, 3],
        "rows that cross the end of a chunk after 1, 2 and 3 bytes"
    );
}

/// Where groups are padded to the next chunk: the assertions whose row is further from the next
/// than their own trees are long.
#[test]
fn groups_before_a_chunk_boundary_are_followed_by_padding_the_scan_steps_over() {
    let bytes = scan_library(4300, 0);
    let lib = decoded(&bytes).sections.unwrap().trees.unwrap();
    let host = Host::of(&bytes);
    let at = crate::damaged::offset_of(&bytes, mcpack::library::TREES) as usize
        + 2
        + 3 * host.arities.len();
    let row = |m: usize| {
        u32::from_le_bytes(bytes[at + 4 * m..at + 4 * m + 4].try_into().unwrap()) as usize
    };
    let padded: Vec<usize> = (0..lib.items.len() - 1)
        .filter(|&m| {
            let own: usize = lib.items[m]
                .iter()
                .map(|t| {
                    1 + t
                        .as_ref()
                        .map_or(0, |t| t.nodes.len() + usize::from(t.nodes.len() > 253) * 2)
                })
                .sum();
            row(m + 1) - row(m) > own
        })
        .collect();
    assert_eq!(padded.len(), 2, "padded groups");
    let bound = (host.conclusions.len() - 1) as u16;
    let mut rig = primed_rig(&bytes);
    for &m in padded.iter().take(3) {
        assert!(
            host.order.contains(&(m as u16)) && m < usize::from(bound),
            "group {m}"
        );
        let goal = host.conclusions[m].clone().unwrap();
        let place = host
            .walk(&goal)
            .iter()
            .position(|&n| usize::from(n) == m)
            .unwrap() as u16;
        let s = rig.scan_call(
            READER,
            [place, bound, 8, READER.arities],
            &goal,
            Some(&host.arities),
            None,
        );
        assert_eq!(
            (s.status, s.hl, s.next, s.budget),
            (ST_OK, m as u16, place + 1, 0),
            "group {m}: its own conclusion is found and the padding after it is stepped over"
        );
    }
}

/// Bytes of the trees section changed one at a time: the scan answers and returns, with the ports
/// put back and nothing outside its places written.
#[test]
fn a_library_whose_trees_section_is_damaged_gets_an_answer_and_the_machine_back() {
    let good = scan_library(300, 0);
    let host = Host::of(&good);
    let start = crate::damaged::offset_of(&good, mcpack::library::TREES) as usize;
    let end = start + host.arities.len() * 3 + 2 + 4 * host.conclusions.len() + 8000;
    let goal = goal_of(&host, 150, 3);
    let bound = 280u16;
    let (mut seed, mut answers, mut refused_open) = (99u64, std::collections::BTreeMap::new(), 0);
    // A round makes 40 calls of 60 units, which stop at an answer of 3. A call returns at a hit, or when the units
    // left are below the next entry's cost, and an entry reads its rows (n and n + 1) and its tree only when it is
    // compared. So damage is answered 3 only if it lies in a row or a group that a compared entry of the first 40
    // calls reads, and then in the first call that does.
    let calls_of = compared_in_the_first_calls(&host, &goal, bound, 60, 40);
    let rows_at = row_at(&good, &host);
    let rows: Vec<u32> = (0..=host.conclusions.len())
        .map(|m| row_value(&good, rows_at, m))
        .collect();
    let rows_end = rows_at + 4 * rows.len();
    let section_end = start
        + crate::damaged::get32(
            &good,
            crate::damaged::row_of(&good, mcpack::library::TREES) + 5,
        ) as usize;
    let bad_pair = |a: u32, b: u32| {
        a >> 24 != 0
            || b >> 24 != 0
            || a < rows[0]
            || b < a
            || b - a > 16_384
            || b as usize > section_end
    };
    let (mut model_threes, mut model_answers, mut groups_read) = (0usize, 0usize, 0usize);
    for round in 0..120 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let at = start + 2 + ((seed >> 20) as usize) % (end.min(good.len() - 64) - start);
        let value = [0x00u8, 0x7F, 0xFE, 0xFF, 0x01, 0x80, 0x40][((seed >> 50) % 7) as usize];
        let mut bytes = good.clone();
        bytes[at] = value;
        let mut rig = Rig::with_library(&bytes);
        rig.m.out_port(5, 0);
        prime(&mut rig);
        let mut three_at = None;
        if (rows_at..rows_end).contains(&at) {
            let j = (at - rows_at) / 4;
            let mut changed = rows.clone();
            changed[j] = row_value(&bytes, rows_at, j);
            let pairs = [Some((j, j + 1)), j.checked_sub(1).map(|i| (i, j))];
            for (n, b) in pairs.into_iter().flatten() {
                if let Some(&call) = calls_of.get(&n)
                    && bad_pair(changed[n], changed[b])
                {
                    three_at = Some(three_at.map_or(call, |c: usize| c.min(call)));
                }
            }
        } else if let Some(m) = (0..host.conclusions.len())
            .find(|&m| rows[m] as usize <= at && at < rows[m + 1] as usize)
        {
            groups_read += usize::from(calls_of.contains_key(&m));
        }
        model_threes += usize::from(three_at.is_some());
        model_answers += three_at.unwrap_or(40);
        let mut round_answers = 0;
        let mut round_three = false;
        if rig.open() != ST_OK {
            refused_open += 1;
            continue;
        }
        let (p5, p7) = (rig.m.in_port(5), rig.m.in_port(7));
        let mut table = host.arities.clone();
        table.resize(128, 0);
        rig.poke(READER.arities, &table);
        let before = state_block(&mut rig);
        let place = READER;
        let mut next = 0u16;
        for _ in 0..40 {
            rig.poke(
                place.block,
                &[
                    next as u8,
                    (next >> 8) as u8,
                    bound as u8,
                    (bound >> 8) as u8,
                    60,
                    0,
                    READER.arities as u8,
                    (READER.arities >> 8) as u8,
                ],
            );
            rig.poke(place.goal, &goal);
            rig.prepare(
                "LIB_SCAN",
                Regs {
                    a: 0xA5,
                    bc: goal.len() as u16,
                    de: place.goal,
                    hl: place.block,
                    ..Regs::default()
                },
            );
            let run = rig.m.run(rig.label("CALL_ENTRY"), 40_000_000);
            assert_eq!(
                run.stop,
                mcemu::Stop::Halted,
                "round {round}: byte {at} = {value:#x} hangs the scan"
            );
            let out = rig.outcome(run.tstates);
            assert_eq!(
                (out.port5, out.port7, out.iff),
                (p5, p7, 0),
                "round {round}"
            );
            *answers.entry(out.status()).or_insert(0usize) += 1;
            round_answers += 1;
            round_three |= out.status() == 3;
            let blk = rig.peek(place.block, 8);
            match out.status() {
                ST_OK | ST_MORE => next = u16::from_le_bytes([blk[0], blk[1]]),
                _ => break,
            }
        }
        assert_eq!(
            (round_three, round_answers),
            (three_at.is_some(), three_at.unwrap_or(40)),
            "round {round}: byte {at} = {value:#x}: answered 3, and the calls made"
        );
        let found = stray(&mut rig, &allowed());
        assert!(found.is_empty(), "round {round}: {found:x?}");
        let after = state_block(&mut rig);
        let mask = scratch_mask();
        let lr_dn = usize::from(label_in(DEFAULT, "LR_DN") - label_in(DEFAULT, "LIB_STATE"));
        assert!(
            after[lr_dn..lr_dn + 0x20] == before[lr_dn..lr_dn + 0x20] || mask[lr_dn],
            "the descriptor"
        );
    }
    assert_eq!(refused_open, 0, "no damaged byte makes the open refuse");
    println!(
        "answers {answers:?}, refused at open {refused_open}, groups the walk compares hit {groups_read}"
    );
    assert_eq!(
        (answers.get(&3).copied().unwrap_or(0), model_threes),
        (6, 6),
        "damaged bytes refused as bad: {answers:?}"
    );
    assert_eq!(
        groups_read, 3,
        "damaged bytes in a group the walk compares: none is answered 3, since a changed node byte is still a node"
    );
    assert!(
        answers.contains_key(&ST_OK)
            || answers.contains_key(&ST_MORE)
            || answers.contains_key(&ST_END)
    );
    assert_eq!(
        refused_open + answers.values().sum::<usize>(),
        4735,
        "the rounds of damage: 120 rounds of 40 calls less what the 6 rounds that answer 3 do not make"
    );
    assert_eq!(model_answers, 4735, "the model's calls");
}

/// The compared entries of the first `calls` calls of a scan of `goal` at `budget` units a call, each with the call that
/// compares it: a call returns at a hit, or when the units left are below the next entry's cost, and an entry costs 1
/// unit or 8 compared.
fn compared_in_the_first_calls(
    host: &Host,
    goal: &[u8],
    bound: u16,
    budget: usize,
    calls: usize,
) -> std::collections::BTreeMap<usize, usize> {
    let walk = host.walk(goal);
    let class = |p: usize| host.class(goal, usize::from(bound), p);
    let cost = |p: usize| if class(p) == Class::Compared { 8 } else { 1 };
    let (mut call, mut left, mut out, mut p) = (1, budget, std::collections::BTreeMap::new(), 0);
    while p < walk.len() && call <= calls {
        let n = usize::from(walk[p]);
        let compared = class(p) == Class::Compared;
        if compared {
            out.insert(n, call);
        }
        left = left.saturating_sub(cost(p));
        let hit = compared
            && host.conclusions[n]
                .as_ref()
                .is_some_and(|c| host.fits(goal, c))
            && !host.syntax.contains(&(n as u16));
        p += 1;
        if hit || (p < walk.len() && left < cost(p)) {
            call += 1;
            left = budget;
        }
    }
    out
}

/// The bytes below the return address the deepest of these calls writes: every path through
/// the calls the scan makes before it maps anything, and the window, which writes none.
pub const STACK_BELOW_RETURN: usize = 4;

/// The bytes of stack a call of lib_scan on `goal` with `block` writes, the driver's return address included.
fn stack_used(lib: &[u8], block: [u16; 4], goal: &[u8], table: &[u8]) -> (u8, usize) {
    stack_used_at(READER, lib, block, goal, table)
}

/// `stack_used` with the block, the goal and the table where `place` says.
pub fn stack_used_at(
    place: Place,
    lib: &[u8],
    block: [u16; 4],
    goal: &[u8],
    table: &[u8],
) -> (u8, usize) {
    let mut rig = primed_rig(lib);
    for (at, byte) in rig.m.ram_page(OS_PAGE).iter_mut().enumerate() {
        *byte = pattern(OS_PAGE, at);
    }
    let s = rig.scan_call(place, block, goal, Some(table), None);
    let page = rig.m.ram_page(OS_PAGE).to_vec();
    let lowest = (0..page.len())
        .find(|&at| page[at] != pattern(OS_PAGE, at))
        .unwrap();
    (s.status, page.len() - lowest)
}

/// Goals of the shapes that reach lsc_skip_term and lsc_ram_arity by different paths, with the syntax axioms of
/// the library that have two, one and no children.
fn stack_shapes(host: &Host) -> Vec<(&'static str, Vec<u8>)> {
    let of = |n: u8| host.arities.iter().position(|&a| a == n).unwrap() as u8;
    let (two, one, zero) = (of(2), of(1), of(0));
    vec![
        (
            "two children, the first a node with a child",
            vec![two, one, 0x80, 0x81],
        ),
        (
            "two children, the first a node with none",
            vec![two, zero, 0x81],
        ),
        ("two children, the first a variable", vec![two, 0x80, 0x81]),
        (
            "two children, the first an unknown",
            vec![two, 0xFF, 5, 0x81],
        ),
        ("one child, a node", vec![one, zero]),
        ("one child, a variable", vec![one, 0x80]),
        ("a variable root", vec![0x80]),
    ]
}

#[test]
fn the_stack_goes_exactly_as_deep_as_the_header_says() {
    let (bytes, host) = small();
    let bound = (host.conclusions.len() - 1) as u16;
    let goal = goal_of(&host, 77, 5);
    let none: Vec<_> = (0..parse(NO_TREES).stmts.len() as u32).collect();
    let no_trees = mcpack::library::pack_kernel(&parse(NO_TREES), &none).unwrap();
    let mut worst = (0, String::new());
    let walk = host.walk(&goal).len() as u16;
    let mut seen = |what: &str, got: (u8, usize), status: u8| {
        assert_eq!(got.0, status, "{what}");
        println!(
            "{what}: status {}, {} bytes of stack, the driver's return address included",
            got.0, got.1
        );
        if got.1 > worst.0 {
            worst = (got.1, what.to_string());
        }
        assert!(
            got.1 - 2 <= STACK_BELOW_RETURN,
            "bytes below the return address, {what}"
        );
    };
    for (what, block, status) in [
        ("found", [0u16, bound, 400, READER.arities], ST_OK),
        ("more", [0, bound, 1, READER.arities], ST_MORE),
        ("end", [walk, bound, 1, READER.arities], ST_END),
        ("end, walked", [0, 0, u16::MAX, READER.arities], ST_END),
        ("index", [0, 9000, 4, READER.arities], ST_INDEX),
        ("bad arguments", [0, bound, 0, READER.arities], ST_ARG),
    ] {
        seen(
            what,
            stack_used(&bytes, block, &goal, &host.arities),
            status,
        );
    }
    let shapes = stack_shapes(&host);
    assert_eq!(shapes.len(), 7);
    for (shape, goal) in &shapes {
        for (what, block, status) in [
            ("found", [0u16, bound, 400, READER.arities], ST_OK),
            ("more", [0, bound, 1, READER.arities], ST_MORE),
        ] {
            let got = stack_used(&bytes, block, goal, &host.arities);
            let status = if goal == &[0x80] { ST_OK } else { status };
            assert_eq!(
                got.1 - 2,
                STACK_BELOW_RETURN,
                "bytes below the return address, {shape}, {what}"
            );
            seen(&format!("{shape}, {what}"), got, status);
        }
    }
    let got = stack_used(&no_trees, [0, 1, 1, READER.arities], &[0x80], &[]);
    println!("no trees: status {}, {} bytes of stack", got.0, got.1);
    assert!(got.1 - 2 <= STACK_BELOW_RETURN);
    println!("deepest: {worst:?}");
    assert_eq!(worst.0 - 2, STACK_BELOW_RETURN);
}

pub fn row_at(bytes: &[u8], host: &Host) -> usize {
    crate::damaged::offset_of(bytes, mcpack::library::TREES) as usize + 2 + 3 * host.arities.len()
}

pub fn row_value(bytes: &[u8], at: usize, m: usize) -> u32 {
    u32::from_le_bytes(bytes[at + 4 * m..at + 4 * m + 4].try_into().unwrap())
}

#[test]
fn rows_that_are_not_rising_too_far_apart_past_the_section_or_wide_are_refused_as_bad_bytes() {
    let good = scan_library(300, 0);
    let host = Host::of(&good);
    let count = host.conclusions.len();
    let at = row_at(&good, &host);
    let section = {
        let start = crate::damaged::offset_of(&good, mcpack::library::TREES) as usize;
        let length = crate::damaged::get32(
            &good,
            crate::damaged::row_of(&good, mcpack::library::TREES) + 5,
        ) as usize;
        start + length
    };
    let bound = (count - 1) as u16;
    let m = 100;
    let m_late = count - 3;
    for n in [m, m_late] {
        assert!(host.order.contains(&(n as u16)), "assertion {n} is listed");
    }
    let cases: Vec<(&str, usize, u32, Option<u8>, u16)> = vec![
        (
            "not rising",
            m + 1,
            row_value(&good, at, m) - 1,
            None,
            m as u16,
        ),
        (
            "16 KB and one apart",
            m + 1,
            row_value(&good, at, m) + 0x4001,
            None,
            m as u16,
        ),
        (
            "past the section",
            m_late + 1,
            section as u32 + 1,
            None,
            m_late as u16,
        ),
        (
            "a fourth byte",
            m + 1,
            row_value(&good, at, m + 1),
            Some(1),
            m as u16,
        ),
        ("the first row before the first item", m, 3, None, m as u16),
    ];
    for (what, row, value, fourth, number) in cases {
        let goal = goal_of(&host, usize::from(number), 3);
        let from = host.place(&goal, usize::from(number));
        let mut bytes = good.clone();
        bytes[at + 4 * row..at + 4 * row + 3].copy_from_slice(&value.to_le_bytes()[..3]);
        if let Some(b) = fourth {
            bytes[at + 4 * row + 3] = b;
        }
        let mut rig = primed_rig(&bytes);
        let s = rig.scan_call(
            READER,
            [from, bound, 8, READER.arities],
            &goal,
            Some(&host.arities),
            None,
        );
        assert_eq!(s.status, 3, "{what}");
        assert_eq!(
            (s.next, s.budget),
            (from, 8),
            "{what}: the block is as it was"
        );
        let found = stray(&mut rig, &allowed());
        assert!(found.is_empty(), "{what}: {found:x?}");
    }
}

#[test]
fn a_tree_that_runs_past_the_end_of_its_chunk_is_refused_as_bad_bytes() {
    let good = scan_library(4300, 0);
    let host = Host::of(&good);
    let lib = decoded(&good).sections.unwrap().trees.unwrap();
    let at = row_at(&good, &host);
    let bound = (host.conclusions.len() - 1) as u16;
    let padded: Vec<usize> = (0..lib.items.len() - 1)
        .filter(|&m| {
            let own: usize = lib.items[m]
                .iter()
                .map(|t| 1 + t.as_ref().map_or(0, |t| t.nodes.len()))
                .sum();
            row_value(&good, at, m + 1) as usize - row_value(&good, at, m) as usize > own
        })
        .collect();
    assert!(!padded.is_empty());
    let m = padded[0];
    assert!(host.order.contains(&(m as u16)), "the group is listed");
    let goal = goal_of(&host, m, 3);
    let place = host.place(&goal, m);
    let last: usize = lib.items[m]
        .iter()
        .take(lib.items[m].len() - 1)
        .map(|t| 1 + t.as_ref().map_or(0, |t| t.nodes.len()))
        .sum();
    let header = row_value(&good, at, m) as usize + last;
    let own = good[header] as usize;
    let room = row_value(&good, at, m + 1) as usize - (header + 1 + own);
    assert!(room >= 1 && own + room + 6 <= 253, "{own} {room}");
    let mut bytes = good.clone();
    bytes[header] = (own + room + 6) as u8;
    let mut rig = primed_rig(&bytes);
    let s = rig.scan_call(
        READER,
        [place, bound, 4, READER.arities],
        &goal,
        Some(&host.arities),
        None,
    );
    assert_eq!(s.status, 3, "a tree six bytes into the next chunk");
    let mut ok = good.clone();
    ok[header] = (own + room) as u8;
    let mut rig = primed_rig(&ok);
    let s = rig.scan_call(
        READER,
        [place, bound, 4, READER.arities],
        &goal,
        Some(&host.arities),
        None,
    );
    assert!(
        s.status != 3,
        "a tree that fills the chunk exactly is read: {}",
        s.status
    );
}
