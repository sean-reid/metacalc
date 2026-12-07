use crate::guard::prime;
use crate::sections::everything;
use crate::support::*;

const FILL: u8 = 0xA5;

/// The typecode symbol's id of each variable, from the decoder.
fn host_typecodes(bytes: &[u8]) -> Vec<u8> {
    let library = decoded(bytes);
    library
        .variables
        .iter()
        .map(|v| {
            library
                .constants
                .iter()
                .position(|c| *c == v.typecode)
                .expect("a typecode is a constant") as u8
        })
        .collect()
}

/// One call of lib_typecodes with every register but the arguments seeded to a value the answer is not.
fn typecodes(rig: &mut Rig, at: u16, size: u16) -> (u8, u8) {
    let regs = Regs {
        a: FILL,
        bc: size,
        de: at,
        hl: 0x5A5A,
        ..Regs::default()
    };
    let out = rig.call("LIB_TYPECODES", regs);
    (out.status(), (out.bc >> 8) as u8)
}

fn libraries() -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<(String, Vec<u8>)> = ["demo0.mm", "big-unifier.mm", "anatomy.mm"]
        .iter()
        .map(|name| (name.to_string(), pack_all(&corpus(name))))
        .collect();
    let mut src = String::from("$c wff set |- $.\n$v");
    for i in 0..127 {
        src.push_str(&format!(" v{i}"));
    }
    src.push_str(" $.\n");
    for i in 0..127 {
        let typecode = if i % 3 == 1 { "set" } else { "wff" };
        src.push_str(&format!("f{i} $f {typecode} v{i} $.\n"));
    }
    src.push_str("ax $a |- v0 $.\n");
    let db = parse(&src);
    let kernel = mcpack::library::pack_kernel(&db, &everything(&db)).unwrap();
    all.push(("127 variables".into(), kernel));
    all
}

fn check(bytes: &[u8], what: &str, at: u16) {
    let want = host_typecodes(bytes);
    let mut rig = Rig::with_library(bytes);
    rig.m.out_port(5, 0);
    prime(&mut rig);
    rig.open_ok();
    rig.sp = 0x9000;
    let room = want.len() as u16 + 24;
    rig.poke(at - 8, &vec![FILL; usize::from(room) + 16]);
    let (status, count) = typecodes(&mut rig, at, want.len() as u16);
    assert_eq!(
        (status, usize::from(count)),
        (ST_OK, want.len()),
        "{what} at {at:#06X}"
    );
    let got = rig.peek(at - 8, usize::from(room) + 16);
    assert_eq!(got[..8], [FILL; 8], "{what}: nothing before the buffer");
    assert_eq!(got[8..8 + want.len()], want[..], "{what} at {at:#06X}");
    assert!(
        got[8 + want.len()..].iter().all(|&b| b == FILL),
        "{what}: nothing after the last variable"
    );
}

#[test]
fn the_typecode_of_each_variable_comes_in_one_call_as_the_decoder_reads_it() {
    let mut kinds = std::collections::BTreeSet::new();
    let all = libraries();
    for (what, bytes) in &all {
        let want = host_typecodes(bytes);
        assert!(!want.is_empty(), "{what} has variables");
        kinds.extend(want.iter().copied());
        for at in [0xB000u16, 0xBFF0, 0xC100] {
            check(bytes, what, at);
        }
        if want.len() > 16 {
            let across = 0xC000 - (want.len() as u16) / 2;
            check(bytes, what, across);
            assert!(
                across < 0xC000 && across + want.len() as u16 > 0xC000,
                "{what}: the buffer crosses C000h"
            );
        }
    }
    assert!(
        kinds.len() >= 3,
        "more than two typecode ids are read: {kinds:?}"
    );
    let widest = all.iter().map(|(_, b)| host_typecodes(b).len()).max();
    assert_eq!(widest, Some(127));
}

#[test]
fn a_buffer_the_reader_refuses_is_refused_with_nothing_written() {
    let (_, bytes) = libraries().remove(1);
    let count = host_typecodes(&bytes).len() as u16;
    let mut closed = Rig::with_library(&bytes);
    closed.poke(BUF, &[FILL; 32]);
    assert_eq!(typecodes(&mut closed, BUF, 32).0, ST_CLOSED);
    assert_eq!(closed.peek(BUF, 32), [FILL; 32]);
    let mut rig = Rig::with_library(&bytes);
    rig.m.out_port(5, 0);
    prime(&mut rig);
    rig.open_ok();
    rig.sp = 0x9000;
    let state = rig.label("LIB_STATE");
    let top = 0xFFFFu16 - count + 1;
    for (what, at, size) in [
        ("a size under the count", BUF, count - 1),
        ("the state block", state, count),
        ("the state block's last byte", state + 0x2D4, count),
        ("the bounce buffer", 0xFE00, count),
        ("the last byte of memory", top, count),
        ("past the end of memory", top + 1, count),
    ] {
        let outside = !(state..state + 0x2D5).contains(&at);
        if outside {
            rig.poke(
                at,
                &vec![FILL; usize::from(count).min(0x1_0000 - usize::from(at))],
            );
        }
        let before = rig.peek(at, usize::from(count).min(0x1_0000 - usize::from(at)));
        let (status, _) = typecodes(&mut rig, at, size);
        assert_eq!(status, ST_ARG, "{what}");
        if outside {
            assert_eq!(
                rig.peek(at, before.len()),
                before,
                "{what}: nothing is written"
            );
        }
    }
    for (what, at) in [
        ("ends just under the state block", state - count),
        ("starts just past the state block", state + 0x2D5),
    ] {
        let (status, got) = typecodes(&mut rig, at, count);
        assert_eq!(
            (status, usize::from(got)),
            (ST_OK, usize::from(count)),
            "{what}"
        );
    }
}
