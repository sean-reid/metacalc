//! The stack of the engine calls in the Hyps view over every theorem of ring: for each theorem Try is entered on a new
//! proof, the Hyps view drawn, and the deepest write inside each engine call (the stub of page 4 it came in by) read from
//! the writes to the stack, on the stub OS and, ignored, on the reference OS 2.43.

use crate::built::shipped;
use crate::mirror::Mirror;
use crate::page_labels::tables_of;
use crate::rig::*;
use crate::screen::*;
use crate::stack_chain::*;
use crate::vars_rig::os_name;
use mcedit::Catalog;
use mcpack::mm::{self, Grammar};
use std::collections::BTreeMap;

/// The theorems of ring with the number the library gives each.
fn theorems() -> Vec<(String, u16)> {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES");
    let src = std::fs::read_to_string(format!("{dir}/ring.mm")).expect("the source");
    let bytes = std::fs::read(format!("{dir}/ring.mclib")).expect("the library");
    let db = mm::parse(src.into_bytes()).expect("parses");
    let grammar = Grammar::new(&db, &[("|-", "wff")]).expect("grammar");
    let crc = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let catalog = Catalog::new(&db, &grammar, crc);
    let mirror = Mirror::new(&db, catalog, &bytes);
    db.theorems()
        .map(|t| {
            let label = db.stmt(t).label.clone();
            let n = mirror.number(&label) as u16;
            (label, n)
        })
        .collect()
}

/// The deepest an engine call went across the sweep: the bytes, the theorems that reached it and the chain at the first.
pub struct Deepest {
    pub bytes: u16,
    pub theorems: Vec<String>,
    pub chain: Chain,
}

pub struct Swept {
    pub opened: usize,
    pub refused: Vec<String>,
    pub by_stub: BTreeMap<String, Deepest>,
    /// How many theorems reached each depth in eg_resolve and in eg_hyp.
    pub spread: BTreeMap<String, BTreeMap<u16, usize>>,
}

pub fn sweep(real: bool, every: usize) -> Swept {
    let built = shipped("ring");
    let tables = tables_of(built);
    let pages = Pages::of(built);
    let mut c = caller_on(built, real);
    c.watch = (STACK_TOP - STACK_ROOM, STACK_ROOM);
    let mut out = Swept {
        opened: 0,
        refused: Vec::new(),
        by_stub: BTreeMap::new(),
        spread: BTreeMap::new(),
    };
    for (label, n) in theorems().into_iter().step_by(every) {
        let at = put_frame(&mut c, n);
        stub(&mut c, "try_enter_far", 0xA5, at, false);
        if frame_bytes(&mut c, at)[..2] != [KIND_TRY, 0] || frame_bytes(&mut c, at)[4] != 1 {
            out.refused.push(label);
            continue;
        }
        out.opened += 1;
        assert_eq!(
            stub(&mut c, "try_key_far", KEY_F2, at, false).status(),
            REDRAW
        );
        let draw = stub(&mut c, "try_draw_far", 0xA5, at, false);
        for (stub_name, chain) in deepest_in_calls(&draw, &tables, &pages) {
            *out.spread
                .entry(stub_name.clone())
                .or_default()
                .entry(chain.bytes)
                .or_default() += 1;
            let bytes = chain.bytes;
            match out.by_stub.get_mut(&stub_name) {
                Some(best) if bytes == best.bytes => best.theorems.push(label.clone()),
                Some(best) if bytes < best.bytes => {}
                _ => {
                    let theorems = vec![label.clone()];
                    out.by_stub.insert(
                        stub_name,
                        Deepest {
                            bytes,
                            theorems,
                            chain,
                        },
                    );
                }
            }
        }
        stub(&mut c, "try_key_far", KEY_CLEAR, at, false);
        assert_eq!(
            stub(&mut c, "try_key_far", KEY_CLEAR, at, false).status(),
            POP
        );
    }
    out
}

fn report(real: bool) {
    let swept = sweep(real, 1);
    println!(
        "RING {}: all {} theorems, {} opened, {} refused: {:?}",
        os_name(real),
        swept.opened + swept.refused.len(),
        swept.opened,
        swept.refused.len(),
        swept.refused
    );
    for (stub_name, d) in &swept.by_stub {
        println!(
            "RING {} {stub_name}: deepest {} bytes, {} theorems, first {}, spread {:?}; {}",
            os_name(real),
            d.bytes,
            d.theorems.len(),
            d.theorems[0],
            swept.spread[stub_name],
            d.chain.line()
        );
    }
    assert_eq!(
        (swept.opened, swept.refused.len()),
        (3049, 2),
        "the theorems of ring"
    );
    let spread = |stub: &str, depths: &[(u16, usize)]| {
        let want: BTreeMap<u16, usize> = depths.iter().copied().collect();
        assert_eq!(
            swept.spread[stub], want,
            "{stub}: the theorems at each depth"
        );
    };
    spread("tyf_eg_goal", &[(16, 3049)]);
    spread("tyf_eg_hyp", &[(20, 1597)]);
    spread("tyf_eg_resolve", &[(22, 1452), (28, 1597)]);
    spread("tyf_try_tokens", &[(26, 1451), (28, 24), (32, 1574)]);
    let d = &swept.by_stub["tyf_try_tokens"];
    assert_eq!((d.bytes, d.theorems[0].as_str()), (32, "mp2"));
    assert_eq!(
        d.chain.crossings(),
        ["entry>try", "try>reader"],
        "the builder's crossing is open at its deepest"
    );
    assert!(
        d.chain.deepest.starts_with("reader:"),
        "the builder is deepest inside the reader"
    );
    for (stub, bytes, first) in [
        ("tyf_eg_goal", 16, "mp2"),
        ("tyf_eg_hyp", 20, "mp2"),
        ("tyf_eg_resolve", 28, "mp2"),
    ] {
        let d = &swept.by_stub[stub];
        assert_eq!((d.bytes, d.theorems[0].as_str()), (bytes, first), "{stub}");
        assert_eq!(
            d.chain.crossings(),
            ["entry>try", "try>kernel"],
            "{stub}: the engine's crossing is open at its deepest"
        );
        assert!(
            d.chain.deepest.starts_with("kernel:"),
            "{stub}: deepest inside the engine"
        );
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding ring.mclib and ring.mm>"]
fn the_engine_calls_of_the_hyps_view_are_as_deep_over_every_theorem_of_ring_stub() {
    report(false);
}

#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding ring.mclib and ring.mm>"]
fn the_engine_calls_of_the_hyps_view_are_as_deep_over_every_theorem_of_ring_real() {
    report(true);
}
