use crate::caps::{neighbours, snapshot, writable};
use crate::guard::{Allowed, pattern, prime, stray};
use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcpack::library::decode;
use std::collections::BTreeMap;

/// The reader's state bytes each entry may write, by the labels the build gives.
const SCRATCH: [(&str, u16); 3] = [("LR_BUFP", 2), ("LR_SCRATCH", 2), ("LR_TR", 3)];
const START: [(&str, u16); 19] = [
    ("LR_HOFF", 3),
    ("LR_WANT", 1),
    ("LR_WBASE", 3),
    ("LR_WP", 1),
    ("LR_Q", 2),
    ("LR_OFF", 3),
    ("LR_DN", 0x16),
    ("LR_BUFP", 2),
    ("LR_SCRATCH", 2),
    ("LR_TR", 3),
    ("LR_K", 1),
    ("LR_CN", 2),
    ("LR_HDR", 4),
    ("LR_DC", 32),
    ("LR_DCBASE", 2),
    ("LR_SR", 2),
    ("LR_N", 2),
    ("LR_ENT", 3),
    ("LR_WIN", 32),
];

fn state_changes(rig: &mut Rig, before: &[u8], named: &[(&str, u16)]) -> Vec<u16> {
    let at = rig.label("LIB_STATE");
    let after = rig.peek(at, before.len());
    let ok: Vec<std::ops::Range<u16>> = named
        .iter()
        .map(|&(n, len)| rig.label(n)..rig.label(n) + len)
        .collect();
    (0..before.len())
        .filter(|&i| before[i] != after[i])
        .map(|i| at + i as u16)
        .filter(|a| !ok.iter().any(|r| r.contains(a)))
        .collect()
}

/// A primed machine with the fixture open and the borrowed bytes' neighbours noted.
fn primed(bytes: &[u8]) -> Rig {
    let mut rig = Rig::with_image(PW);
    prime(&mut rig);
    rig.load(bytes);
    rig.open_ok();
    rig
}

/// What a call may write: the walk's bytes, its stack, the caller's block and, for a start only,
/// the kernel's ready mark.
fn allowed_for(rig: &mut Rig, block: usize, mark: bool) -> Allowed {
    let mut allowed = Allowed::of(PW);
    let l = |n: &str| rig.label(n);
    allowed.extra.extend(writable(rig));
    if mark {
        allowed.extra.push((SPARE_PAGE, l("KV_READY"), 2));
    }
    allowed.extra.push((APP_PAGE, BLOCK, block));
    allowed
}

#[test]
fn a_start_a_continue_and_a_find_write_only_the_bytes_the_header_names() {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let n = number_of(&bytes, "mp2s");
    let mut rig = primed(&bytes);
    let regions = neighbours(&rig);
    let near = snapshot(&mut rig, &regions);
    let size = usize::from(rig.label("LIB_STATE_SIZE"));
    let state = rig.label("LIB_STATE");
    let mut touched = [false; 2];
    let mut calls = 0;
    let mut wrote = false;
    rig.seed_result();
    let before = rig.peek(state, size);
    let mut out = rig.call(SHAPE, regs_with(n, tc, 4));
    let allowed = allowed_for(&mut rig, 8, true);
    assert_eq!(stray(&mut rig, &allowed), vec![], "start");
    assert_eq!(
        state_changes(&mut rig, &before, &START),
        vec![],
        "start: state"
    );
    assert_eq!(out.status(), MORE, "the precondition: a cut start");
    let mark = usize::from(rig.label("KV_READY"));
    let own = constant_of(PW.labels, "PW_MARK_OWN") as u16;
    assert_eq!(
        &rig.m.ram_page(SPARE_PAGE)[mark - 0xC000..][..2],
        own.to_le_bytes()
    );
    let walked = constant_of(PW.labels, "FM_WALKED") as u16;
    rig.m.ram_page(SPARE_PAGE)[mark - 0xC000..][..2].copy_from_slice(&walked.to_le_bytes());
    while out.status() == MORE {
        calls += 1;
        let before = rig.peek(state, size);
        let page = rig.m.ram_page(SPARE_PAGE).to_vec();
        out = rig.more(4);
        wrote |= rig.m.ram_page(SPARE_PAGE).to_vec() != page;
        let allowed = allowed_for(&mut rig, 8, true);
        assert_eq!(stray(&mut rig, &allowed), vec![], "continue {calls}");
        assert_eq!(
            rig.m.ram_page(SPARE_PAGE)[mark - 0xC000..][..2],
            walked.to_le_bytes(),
            "continue {calls}: the mark"
        );
        assert_eq!(
            state_changes(&mut rig, &before, &SCRATCH),
            vec![],
            "continue: state"
        );
    }
    assert!(calls > 1, "the walk went on more than once");
    touched[0] = wrote;
    assert_eq!(out.status(), ST_OK);
    assert_ne!(rig.result_bytes(), [MARK; 8]);
    let place = 3;
    rig.seed_find();
    let before = rig.peek(state, size);
    let out = rig.find(place);
    assert_eq!(out.status(), ST_OK);
    let allowed = allowed_for(&mut rig, FIND_SIZE, true);
    assert_eq!(stray(&mut rig, &allowed), vec![], "find");
    assert_eq!(
        rig.m.ram_page(SPARE_PAGE)[mark - 0xC000..][..2],
        walked.to_le_bytes(),
        "find: the mark"
    );
    assert_eq!(
        state_changes(&mut rig, &before, &SCRATCH),
        vec![],
        "find: state"
    );
    touched[1] = rig.find_bytes() != [MARK; FIND_SIZE];
    assert_eq!(
        near,
        snapshot(&mut rig, &regions),
        "the neighbours of the borrowed bytes"
    );
    assert_eq!(touched, [true; 2]);
}

#[test]
fn a_refused_continue_and_a_refused_find_write_nothing_on_the_spare_page_or_in_the_block() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s");
    let tc = provable(&bytes).unwrap();
    let mut rig = primed(&bytes);
    let page = rig.m.ram_page(SPARE_PAGE).to_vec();
    rig.seed_result();
    assert_eq!(rig.more(5).status(), NO_WALK);
    rig.seed_find();
    assert_eq!(rig.find(1).status(), NO_TABLE);
    assert_eq!(rig.m.ram_page(SPARE_PAGE).to_vec(), page);
    assert_eq!(rig.result_bytes(), [MARK; 8]);
    assert_eq!(rig.find_bytes(), [MARK; FIND_SIZE]);
    let (status, _) = rig.sliced(n, tc, 5);
    assert_eq!(status, ST_OK);
    let page = rig.m.ram_page(SPARE_PAGE).to_vec();
    rig.seed_result();
    assert_eq!(rig.more(5).status(), NO_WALK, "after the walk ended");
    assert_eq!(rig.m.ram_page(SPARE_PAGE).to_vec(), page);
    assert_eq!(rig.result_bytes(), [MARK; 8]);
    for place in [0, 6, 0xFF_FFFF] {
        rig.seed_find();
        assert_eq!(rig.find(place).status(), PLACE);
        assert_eq!(rig.find_bytes(), [MARK; FIND_SIZE]);
    }
    assert_eq!(
        rig.find(5).status(),
        ST_OK,
        "the table is as the walk left it"
    );
}

/// The caller's ports, interrupt state, speed and index registers after every kind of call.
#[test]
fn ports_interrupts_speed_and_indexes_are_the_callers_after_a_continue_and_a_find_too() {
    let bytes = fixture();
    let n = number_of(&bytes, "mp2s");
    let tc = provable(&bytes).unwrap();
    let mut kinds = std::collections::BTreeSet::new();
    for (port5, port7, ei, speed) in [
        (0u8, 0x81u8, false, 0u8),
        (2, 0x81, true, 1),
        (7, 0x84, true, 0),
        (4, 0x87, false, 1),
    ] {
        let mut rig = Rig::with_image(PW);
        rig.m.out_port(5, port5);
        rig.m.out_port(7, port7);
        rig.ei = ei;
        rig.load(&bytes);
        rig.open_ok();
        rig.m.out_port(0x20, speed);
        let before = rig.m.in_port(0x20);
        let mut calls = vec![rig.find(1)];
        let mut out = rig.call(SHAPE, regs_with(n, tc, 4));
        calls.push(out);
        while out.status() == MORE {
            out = rig.more(4);
            calls.push(out);
        }
        calls.push(rig.more(4));
        calls.push(rig.find(2));
        calls.push(rig.find(0));
        calls.push(rig.find(1_000));
        for out in calls {
            let what = format!("{} at {port5}/{port7:#x}/{ei}/{speed}", out.status());
            assert_eq!((out.ix, out.iy), (0x1357, 0x2468), "{what}");
            assert_eq!(
                (out.port5, out.port7, out.iff),
                (port5, port7, u8::from(ei)),
                "{what}"
            );
            assert_eq!(rig.m.in_port(0x20), before, "{what}");
            assert_eq!(out.af & 0x40 != 0, out.status() == 0, "{what}");
            kinds.insert(out.status());
        }
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [0, MORE, NO_WALK, PLACE, NO_TABLE]
    );
}

/// Bytes of the caller's stack and of the walk's own the call used, below their tops, with both
/// primed before it.
fn depths(rig: &mut Rig, flip: u8, call: impl FnOnce(&mut Rig) -> Out) -> (u8, usize, usize) {
    for (at, byte) in rig.m.ram_page(OS_PAGE).iter_mut().enumerate() {
        *byte = pattern(OS_PAGE, at) ^ flip;
    }
    let top = rig.label("PW_STACK_TOP");
    let room = rig.label("PW_STACK_ROOM");
    for at in top - room..top {
        rig.m.ram_page(SPARE_PAGE)[usize::from(at - 0xC000)] =
            pattern(SPARE_PAGE, usize::from(at)) ^ flip;
    }
    let out = call(rig);
    let os = rig.m.ram_page(OS_PAGE).to_vec();
    let lowest = (0..os.len())
        .find(|&at| os[at] != pattern(OS_PAGE, at) ^ flip)
        .unwrap();
    let spare = rig.m.ram_page(SPARE_PAGE).to_vec();
    let own = (top - room..top)
        .find(|&at| spare[usize::from(at - 0xC000)] != pattern(SPARE_PAGE, usize::from(at)) ^ flip)
        .map_or(0, |at| usize::from(top - at));
    (out.status(), os.len() - lowest, own)
}

/// The deepest the caller's stack and the walk's own go in a start, a continue and a find with the
/// caller's block at `block`, over every status each gives on the fixture.
pub fn entry_depths(block: u16) -> [(usize, usize); 3] {
    let bytes = fixture();
    let tc = provable(&bytes).unwrap();
    let mut worst = [(0, 0); 3];
    let mut note = |k: usize, (_, c, p): (u8, usize, usize)| {
        worst[k] = (worst[k].0.max(c), worst[k].1.max(p));
    };
    let start = |n: u16| Regs {
        de: block,
        ..regs_with(n, tc, 3)
    };
    let more = move |r: &mut Rig| {
        r.call(
            MORE_ENTRY,
            Regs {
                de: block,
                ..regs_with(0x1111, 0x5A, 3)
            },
        )
    };
    let find = move |r: &mut Rig, place| {
        r.call(
            FIND,
            Regs {
                de: block,
                ..Rig::find_regs(place)
            },
        )
    };
    for flip in [0u8, 0xFF] {
        for name in ["mp2s", "use3", "ref1"] {
            let n = number_of(&bytes, name);
            let mut rig = opened(&bytes);
            note(2, depths(&mut rig, flip, |r| find(r, 1)));
            note(1, depths(&mut rig, flip, more));
            let mut out = Out::default();
            let first = depths(&mut rig, flip, |r| {
                out = r.call(SHAPE, start(n));
                out
            });
            note(0, first);
            while out.status() == MORE {
                note(
                    1,
                    depths(&mut rig, flip, |r| {
                        out = more(r);
                        out
                    }),
                );
            }
            for place in [1, 2, 1000, 0] {
                note(2, depths(&mut rig, flip, |r| find(r, place)));
            }
            note(1, depths(&mut rig, flip, more));
        }
    }
    worst
}

#[test]
fn the_stacks_of_a_start_a_continue_and_a_find_go_exactly_as_deep_as_the_header_says() {
    let rig = Rig::with_image(PW);
    let state = rig.label("LIB_STATE");
    let above = entry_depths(BLOCK);
    let below = entry_depths(0x8400);
    let refused = entry_depths(state);
    println!("{above:?} {below:?} {refused:?}");
    assert!(
        0x8400 + 47 <= state,
        "the precondition: the block is below the state"
    );
    assert_eq!(above, [(12, 6), (4, 6), (4, 4)], "a block above the state");
    assert_eq!(below, [(12, 6), (6, 6), (6, 4)], "a block below it");
    assert_eq!(refused[1..], [(6, 0), (6, 0)], "a refused block");
}

/// The bytes a start of theorem `n` leaves used on the caller's stack, its return address included
/// (so 2 more than below it), and its status; the worst over both flips of the primed bytes.
fn start_depth(bytes: &[u8], n: u16) -> (u8, usize) {
    let tc = provable(bytes).unwrap();
    let mut rig = opened(bytes);
    let mut worst = (0, 0);
    for flip in [0u8, 0xFF] {
        let (status, caller, _) = depths(&mut rig, flip, |r| r.call(SHAPE, regs_with(n, tc, 1)));
        worst = (status, worst.1.max(caller));
    }
    worst
}

/// The caller's stack at the worst depth of a start: 2 for the return address, 2 for the call of
/// lib_proof and 10 for lib_record's walk of the record's hypotheses when it refills the window:
/// lib_record, lr_record, lw_need, lr_rd and lr_read, 2 each.
const START_WORST: usize = 14;

#[test]
fn a_start_goes_12_bytes_below_its_return_address_once_the_record_outgrows_the_reader_window() {
    let rows: Vec<(usize, (u8, usize))> = [1usize, 3, 4, 8, 55, 56, 112, 113]
        .into_iter()
        .map(|n| {
            let (bytes, t) = with_hypotheses(n);
            (n, start_depth(&bytes, t))
        })
        .collect();
    println!("{rows:?}");
    let status = |n: usize| if n > 112 { HYPS } else { MORE };
    let want: Vec<(usize, (u8, usize))> = [
        (1, 10),
        (3, 10),
        (4, 12),
        (8, START_WORST),
        (55, START_WORST),
        (56, START_WORST),
        (112, START_WORST),
        (113, START_WORST),
    ]
    .into_iter()
    .map(|(n, d)| (n, (status(n), d)))
    .collect();
    assert_eq!(rows, want);
}

/// Every theorem of `bytes`: how many starts used each depth of the caller's stack.
fn start_depths_of(bytes: &[u8]) -> BTreeMap<usize, usize> {
    let library = decode(bytes).unwrap();
    let mut seen = BTreeMap::new();
    for (n, a) in library
        .assertions
        .iter()
        .enumerate()
        .filter(|(_, a)| a.theorem)
    {
        let (status, depth) = start_depth(bytes, n as u16);
        assert!([0, MORE, SYNTAX].contains(&status), "{}: {status}", a.label);
        *seen.entry(depth).or_insert(0) += 1;
    }
    seen
}

#[test]
fn no_theorem_of_the_fixture_starts_deeper_than_the_worst() {
    let seen = start_depths_of(&fixture());
    println!("{seen:?}");
    assert_eq!(
        seen.keys().max(),
        Some(&12),
        "the fixture's records are short"
    );
    assert_eq!(seen.values().sum::<usize>(), 9);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn no_theorem_of_the_shipped_libraries_starts_deeper_than_the_worst() {
    let mut got = Vec::new();
    for name in crate::libs::LIBRARIES {
        let seen = start_depths_of(&crate::libs::shipped(name));
        println!("{name}: {seen:?}");
        assert_eq!(seen.keys().max(), Some(&START_WORST), "{name}");
        got.push((name, seen));
    }
    assert_eq!(
        got,
        [
            ("prop", BTreeMap::from([(12, 653), (14, 103)])),
            ("pred", BTreeMap::from([(12, 1008), (14, 119)])),
            ("ring", BTreeMap::from([(12, 2723), (14, 328)]))
        ]
    );
}

/// A theorem of `n` essential hypotheses and no variable, so that its record holds `n` hypotheses.
fn with_hypotheses(n: usize) -> (Vec<u8>, u16) {
    let names: Vec<String> = (0..n).map(|i| format!("h{i}")).collect();
    let hyps: Vec<(&str, &str)> = names.iter().map(|h| (h.as_str(), "|- ( )")).collect();
    let src = String::from(BASE) + &theorem("t", &hyps, "|- ( )", &[], &[Num(0)]);
    let bytes = packed(&src);
    let t = number_of(&bytes, "t");
    (bytes, t)
}
