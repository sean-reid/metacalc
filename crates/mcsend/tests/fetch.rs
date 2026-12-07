//! Fetching saved proofs from the scripted calculator in `common`: the files written, the packets
//! the calculator saw, and what the listing prints.

mod common;

use common::{Calc, Fault, Peer, TempDir, Var, expected_file, fetch, pattern};
use mcsend::fetch::{Selection, describe, list_proofs};
use mcsend::session::Session;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

const ONE: [&str; 10] = [
    "negotiate",
    "ping",
    "params",
    "negotiate",
    "ping",
    "dir",
    "reconnect",
    "negotiate",
    "ping",
    "var",
];

const RAM_FILE: [u8; 79] = [
    0x2A, 0x2A, 0x54, 0x49, 0x38, 0x33, 0x46, 0x2A, 0x1A, 0x0A, 0x00, 0x6D, 0x65, 0x74, 0x61, 0x63,
    0x61, 0x6C, 0x63, 0x20, 0x73, 0x61, 0x76, 0x65, 0x64, 0x20, 0x70, 0x72, 0x6F, 0x6F, 0x66, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x16, 0x00, 0x0D, 0x00, 0x05, 0x00, 0x15, 0x4D, 0x50, 0x30, 0x30,
    0x30, 0x38, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x03, 0x00, 0xAA, 0xBB, 0xCC, 0xC5, 0x03,
];

const ARCHIVE_FILE: [u8; 84] = [
    0x2A, 0x2A, 0x54, 0x49, 0x38, 0x33, 0x46, 0x2A, 0x1A, 0x0A, 0x00, 0x6D, 0x65, 0x74, 0x61, 0x63,
    0x61, 0x6C, 0x63, 0x20, 0x73, 0x61, 0x76, 0x65, 0x64, 0x20, 0x70, 0x72, 0x6F, 0x6F, 0x66, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x1B, 0x00, 0x0D, 0x00, 0x0A, 0x00, 0x15, 0x4D, 0x50, 0x30, 0x36,
    0x41, 0x46, 0x00, 0x00, 0x03, 0x80, 0x0A, 0x00, 0x08, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06,
    0x07, 0x08, 0x6F, 0x02,
];

const EMPTY_FILE: [u8; 76] = [
    0x2A, 0x2A, 0x54, 0x49, 0x38, 0x33, 0x46, 0x2A, 0x1A, 0x0A, 0x00, 0x6D, 0x65, 0x74, 0x61, 0x63,
    0x61, 0x6C, 0x63, 0x20, 0x73, 0x61, 0x76, 0x65, 0x64, 0x20, 0x70, 0x72, 0x6F, 0x6F, 0x66, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x13, 0x00, 0x0D, 0x00, 0x02, 0x00, 0x15, 0x4D, 0x50, 0x30, 0x30,
    0x30, 0x31, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x84, 0x01,
];

fn ram() -> Var {
    Var::appvar("MP0008", false, &[0xAA, 0xBB, 0xCC])
}

fn archived() -> Var {
    Var {
        version: 3,
        ..Var::appvar("MP06AF", true, &[1, 2, 3, 4, 5, 6, 7, 8])
    }
}

#[test]
fn a_proof_in_ram_is_written_byte_for_byte() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![Var::other("MP0009", 0x05), ram()]);
    let o = fetch(cfg, &Selection::One("MP0008".into()), dir.path(), false);
    o.result.unwrap();
    assert_eq!(dir.names(), ["MP0008.8xv"]);
    assert_eq!(dir.read("MP0008.8xv"), RAM_FILE);
    assert_eq!(o.peer.events, ONE);
    assert_eq!(o.peer.requested(), ["MP0008"]);
    let path = dir.path().join("MP0008.8xv");
    assert_eq!(
        o.stdout,
        format!("fetched MP0008, 5 bytes, to {}\n", path.display())
    );
}

#[test]
fn the_goal_byte_of_a_saved_proof_is_written_as_the_calculator_held_it() {
    for mark in [0xfe, 0xff] {
        let mut data = [0u8; 25];
        data[..5].copy_from_slice(b"MCTP\x01");
        data[11] = mark;
        let dir = TempDir::new();
        let cfg = Calc::with_vars(vec![Var::appvar("MP0008", false, &data)]);
        let o = fetch(cfg, &Selection::One("MP0008".into()), dir.path(), false);
        o.result.unwrap();
        let file = dir.read("MP0008.8xv");
        assert_eq!(file, expected_file("MP0008", 0, false, &data));
        assert_eq!(mc8xv::parse(&file).unwrap().data[11], mark);
    }
}

#[test]
fn an_archived_proof_keeps_its_version_and_flag() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![ram(), archived()]);
    let o = fetch(cfg, &Selection::One("MP06AF".into()), dir.path(), false);
    o.result.unwrap();
    assert_eq!(dir.names(), ["MP06AF.8xv"]);
    assert_eq!(dir.read("MP06AF.8xv"), ARCHIVE_FILE);
    assert_eq!(o.peer.events, ONE);
    assert_eq!(o.peer.requested(), ["MP06AF"]);
    let path = dir.path().join("MP06AF.8xv");
    assert_eq!(
        o.stdout,
        format!("fetched MP06AF, 10 bytes, to {}\n", path.display())
    );
}

#[test]
fn a_content_over_1024_bytes_comes_whole_in_several_raw_packets() {
    for (alloc, raws) in [(0xFA, 9), (0x400, 2)] {
        let dir = TempDir::new();
        let data = pattern(2000);
        let cfg = Calc {
            alloc,
            ..Calc::with_vars(vec![Var::appvar("MP00A0", true, &data)])
        };
        let o = fetch(cfg, &Selection::One("MP00A0".into()), dir.path(), false);
        o.result.unwrap();
        assert_eq!(o.peer.content_raws(), [raws], "raw packets at {alloc:#x}");
        assert_eq!(
            dir.read("MP00A0.8xv"),
            expected_file("MP00A0", 0, true, &data)
        );
        assert!(o.stdout.starts_with("fetched MP00A0, 2002 bytes, to "));
    }
}

#[test]
fn a_content_that_fills_whole_raw_packets_comes_whole() {
    for (alloc, content_len, full, empty) in [
        (0xFA, 994, 4, 5),
        (0xFA, 244, 1, 1),
        (0x400, 2042, 2, 3),
        (0x400, 1018, 1, 1),
    ] {
        assert_eq!((6 + content_len) % alloc, 0);
        for (empty_last_raw, raws) in [(false, full), (true, empty)] {
            let dir = TempDir::new();
            let data = pattern(content_len - 2);
            let cfg = Calc {
                alloc: alloc as u32,
                empty_last_raw,
                ..Calc::with_vars(vec![Var::appvar("MP00A0", false, &data)])
            };
            let o = fetch(cfg, &Selection::One("MP00A0".into()), dir.path(), false);
            o.result.unwrap();
            assert_eq!(
                o.peer.content_raws(),
                [raws],
                "raw packets at {alloc:#x}, empty last {empty_last_raw}"
            );
            assert_eq!(dir.names(), ["MP00A0.8xv"]);
            assert_eq!(
                dir.read("MP00A0.8xv"),
                expected_file("MP00A0", 0, false, &data)
            );
        }
    }
}

#[test]
fn an_appvar_of_size_2_is_an_empty_file() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![Var::appvar("MP0001", false, &[])]);
    let o = fetch(cfg, &Selection::One("MP0001".into()), dir.path(), false);
    o.result.unwrap();
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), EMPTY_FILE);
    let path = dir.path().join("MP0001.8xv");
    assert_eq!(
        o.stdout,
        format!("fetched MP0001, 2 bytes, to {}\n", path.display())
    );
}

#[test]
fn the_fetched_line_says_the_headers_size_and_the_listing_the_listings() {
    let dir = TempDir::new();
    let var = Var {
        listed_size: Some(100),
        ..Var::appvar("MP0001", false, &[1; 6])
    };
    let cfg = Calc::with_vars(vec![var.clone()]);
    let o = fetch(cfg, &Selection::One("MP0001".into()), dir.path(), false);
    o.result.unwrap();
    let path = dir.path().join("MP0001.8xv");
    assert_eq!(
        o.stdout,
        format!("fetched MP0001, 8 bytes, to {}\n", path.display())
    );
    let mut peer = Peer::new(Calc::with_vars(vec![var]));
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    let text = describe(&list_proofs(&mut session).unwrap());
    assert_eq!(text, "MP0001  100 bytes  RAM");
}

#[test]
fn fetch_all_writes_each_proof_in_the_order_listed_and_asks_for_nothing_else() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![
        Var::appvar("MP0008", false, &[1; 6]),
        Var::other("MPABCD", 0x05),
        Var::appvar("MP06AF", true, &[2; 7]),
        Var::appvar("MP0001", false, &[3; 8]),
    ]);
    let o = fetch(cfg, &Selection::All, dir.path(), false);
    o.result.unwrap();
    let mut want = ONE[..6].to_vec();
    for _ in 0..3 {
        want.extend(["reconnect", "negotiate", "ping", "var"]);
    }
    assert_eq!(o.peer.events, want);
    assert_eq!(o.peer.requested(), ["MP0008", "MP06AF", "MP0001"]);
    assert_eq!(dir.names(), ["MP0001.8xv", "MP0008.8xv", "MP06AF.8xv"]);
    assert_eq!(
        dir.read("MP0008.8xv"),
        expected_file("MP0008", 0, false, &[1; 6])
    );
    assert_eq!(
        dir.read("MP06AF.8xv"),
        expected_file("MP06AF", 0, true, &[2; 7])
    );
    assert_eq!(
        dir.read("MP0001.8xv"),
        expected_file("MP0001", 0, false, &[3; 8])
    );
    let lines: Vec<String> = [("MP0008", 8), ("MP06AF", 9), ("MP0001", 10)]
        .iter()
        .map(|(n, size)| {
            let path = dir.path().join(format!("{n}.8xv"));
            format!("fetched {n}, {size} bytes, to {}\n", path.display())
        })
        .collect();
    assert_eq!(o.stdout, lines.concat());
}

#[test]
fn bytes_after_the_variable_in_the_content_are_left_out() {
    let dir = TempDir::new();
    let var = Var {
        trailing: 7,
        ..ram()
    };
    let o = fetch(
        Calc::with_vars(vec![var]),
        &Selection::One("MP0008".into()),
        dir.path(),
        false,
    );
    o.result.unwrap();
    assert_eq!(dir.read("MP0008.8xv"), RAM_FILE);
}

#[test]
fn a_header_without_the_archived_and_version_attributes_gives_a_ram_file_of_version_0() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![archived()]).failing("MP06AF", Fault::OnlySize);
    let o = fetch(cfg, &Selection::One("MP06AF".into()), dir.path(), false);
    o.result.unwrap();
    let data = [1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(
        dir.read("MP06AF.8xv"),
        expected_file("MP06AF", 0, false, &data)
    );
}

#[test]
fn names_the_calculator_pads_with_nul_are_requested_without_the_padding() {
    let dir = TempDir::new();
    let cfg = Calc {
        pad_listing: 2,
        ..Calc::with_vars(vec![ram()])
    };
    let o = fetch(cfg, &Selection::All, dir.path(), false);
    o.result.unwrap();
    assert_eq!(o.peer.requested(), ["MP0008"]);
    assert_eq!(dir.names(), ["MP0008.8xv"]);
}

#[test]
fn overwrite_replaces_the_file() {
    let dir = TempDir::new();
    dir.write("MP0008.8xv", b"old");
    let cfg = Calc::with_vars(vec![ram()]);
    let o = fetch(cfg, &Selection::One("MP0008".into()), dir.path(), true);
    o.result.unwrap();
    assert_eq!(dir.names(), ["MP0008.8xv"]);
    assert_eq!(dir.read("MP0008.8xv"), RAM_FILE);
}

fn listed(vars: Vec<Var>) -> (String, Vec<&'static str>) {
    let mut peer = Peer::new(Calc::with_vars(vars));
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    let proofs = list_proofs(&mut session).unwrap();
    let text = describe(&proofs);
    drop(session);
    (text, peer.events)
}

#[test]
fn proofs_prints_a_line_for_each_in_the_calculators_order() {
    let want = ["negotiate", "ping", "params", "negotiate", "ping", "dir"];
    let (none, events) = listed(vec![Var::other("MP0001", 0x05)]);
    assert_eq!((none.as_str(), events), ("no saved proofs", want.to_vec()));
    let (one, events) = listed(vec![Var::appvar("MP0008", false, &[0; 212])]);
    assert_eq!(
        (one.as_str(), events),
        ("MP0008  214 bytes  RAM", want.to_vec())
    );
    let (several, events) = listed(vec![
        Var::appvar("MP06AF", true, &[0; 1030]),
        Var::other("OTHER", 0x05),
        Var::appvar("MP0008", false, &[0; 212]),
    ]);
    assert_eq!(
        (several.as_str(), events),
        (
            "MP06AF  1032 bytes  archive\nMP0008  214 bytes  RAM",
            want.to_vec()
        )
    );
}

#[test]
fn the_scripted_calculator_refuses_anything_that_writes() {
    for kind in [0x000B, 0x000D, 0xDD00, 0x0006, 0xAA00] {
        let mut peer = Peer::new(Calc::with_vars(vec![ram()]));
        let panicked = catch_unwind(AssertUnwindSafe(|| {
            let mut session = Session::new(&mut peer, Duration::from_secs(120));
            session.begin().unwrap();
            let _ = session.send_virtual(kind, &[], &mut |_| {});
        }))
        .unwrap_err();
        let text = panicked.downcast_ref::<String>().unwrap();
        assert!(text.contains("may only read"), "{kind:#06x}: {text}");
    }
}
