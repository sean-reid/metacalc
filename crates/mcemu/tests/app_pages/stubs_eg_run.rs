//! The Try page's 21 stubs into the engine called from page 4 with IX seeded wrong, against the engine's own entry
//! called directly with IX = the workspace, from one machine state restored for each: the registers the header of
//! eg/eg.z80 names as outputs, the workspace, the engine's fixed block, the log and the term buffer.

use crate::app::{Built, In, KERNEL_PAGE, TRY_PAGE};
use crate::eg_caller::{Back, Caller};
use crate::stubs_eg::{ENTRIES, TY_BASE};
use crate::try_use::{built, number};

const WS: u16 = 0xA000;
const LOG: u16 = 0xBE00;
const OUT: u16 = 0xBF80;
const OUT_LEN: usize = 64;
const WRONG_IX: u16 = 0x1111;
/// The flags the calls start with: sign and carry, no zero, where every answer is 0 with the zero flag set.
const FLAGS: u8 = 0x81;
const SEED_A: u8 = 0xA5;
const SEED_BC: u16 = 0x1234;
const SEED_DE: u16 = 0x7777;
const SEED_HL: u16 = 0x5678;

/// One entry of the list: what it is called with in the session the case's prep leaves, and the registers besides A
/// and the zero flag the header names as its outputs on this call.
struct Case {
    name: &'static str,
    prep: fn(&mut Caller),
    args: fn(&mut Caller) -> In,
    outs: &'static str,
}

fn input(a: u8, bc: u16, de: u16, hl: u16) -> In {
    In {
        a,
        bc,
        de,
        hl,
        f: FLAGS,
    }
}

fn direct(c: &mut Caller, name: &str, input: In) -> Back {
    c.call(KERNEL_PAGE, &format!("eg_{name}"), input, WS, false, false)
}

fn stubbed(c: &mut Caller, name: &str, input: In) -> Back {
    c.call(
        TRY_PAGE,
        &format!("tyf_eg_{name}"),
        input,
        WRONG_IX,
        false,
        false,
    )
}

fn no_prep(_: &mut Caller) {}

/// The session `two` made after one step: ax-mp applied to its goal with the copy taken before it, the log holding the
/// step. Three goals, two open, one unknown with no binding.
fn session(c: &mut Caller) {
    let b = built();
    c.m()
        .load_ram(WS, &vec![0x5A; usize::from(b.label("EG_SIZE"))]);
    c.m()
        .load_ram(LOG, &vec![0xC3; usize::from(b.label("EG_LOG_MAX"))]);
    c.m().load_ram(OUT, &[0xEE; OUT_LEN]);
    c.m().load_ram(TY_BASE, &WS.to_le_bytes());
    let go = |c: &mut Caller, name: &str, a: u8, hl: u16, de: u16| {
        let back = direct(c, name, input(a, 0, de, hl));
        assert_eq!(back.status(), 0, "eg_{name} while the session is made");
    };
    go(c, "start", 0, number("two") as u16, 0);
    go(c, "log_start", 0, LOG, 0);
    go(c, "save", 0, 0, 0);
    let apply = number("ax-mp") as u16;
    let back = c.call(
        KERNEL_PAGE,
        "eg_apply",
        input(0, 0, 0, apply),
        WS,
        false,
        false,
    );
    assert_eq!(back.status(), 0, "eg_apply of ax-mp");
    go(c, "log_append", 0x80, LOG, apply);
}

fn log_length(c: &mut Caller) -> u16 {
    let b = c.m().read_ram(LOG + 12, 2);
    16 + 3 * u16::from_le_bytes([b[0], b[1]])
}

/// The offset of a goal's term, the first word of its entry in the workspace.
fn term_of(c: &mut Caller, goal: u8) -> u16 {
    let back = direct(c, "goal", input(goal, 0, 0, 0));
    assert_eq!(back.status(), 0, "eg_goal {goal}");
    let b = c.m().read_ram(back.regs.hl, 2);
    u16::from_le_bytes([b[0], b[1]])
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "start",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, number("one") as u16),
            outs: "",
        },
        Case {
            name: "open",
            prep: no_prep,
            args: |c| input(SEED_A, log_length(c), SEED_DE, LOG),
            outs: "",
        },
        Case {
            name: "replay",
            prep: |c| {
                let n = log_length(c);
                assert_eq!(direct(c, "open", input(0, n, 0, LOG)).status(), 0);
            },
            args: |_| input(SEED_A, 0, SEED_DE, LOG),
            outs: "",
        },
        Case {
            name: "undo",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, LOG),
            outs: "E",
        },
        Case {
            name: "save",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, SEED_HL),
            outs: "",
        },
        Case {
            name: "restore",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, LOG),
            outs: "DE",
        },
        Case {
            name: "apply",
            prep: no_prep,
            args: |_| input(2, SEED_BC, 0, number("ax-mp") as u16),
            outs: "EHL",
        },
        Case {
            name: "close",
            prep: no_prep,
            args: |_| input(2, SEED_BC, SEED_DE, 1),
            outs: "",
        },
        Case {
            name: "log_start",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, LOG),
            outs: "",
        },
        Case {
            name: "log_append",
            prep: no_prep,
            args: |_| input(0x80 | 1, SEED_BC, 0x4000, LOG),
            outs: "",
        },
        Case {
            name: "log_screen",
            prep: no_prep,
            args: |_| input(2, SEED_BC, SEED_DE, LOG),
            outs: "",
        },
        Case {
            name: "following",
            prep: no_prep,
            args: |_| input(0, SEED_BC, SEED_DE, SEED_HL),
            outs: "E",
        },
        Case {
            name: "goal",
            prep: no_prep,
            args: |_| input(1, SEED_BC, SEED_DE, SEED_HL),
            outs: "HL",
        },
        Case {
            name: "hyp",
            prep: no_prep,
            args: |_| input(1, SEED_BC, SEED_DE, SEED_HL),
            outs: "BHL",
        },
        Case {
            name: "counts",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, SEED_HL),
            outs: "BCDEHL",
        },
        Case {
            name: "resolve",
            prep: no_prep,
            args: |c| input(SEED_A, OUT_LEN as u16, OUT, term_of(c, 2)),
            outs: "BC",
        },
        Case {
            name: "unbound",
            prep: no_prep,
            args: |_| input(SEED_A, SEED_BC, SEED_DE, SEED_HL),
            outs: "B",
        },
        Case {
            name: "try",
            prep: no_prep,
            args: |_| input(2, SEED_BC, SEED_DE, number("ax-mp") as u16),
            outs: "E",
        },
        Case {
            name: "row",
            prep: no_prep,
            args: |_| input(2, SEED_BC, SEED_DE, SEED_HL),
            outs: "BCDEHL",
        },
        Case {
            name: "row_of",
            prep: no_prep,
            args: |_| input(1, SEED_BC, SEED_DE, SEED_HL),
            outs: "BCDEHL",
        },
        Case {
            name: "finish",
            prep: no_prep,
            args: |_| input(1, 128, SEED_DE, SEED_HL),
            outs: "BC",
        },
    ]
}

/// What a call answered and left: A, the zero flag, the output registers a case names, and every byte a call of the
/// engine may write.
#[derive(Debug, PartialEq, Clone)]
struct Seen {
    a: u8,
    zero: bool,
    outs: Vec<u8>,
    memory: Vec<Vec<u8>>,
}

fn memory(c: &mut Caller, b: &Built) -> Vec<Vec<u8>> {
    let size = |name: &str| usize::from(b.label(name));
    let regions = [
        (WS, size("EG_SIZE")),
        (b.label("EG_FIXED"), size("EG_FIXED_SIZE")),
        (LOG, size("EG_LOG_MAX")),
        (OUT, OUT_LEN),
    ];
    regions
        .iter()
        .map(|&(at, len)| c.m().read_ram(at, len))
        .collect()
}

fn outs_of(regs: &mcemu::Regs, which: &str) -> Vec<u8> {
    let pick = |pair: u16, name: char, high: char| {
        let [lo, hi] = pair.to_le_bytes();
        let mut out = Vec::new();
        for c in which.chars() {
            if c == high {
                out.push(hi);
            }
            if c == name {
                out.push(lo);
            }
        }
        out
    };
    let mut out = pick(regs.bc, 'C', 'B');
    out.extend(pick(regs.de, 'E', 'D'));
    out.extend(pick(regs.hl, 'L', 'H'));
    out
}

fn seen(c: &mut Caller, b: &Built, back: &Back, outs: &str) -> Seen {
    Seen {
        a: back.status(),
        zero: back.regs.af & 0x40 != 0,
        outs: outs_of(&back.regs, outs),
        memory: memory(c, b),
    }
}

/// What a bare `ret` leaves: the registers as they came in and the memory as it was.
fn untouched(c: &mut Caller, b: &Built, input: In, outs: &str) -> Seen {
    let regs = mcemu::Regs {
        bc: input.bc,
        de: input.de,
        hl: input.hl,
        ..Default::default()
    };
    Seen {
        a: input.a,
        zero: input.f & 0x40 != 0,
        outs: outs_of(&regs, outs),
        memory: memory(c, b),
    }
}

struct Ready {
    snapshot: mcemu::Snapshot,
    input: In,
    expect: Seen,
    bare: Seen,
}

/// Every case's session and arguments, and what the engine's own entry makes of them.
fn ready(c: &mut Caller, b: &Built, base: &mcemu::Snapshot) -> Vec<Ready> {
    cases()
        .iter()
        .map(|case| {
            c.m().restore(base);
            (case.prep)(c);
            let input = (case.args)(c);
            let snapshot = c.m().snapshot();
            let bare = untouched(c, b, input, case.outs);
            let back = direct(c, case.name, input);
            let expect = seen(c, b, &back, case.outs);
            Ready {
                snapshot,
                input,
                expect,
                bare,
            }
        })
        .collect()
}

fn caller() -> (Caller, &'static Built, mcemu::Snapshot) {
    let b = built();
    let mut c = Caller::boot(b);
    session(&mut c);
    let base = c.m().snapshot();
    (c, b, base)
}

#[test]
fn each_engine_stub_called_from_page_4_with_ix_wrong_answers_and_writes_what_the_entry_does() {
    let (mut c, b, base) = caller();
    assert_ne!(WRONG_IX, WS, "IX is seeded other than the workspace");
    let all = ready(&mut c, b, &base);
    assert_eq!(all.len(), ENTRIES.len());
    for (case, r) in cases().iter().zip(&all) {
        assert_eq!(
            case.name,
            ENTRIES[cases().iter().position(|k| k.name == case.name).unwrap()]
        );
        assert_eq!(r.expect.a, 0, "eg_{} answers 0 in its session", case.name);
        assert!(r.expect.zero, "eg_{}: zero set with A 0", case.name);
        assert_ne!(r.expect, r.bare, "a bare ret passes eg_{}", case.name);
        c.m().restore(&r.snapshot);
        let back = stubbed(&mut c, case.name, r.input);
        let got = seen(&mut c, b, &back, case.outs);
        assert_eq!(
            got, r.expect,
            "tyf_eg_{} against eg_{}",
            case.name, case.name
        );
        println!("{}: A {} outs {:02X?}", case.name, got.a, got.outs);
    }
}

/// eg_apply calls the hook DE holds, so a landing on it is made with DE = 0, as the Try page calls it.
#[test]
fn no_two_of_the_twenty_one_entries_answer_and_write_alike() {
    let (mut c, b, base) = caller();
    let all = ready(&mut c, b, &base);
    let list = cases();
    let mut landed = 0;
    for (i, mine) in list.iter().enumerate() {
        for (j, other) in list.iter().enumerate() {
            if i == j {
                continue;
            }
            c.m().restore(&all[i].snapshot);
            let mut input = all[i].input;
            if other.name == "apply" {
                input.de = 0;
            }
            let back = direct(&mut c, other.name, input);
            let got = seen(&mut c, b, &back, mine.outs);
            assert_ne!(
                got, all[i].expect,
                "tyf_eg_{} landing on eg_{} is not told apart",
                mine.name, other.name
            );
            landed += 1;
        }
    }
    assert_eq!(landed, 21 * 20);
}

#[test]
fn the_sessions_the_stubs_are_called_in_have_the_goals_the_cases_assume() {
    let (mut c, b, base) = caller();
    let all = ready(&mut c, b, &base);
    let at = |name: &str| ENTRIES.iter().position(|n| *n == name).unwrap();
    let outs = |name: &str| all[at(name)].expect.outs.clone();
    assert_eq!(
        outs("counts")[..4],
        [3, 2, 2, 0],
        "goals, unknowns, open goals, conditions"
    );
    assert_eq!(outs("unbound"), [1], "one unknown has no binding");
    assert_eq!(outs("following"), [2], "the open goal after goal 0");
    assert_eq!(outs("hyp")[0], 2, "two hypotheses");
    assert!(outs("resolve")[1] > 0, "the term was written");
}
