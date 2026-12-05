//! The padding of the trees section is mcpack's contract with lib_scan: a library the packer wrote scans over the
//! groups it pads to the end of a chunk with no status 3. The generated library crosses chunks;
//! the shipped three are read from MC_LIBRARIES.

use crate::scan::*;
use crate::scan_edges::{primed_rig, row_at, row_value};
use crate::scanlib::*;
use crate::support::*;

/// The size of a tree's bytes in a group, its header included.
fn size(t: &Option<mcpack::library::Tree>) -> usize {
    1 + t
        .as_ref()
        .map_or(0, |t| t.nodes.len() + 2 * usize::from(t.nodes.len() > 253))
}

/// The groups the packer padded, as (assertion, padding bytes): the span to the next row less the group's own trees.
fn padded(bytes: &[u8], host: &Host) -> Vec<(usize, usize)> {
    let lib = decoded(bytes).sections.unwrap().trees.unwrap();
    let at = row_at(bytes, host);
    lib.items
        .iter()
        .enumerate()
        .take(lib.items.len() - 1)
        .filter_map(|(m, item)| {
            let own: usize = item.iter().map(size).sum();
            let span = (row_value(bytes, at, m + 1) - row_value(bytes, at, m)) as usize;
            (span > own).then_some((m, span - own))
        })
        .collect()
}

/// Scans the conclusion of each padded group, which compares that group and steps over its
/// padding, at a budget of 200, which `scan_all` asserts ends with no status but 0, 11 and 12, and
/// compares what it finds with the rule's mirror. A padded group that is a syntax axiom is not in
/// the section, so the next one of the library stands in.
fn scanned_whole(bytes: &[u8], what: &str, want: &[(usize, usize)]) {
    let host = Host::of(bytes);
    assert_eq!(padded(bytes, &host), want, "{what}: the padded groups");
    let bound = host.conclusions.len() - 1;
    let mut rig = primed_rig(bytes);
    let mut compared = 0;
    for &(m, _) in want {
        let n = (m..bound)
            .find(|&n| host.order.contains(&(n as u16)))
            .expect("an assertion of the section at or after it");
        let goal = host.conclusions[n].clone().expect("a tree");
        let hits = host.expected(&goal, bound);
        let (found, calls) = rig.scan_all(READER, &goal, Some(&host.arities), bound as u16, 200);
        assert_eq!(found, hits, "{what}: what the scan finds for {n}");
        assert!(found.contains(&(n as u16)), "{what}: {n} fits itself");
        println!(
            "{what}: group {m} (stands in {n}), {calls} calls, {} found",
            found.len()
        );
        compared += 1;
    }
    assert_eq!(compared, want.len());
}

#[test]
fn a_generated_library_with_padded_groups_scans_with_no_status_3() {
    scanned_whole(&scan_library(4300, 0), "generated", &[(982, 5), (2983, 2)]);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn prop_pred_and_ring_scan_with_no_status_3_over_every_assertion() {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    let shipped: [(&str, &[(usize, usize)]); 3] = [
        ("prop", &[(250, 6)]),
        ("pred", &[(1041, 1)]),
        ("ring", &[(213, 19), (1314, 17), (2348, 11), (3259, 25)]),
    ];
    for (name, want) in shipped {
        let bytes = std::fs::read(format!("{dir}/{name}.mclib")).expect("library reads");
        scanned_whole(&bytes, name, want);
    }
}
