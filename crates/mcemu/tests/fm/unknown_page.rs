//! A refused call compared against the whole spare page: every byte written or changed outside the
//! regions a session of that entry always writes fails.

use crate::putwatch::*;
use crate::putwatch_put::load_temps;
use crate::rig::*;
use crate::support::*;

/// What a put refused for a symbol or a token that is too wide may write, which is what every put
/// of `tokens` tokens writes before it can refuse: the session's, the counters it moves and puts
/// back, fv_gen, a load's temporaries and the unknowns' buffer, the header slot and the records
/// it wrote past the used ones, and the width cache with the glyph copy a measure patches.
pub fn put_regions(fm: &mut Fm, tokens: usize) -> Vec<Region> {
    let nw = u16::from(fm.memory("FV_NW", 1)[0]);
    let tokp = fm.word("FV_TOKP");
    [
        session(fm),
        load_temps(fm, true),
        vec![
            var(fm, "FV_NTOK", 2),
            var(fm, "FV_TOKP", 2),
            var(fm, "FV_GEN", 1),
            var(fm, "FV_UB", 5),
            spot("the header slot", fm.rig.label("FM_HDR") + 8 * nw, 8),
            spot("the records", tokp, 4 * tokens),
            var(fm, "FM_SYMW", 0x100),
            var(fm, "FM_SYMF", 0x100),
            glyph_copy(fm),
        ],
    ]
    .concat()
}

/// Calls `target` with the page snapshotted after staging and before the call, and fails on a byte
/// of it that was written or differs after, outside `allowed`.
pub fn called(fm: &mut Fm, target: &str, regs: Regs, allowed: &[Region], what: &str) -> Out {
    let w = watch(fm, callers()[0], target, regs);
    assert_no_stray(&w, fm, allowed, what);
    w.out
}

/// What a refused fm_nodes may write: the session's, the tree reader's variables, its tables of the
/// tree's nodes and its copy of the tokens in FM_SCRATCH, and the rows of the node planes from the first one past those in use,
/// where a table is built before it is counted.
pub fn nodes_regions(fm: &mut Fm) -> Vec<Region> {
    let used = fm.word("FV_NUSED");
    let planes = ["FM_FIRST", "FM_LAST", "FM_DEPTH", "FM_FOLDS"].map(|p| {
        spot(
            p,
            fm.rig.label(p) + used,
            usize::from(fm.rig.label("FM_PLANE") - used),
        )
    });
    let vars = [
        ("FV_NP", 2),
        ("FV_SRC", 3),
        ("FV_TOTAL", 1),
        ("FV_CUR", 1),
        ("FV_TS", 3),
        ("FV_TL", 2),
        ("FV_TLEFT", 2),
        ("FV_TP", 2),
        ("FV_TC", 1),
        ("FV_TI", 1),
        ("FV_PILE", 2),
        ("FV_TMP", 1),
        ("FV_THEN", 2),
        ("FV_WALK", 1),
        ("FV_UM", 1),
        ("FM_SCRATCH", 0x100),
        ("FM_TLEN", 0x100),
        ("FM_TCNT", 0x100),
        ("FM_TSIZE", 0x100),
        ("FM_PILE", 0x100),
    ]
    .map(|(n, l)| var(fm, n, l));
    [session(fm), planes.to_vec(), vars.to_vec()].concat()
}

/// A refused fm_nodes on the selected statement, as `called` runs it.
pub fn nodes_called(fm: &mut Fm, what: &str) -> Out {
    let allowed = nodes_regions(fm);
    called(fm, "FM_NODES", Regs::default(), &allowed, what)
}
