use crate::caps::tables;
use crate::host::*;
use crate::proofs::*;
use crate::rig::*;
use crate::state::*;
use crate::support::*;
use mcpack::library::{Library, decode};

/// The budget the header recommends for the idle hook, PW_IDLE_BUDGET in the built image.
pub fn recommended() -> u16 {
    u16::try_from(constant_of(PW.labels, "PW_IDLE_BUDGET")).unwrap()
}

#[test]
fn the_idle_budget_is_the_one_the_pinned_costs_were_measured_at() {
    assert_eq!(recommended(), 24);
}

/// Units of work the header counts for theorem `n`: a hypothesis, a reference and each number or
/// save marker of the proof.
pub fn units(library: &Library, n: usize) -> usize {
    let a = &library.assertions[n];
    a.hypotheses.len() + a.references.len() + a.proof.len()
}

/// The bytes a finished walk defines: the mark and the persistent variables, and every table at
/// the size of its caps, the two columns of the cursor included.
pub fn defined(rig: &mut Rig) -> Vec<(&'static str, Vec<u8>)> {
    let s = Spare::of(rig);
    let l = |name: &str| rig.label(name);
    let take = |from: u16, len: u16| s.0[s.at(from)..s.at(from) + usize::from(len)].to_vec();
    let mut out = vec![("variables", take(l("PW_VARS"), l("PV_SP") - l("PW_VARS")))];
    out.extend(
        tables(rig)
            .into_iter()
            .filter(|&(name, _, _)| name != "variables")
            .map(|(name, at, len)| (name, take(at, len))),
    );
    out
}

/// Fills the bytes the walk borrows, its tables and its variables, with a marker, so a slice that
/// writes nothing leaves the marker and not an earlier walk's table.
pub fn mark_borrowed(rig: &mut Rig) {
    let regions: Vec<(u16, u16)> = tables(rig)
        .into_iter()
        .map(|(_, at, len)| (at, len))
        .collect();
    let vars = rig.label("PW_VARS");
    let vars_size = usize::from(rig.label("PW_VARS_SIZE"));
    let page = rig.m.ram_page(SPARE_PAGE);
    for (at, len) in regions {
        let from = usize::from(at - 0xC000);
        page[from..from + usize::from(len)].fill(MARK);
    }
    let from = usize::from(vars - 0xC000);
    page[from..from + vars_size].fill(MARK);
}

pub fn expected_mores(units: usize, budget: u16) -> usize {
    units.div_ceil(usize::from(budget)) - 1
}

/// Every theorem of `bytes` walked cut with each budget, against the walk with no cut.
pub fn cut_equals_uncut(name: &str, bytes: &[u8], budgets: &[u16], every: usize) -> usize {
    let library = decode(bytes).unwrap();
    let tc = provable(bytes).unwrap();
    let mut done = 0;
    let mut rig = opened(bytes);
    for (n, a) in library.assertions.iter().enumerate().step_by(every) {
        rig.seed_result();
        mark_borrowed(&mut rig);
        let uncut = rig.shape(n as u16, tc);
        let (status, block, table) = (uncut.status(), rig.result_bytes(), defined(&mut rig));
        for &budget in budgets {
            rig.seed_result();
            mark_borrowed(&mut rig);
            let (got, mores) = rig.sliced(n as u16, tc, budget);
            assert_eq!(got, status, "{name}: {} at {budget}", a.label);
            assert_eq!(rig.result_bytes(), block, "{name}: {}: the block", a.label);
            if status == ST_OK {
                assert_eq!(
                    mores,
                    expected_mores(units(&library, n), budget),
                    "{name}: {} at {budget}: how often it said more",
                    a.label
                );
                assert_eq!(defined(&mut rig), table, "{name}: {} at {budget}", a.label);
                done += 1;
            } else {
                assert_eq!(mores, 0, "{name}: {}: a refusal before the walk", a.label);
            }
        }
    }
    done
}

#[test]
fn a_walk_cut_into_slices_leaves_the_bytes_the_uncut_walk_leaves() {
    let bytes = fixture();
    let done = cut_equals_uncut("fixture", &bytes, &[1, 2, 7, recommended()], 1);
    assert_eq!(done, 4 * 8);
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn every_theorem_of_ring_cut_into_slices_equals_the_uncut_walk() {
    let bytes = crate::libs::shipped("ring");
    let done = cut_equals_uncut("ring", &bytes, &[1, 2, 7, recommended()], 1);
    assert_eq!(done, 4 * 3049);
}

/// The units of an exit's proof read from the bytes of the format: the hypotheses, the references
/// and each number or save marker.
fn units_of_bytes(bytes: &[u8], n: u16) -> usize {
    let l = layout(bytes, usize::from(n));
    let (mut at, mut entries) = (l.proof, 0);
    while at < l.proof + l.plen {
        at += if (0xF0..0xFF).contains(&bytes[at]) {
            2
        } else {
            1
        };
        entries += 1;
    }
    l.nhyps + l.nrefs + entries
}

/// A refusal met in a later slice gives the status the uncut walk gives, and writes no block.
#[test]
fn each_refusal_met_in_a_later_slice_gives_the_status_of_the_uncut_walk() {
    let mut statuses = std::collections::BTreeSet::new();
    let mut cut = Vec::new();
    for e in exits() {
        for budget in [1u16, 2, 7, recommended()] {
            let mut rig = rigged(&e, 0, 0x81, false);
            rig.seed_result();
            let tc = provable(&e.bytes).unwrap();
            let mut regs = regs_with(e.n, tc, budget);
            regs.de = e.block;
            let mut out = rig.call(SHAPE, regs);
            let mut mores = 0;
            while out.status() == MORE {
                regs.bc = budget;
                out = rig.call(MORE_ENTRY, regs);
                mores += 1;
            }
            assert_eq!(out.status(), e.status, "{} at {budget}", e.name);
            if e.status != ST_OK && e.block == BLOCK {
                assert_eq!(rig.result_bytes(), [MARK; 8], "{}: the block", e.name);
            }
            statuses.insert(e.status);
            if !reaches_session(e.name) {
                assert_eq!(mores, 0, "{}: refused before any unit", e.name);
            } else if e.status != ST_OK {
                let units = units_of_bytes(&e.bytes, e.n);
                cut.push((e.name, budget, units, mores));
            }
        }
    }
    for &(name, budget, units, mores) in &cut {
        assert!(
            mores <= expected_mores(units, budget),
            "{name} at {budget}: {mores} against {units} units"
        );
        if units > usize::from(budget) {
            assert!(mores >= 1, "{name} at {budget}: no slice came before it");
        }
    }
    let longer = cut
        .iter()
        .filter(|&&(_, budget, units, _)| units > usize::from(budget))
        .count();
    assert_eq!(
        cut.len(),
        18 * 4,
        "exits that refuse in a session, at 4 budgets"
    );
    assert_eq!(longer, 47, "refusals of a proof longer than the budget");
    assert_eq!(statuses.len(), 21);
}
