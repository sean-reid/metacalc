//! A library damaged after the walk read it: pw_goal reads a record, a reference or a tree again
//! and refuses each fault with the reader's status, writing nothing outside its own variables.

use crate::goal::*;
use crate::goalfaults::*;
use crate::goalwatch::watched;
use crate::proofs::*;
use crate::rig::*;
use crate::statement::Context;
use crate::support::*;
use mcpack::library::decode;

fn bad() -> u8 {
    constant_of(PW_KERNEL.labels, "LIB_ERR_BAD") as u8
}

/// A rig walked over the fixture's library, then given the library with `change` applied.
fn damaged(change: impl FnOnce(&mut Vec<u8>, &Context, &Fixture)) -> (Rig, Fixture) {
    let f = faulty(|_, _| {});
    let library = decode(&f.bytes).unwrap();
    let ctx = Context::new(&library);
    let patched = edited(&f.bytes, |b| change(b, &ctx, &f));
    assert_ne!(patched, f.bytes, "the library is damaged");
    let mut rig = f.rig();
    rig.load(&patched);
    (rig, f)
}

fn refused(rig: &mut Rig, g: u8, what: &str) -> u8 {
    watched(rig, GOAL, goal_regs(g, 0), what).status()
}

fn directory_entry(bytes: &[u8], n: usize) -> usize {
    get32(bytes, 16) as usize + 4 * n
}

/// Where the reference that names ax-1 lies in theorem tf's list.
fn reference_to_ax1(bytes: &[u8], f: &Fixture) -> usize {
    let l = layout(bytes, f.n);
    (0..l.nrefs)
        .map(|i| l.refs_count + 2 + 2 * i)
        .find(|&at| get16(bytes, at) == f.ax1)
        .expect("tf names ax-1")
}

fn undamaged(f: &Fixture, g: u8) {
    assert_eq!(
        refused(&mut f.rig(), g, "undamaged"),
        0,
        "the goal before it is damaged"
    );
}

#[test]
fn a_directory_entry_with_a_high_byte_is_refused_as_a_bad_library() {
    let (mut rig, f) = damaged(|b, _, f| {
        let at = directory_entry(b, f.ax1) + 3;
        assert_eq!(b[at], 0, "the entry's fourth byte");
        b[at] = 1;
    });
    undamaged(&f, f.goal);
    assert_eq!(refused(&mut rig, f.goal, "the fourth byte"), bad());
}

#[test]
fn a_reference_past_the_library_is_refused_before_its_limit_is_set() {
    let (mut rig, f) = damaged(|b, _, f| {
        let at = reference_to_ax1(b, f);
        b[at..at + 2].copy_from_slice(&0x7FFFu16.to_le_bytes());
    });
    let lim = rig.label("PV_LIM");
    assert_eq!(refused(&mut f.rig(), f.goal, "undamaged"), 0);
    let mut clean = f.rig();
    refused(&mut clean, f.goal, "undamaged");
    let want = spare_get(&mut clean, lim, 2);
    assert_eq!(refused(&mut rig, f.goal, "the reference"), bad());
    assert_eq!(
        spare_get(&mut rig, lim, 2),
        want,
        "the limit of the last record read"
    );
}

#[test]
fn a_record_whose_hypothesis_count_is_the_first_byte_past_the_library_is_refused_before_it_is_read()
{
    let (mut rig, f) = damaged(|b, _, f| {
        let len = b.len();
        let at = directory_entry(b, f.ax1);
        b[at..at + 3].copy_from_slice(&((len - 3) as u32).to_le_bytes()[..3]);
        b[len - 2] = 1;
    });
    undamaged(&f, f.goal);
    assert_eq!(refused(&mut rig, f.goal, "the count past the end"), bad());
    let (nh, nf) = (rig.label("PT_NH"), rig.label("PT_NF"));
    assert_eq!(
        spare_get(&mut rig, nh, 1),
        [2],
        "wi's hypothesis count, the last record read"
    );
    assert_eq!(spare_get(&mut rig, nf, 1), [2], "wi's float count");
}

#[test]
fn a_tree_whose_long_length_wraps_the_address_is_refused_and_not_read_from_where_it_lands() {
    let (mut rig, f) = damaged(|b, ctx, f| {
        let (hdr, _, _) = stored_tree(b, ctx, f.n, 0);
        let (earlier, _, _) = conclusion_tree(b, ctx, f.ax1);
        assert!(
            earlier + 0x4000 > hdr + 3 && earlier < hdr,
            "both headers lie in one page"
        );
        let skip = (0x10000 - (hdr + 3 - earlier)) as u16;
        b[hdr] = 0xFF;
        b[hdr + 1..hdr + 3].copy_from_slice(&skip.to_le_bytes());
    });
    undamaged(&f, f.root);
    assert_eq!(
        refused(&mut rig, f.root, "the first hypothesis's tree"),
        bad()
    );
}

#[test]
fn a_step_number_one_past_the_references_is_refused_as_a_bad_step() {
    let f = faulty(|_, _| {});
    let table = crate::host::mirror(&decode(&f.bytes).unwrap(), &f.bytes, f.n).unwrap();
    let l = layout(&f.bytes, f.n);
    let past = 3 + l.nrefs as u8;
    let proof_at = 0x8000 | (l.proof & 0x3FFF) as u16;
    let at = l.proof + usize::from(table.rows[usize::from(f.goal)].step - proof_at);
    assert_eq!(
        f.bytes[at],
        3 + 1,
        "the goal's step names ax-1, the second reference"
    );
    assert_eq!(l.nrefs, 3);
    let (mut rig, f) = damaged(|b, _, _| b[at] = past);
    undamaged(&f, f.goal);
    assert_eq!(refused(&mut rig, f.goal, "the step"), STEP);
}

#[test]
fn a_run_that_ends_at_the_proofs_end_is_not_a_bad_step_and_one_past_it_is() {
    let f = faulty(|_, _| {});
    for (past, want) in [(0u16, None), (1, Some(STEP))] {
        let mut rig = f.rig();
        let (fend, pend) = (rig.label("PW_FEND"), rig.label("PV_PEND"));
        let end = u16::from_le_bytes(spare_get(&mut rig, pend, 2).try_into().unwrap()) + past;
        let at = fend + 2 * u16::from(f.goal);
        spare_put(&mut rig, at, &end.to_le_bytes());
        assert_eq!(spare_get(&mut rig, at, 2), end.to_le_bytes(), "the end");
        let status = refused(&mut rig, f.goal, "the end");
        println!("float end at the proof's end + {past}: status {status}");
        match want {
            Some(w) => assert_eq!(status, w, "a run that ends one past the proof"),
            None => assert_ne!(status, STEP, "a run that ends at the proof's end"),
        }
    }
}

#[test]
fn a_reference_of_16386_is_refused_without_reading_record_2() {
    let (mut rig, f) = damaged(|b, _, f| {
        let at = reference_to_ax1(b, f);
        b[at..at + 2].copy_from_slice(&0x4002u16.to_le_bytes());
    });
    undamaged(&f, f.goal);
    assert_eq!(refused(&mut rig, f.goal, "the reference"), bad());
    let nh = rig.label("PT_NH");
    assert_eq!(
        spare_get(&mut rig, nh, 1),
        [2],
        "wi's hypothesis count, not ax-mp's 4"
    );
}

#[test]
fn a_float_whose_record_entry_is_no_float_any_more_is_refused_as_a_goal_argument() {
    let (mut rig, f) = damaged(|b, _, f| {
        let l = layout(b, f.n);
        assert_eq!(b[l.hyps + 2], 0, "the second hypothesis, the float q");
        b[l.hyps + 2] = 1;
    });
    undamaged(&f, f.goal);
    assert_eq!(refused(&mut rig, f.goal, "the entry"), 63);
}

#[test]
fn a_tree_store_pointer_one_past_the_store_is_refused_as_full() {
    let f = faulty(|_, _| {});
    let mut rig = f.rig();
    let (tre, trees, size) = (
        rig.label("FV_TRE"),
        rig.label("FM_TREES"),
        rig.label("FM_TREES_SIZE"),
    );
    for (at, want) in [(trees + size, 53), (trees + size + 1, 53)] {
        let mut rig = f.rig();
        spare_put(&mut rig, tre, &at.to_le_bytes());
        assert_eq!(spare_get(&mut rig, tre, 2), at.to_le_bytes(), "the pointer");
        assert_eq!(
            refused(&mut rig, f.root, "the pointer"),
            want,
            "fv_tre at {at:#x}"
        );
    }
    let _ = &mut rig;
}

#[test]
fn a_generation_byte_changed_with_fms_is_not_a_stranger_but_the_sum_covers_it() {
    let f = faulty(|_, _| {});
    let (gen_at, fm_gen) = (f.rig().label("PG_GEN"), f.rig().label("FV_GEN"));
    for (both, want) in [(false, 48), (true, 48)] {
        let mut rig = f.rig();
        let mut out = watched(&mut rig, GOAL, goal_regs(f.goal, 1), "start");
        assert_eq!(out.status(), 45, "a cut build");
        let was = spare_get(&mut rig, gen_at, 1)[0];
        assert_eq!(spare_get(&mut rig, fm_gen, 1)[0], was, "the generation");
        let new = was.wrapping_add(1);
        spare_put(&mut rig, fm_gen, &[new]);
        if both {
            spare_put(&mut rig, gen_at, &[new]);
        }
        out = watched(&mut rig, GOAL_MORE, more_regs(1), "the continue");
        assert_eq!(out.status(), want, "both changed: {both}");
    }
}
