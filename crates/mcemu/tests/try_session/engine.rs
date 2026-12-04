//! The engine on the kernel page, in the built app: a start and a close against the model, the
//! writes of each call, and what a call leaves of the machine.

use crate::app::{Built, DATA_PAGE, KERNEL_PAGE, around};
use crate::mirror::Mirror;
use crate::model_state::same_session;
use crate::rig::*;
use crate::state::State;
use crate::support::{pack_all, parse};
use mcedit::{Catalog, Trial};
use mcpack::mm::Grammar;
use std::sync::OnceLock;

pub const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${
  idi.1 $e |- ph $.
  idi $p |- ph $= idi.1 $.
$}
";

pub fn fixture() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-engine", &pack_all(&parse(SRC))))
}

/// The model's session on theorem `label`, finish off, and the engine's number for it.
pub struct Model<'a> {
    pub trial: Trial<'a>,
    pub mirror: &'a Mirror<'a>,
    pub number: u16,
}

/// Runs `body` with the model's catalog and mirror of the library `src`.
pub fn with_model<R>(src: &str, label: &str, body: impl FnOnce(Model) -> R) -> R {
    let db = parse(src);
    let bytes = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let crc = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let catalog = Catalog::new(&db, &grammar, crc);
    let mirror = Mirror::new(&db, catalog.clone(), &bytes);
    let id = db.find(label).unwrap();
    let mut trial = Trial::start(catalog, id).unwrap();
    trial.set_finish(false);
    let number = mirror.number(label) as u16;
    body(Model {
        trial,
        mirror: &mirror,
        number,
    })
}

#[test]
fn a_start_and_a_close_leave_the_state_the_model_has_with_the_workspace_below_c000_and_across_it() {
    for base in [WS_BELOW, WS_ACROSS] {
        with_model(SRC, "idi", |mut model| {
            let mut eg = Eg::new(fixture(), base);
            assert_eq!(
                eg.call("eg_start", 0xA5, model.number, false, false)
                    .status(),
                0
            );
            let at_start = State::read(&mut eg);
            same_session(&at_start, &model.trial, model.mirror, "after the start");
            assert_eq!(at_start.goals(), 1, "the conclusion is the one goal");
            assert_eq!(at_start.goal(0).state, 0, "and it is open");
            let hyp = model.trial.session().hypotheses()[0].0;
            assert_eq!(eg.call("eg_close", 0, 0, false, false).status(), 0);
            model.trial.close(0, hyp).unwrap();
            let after = State::read(&mut eg);
            same_session(&after, &model.trial, model.mirror, "after the close");
            assert_eq!(
                after.goal(0).state,
                2,
                "the goal is closed with the hypothesis"
            );
            assert_eq!(after.byte("V_NOPEN"), 0, "and none is open");
        });
    }
}

/// The regions a call of the engine may write, by the label file of the build under test.
fn may_write(built: &Built, base: u16) -> Vec<(u16, usize)> {
    let at = |name: &str| built.label(name);
    let size = |name: &str| built.label(name) as usize;
    vec![
        (base, k("EG_SIZE")),
        (at("EG_FIXED"), size("EG_FIXED_SIZE")),
        (at("LIB_STATE"), size("LIB_STATE_SIZE")),
        (at("FAR_VARS"), size("FAR_VARS_SIZE")),
        (at("LIB_BOUNCE"), size("LIB_BOUNCE_SIZE")),
        (STACK_TOP - STACK_ROOM, usize::from(STACK_ROOM)),
    ]
}

fn inside(regions: &[(u16, usize)], addr: u16) -> Option<usize> {
    regions
        .iter()
        .position(|&(at, len)| (at..at + len as u16).contains(&addr))
}

/// The flat offset of a bank A address on flash page `page`, as `Write::pc_physical` counts.
fn physical(page: u8, addr: u16) -> u32 {
    u32::from(page) * 0x4000 + u32::from(addr - 0x4000)
}

#[test]
fn a_call_writes_only_the_workspace_the_fixed_block_the_readers_state_and_the_stack_and_leaves_the_machine_as_it_was()
 {
    let built = fixture();
    let engine = physical(KERNEL_PAGE, built.label("eg_begin"))
        ..physical(KERNEL_PAGE, built.label("eg_end"));
    let data = physical(DATA_PAGE, 0x4000)..physical(DATA_PAGE, 0x7FFF);
    let fm = built.label("FM_SCRATCH");
    let fm_end = fm + built.label("FM_SCRATCH_SIZE");
    let (mut base_words, mut item_bytes, mut interrupts) = (0, 0, 0);
    for base in [WS_BELOW, WS_ACROSS] {
        for ei in [false, true] {
            with_model(SRC, "idi", |model| {
                let mut eg = Eg::new(built, base);
                let regions = may_write(built, base);
                let before = (eg.caller.m().in_port(5), eg.caller.m().in_port(7));
                assert_eq!(before, (0, 0x81), "the app's own banks at rest");
                for (entry, a, hl) in [("eg_start", 0xA5, model.number), ("eg_close", 0, 0)] {
                    let back = eg.call(entry, a, hl, ei, true);
                    assert_eq!(back.status(), 0, "{entry}");
                    assert!(
                        !back.writes.is_empty(),
                        "{entry} wrote nothing: the watch did not arm"
                    );
                    let strays: Vec<u16> = back
                        .writes
                        .iter()
                        .map(|w| w.addr)
                        .filter(|&a| inside(&regions, a).is_none())
                        .collect();
                    assert!(
                        strays.is_empty(),
                        "{entry} at {base:04X}: stray writes {strays:04X?}"
                    );
                    for w in back
                        .writes
                        .iter()
                        .filter(|w| (fm..fm_end).contains(&w.addr))
                    {
                        let eg_fixed = built.label("EG_FIXED");
                        let sized = eg_fixed + built.label("EG_FIXED_SIZE");
                        assert!(
                            (eg_fixed..sized).contains(&w.addr),
                            "{entry}: a write at {:04X} in FM_SCRATCH outside the fixed block",
                            w.addr
                        );
                        let by_engine = engine.contains(&w.pc_physical);
                        let by_reader = data.contains(&w.pc_physical);
                        assert!(
                            by_engine || (by_reader && w.addr >= eg_fixed + 2),
                            "{entry}: {:04X} written by pc {:04X} (physical {:X})",
                            w.addr,
                            w.pc,
                            w.pc_physical
                        );
                        if w.addr < eg_fixed + 2 {
                            base_words += 1;
                        } else {
                            item_bytes += 1;
                        }
                    }
                    assert_eq!(
                        back.ports,
                        (before.0, KERNEL_PAGE, before.1),
                        "{entry}: ports 5, 6 and 7 as at entry"
                    );
                    assert_eq!(
                        back.regs.iff1,
                        u8::from(ei),
                        "{entry}: interrupts as at entry"
                    );
                    interrupts += back.interrupts;
                }
            });
        }
    }
    assert!(
        base_words > 0 && item_bytes > 0,
        "the engine wrote its base and the reader its item"
    );
    assert!(
        interrupts > 0,
        "an interrupt was taken during a call with them on"
    );
}

/// Starts theorem `number` on the engine in `built` and on the model, closes goal 0 with
/// hypothesis `hyp` on both, and compares the whole state after each.
fn start_then_close(
    built: &'static Built,
    mirror: &Mirror,
    mut trial: Trial,
    number: u16,
    base: u16,
) {
    let mut eg = Eg::new(built, base);
    assert_eq!(eg.call("eg_start", 0xA5, number, false, false).status(), 0);
    same_session(&State::read(&mut eg), &trial, mirror, "after the start");
    let hyps = trial.session().hypotheses().to_vec();
    let at = (0..hyps.len()).find(|&i| {
        let m = trial.mark();
        let ok = trial.close(0, hyps[i].0).is_ok();
        trial.rollback(m);
        ok
    });
    let status = eg
        .call("eg_close", 0, at.unwrap_or(0) as u16, false, false)
        .status();
    match at {
        Some(i) => {
            trial.close(0, hyps[i].0).unwrap();
            assert_eq!(status, 0, "the engine takes the close the model takes");
        }
        None => assert_ne!(status, 0, "the engine refuses the close the model refuses"),
    }
    same_session(&State::read(&mut eg), &trial, mirror, "after the close");
    let catalog = trial.catalog().clone();
    let accepted = (0..catalog.assertion_count().min(400)).find(|&j| {
        let m = trial.mark();
        let ok = trial.session().goal_count() > 0
            && trial.apply(0, catalog.assertion(j).unwrap()).is_ok();
        trial.rollback(m);
        ok
    });
    if let Some(j) = accepted {
        trial.apply(0, catalog.assertion(j).unwrap()).unwrap();
        assert_eq!(
            eg.call("eg_apply", 0, j as u16, false, false).status(),
            0,
            "apply {j}"
        );
        same_session(&State::read(&mut eg), &trial, mirror, "after an apply");
        assert!(State::read(&mut eg).goals() > 1, "the apply made goals");
    }
}

#[test]
#[ignore = "needs the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib and the sources>"]
fn a_start_and_a_close_on_a_theorem_of_each_shipped_library_leave_the_state_the_model_has() {
    let dir = std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries");
    for name in ["prop", "pred", "ring"] {
        let src = std::fs::read_to_string(format!("{dir}/{name}.mm")).unwrap();
        let bytes = std::fs::read(format!("{dir}/{name}.mclib")).unwrap();
        let db = mcpack::mm::parse(src.into_bytes()).unwrap();
        let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
        let crc = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let catalog = Catalog::new(&db, &grammar, crc);
        let mirror = Mirror::new(&db, catalog.clone(), &bytes);
        let found = (0..catalog.assertion_count()).find_map(|n| {
            let mut t = Trial::start(catalog.clone(), catalog.assertion(n)?).ok()?;
            t.set_finish(false);
            Some((n, t))
        });
        let (n, trial) = found.unwrap_or_else(|| panic!("{name} has a theorem the model starts"));
        let built = around(&format!("try-ship-{name}"), &bytes);
        for base in [WS_BELOW, WS_ACROSS] {
            let (db2, bytes2) = (&db, &bytes);
            let _ = (db2, bytes2);
            let trial = Trial::start(catalog.clone(), catalog.assertion(n).unwrap()).unwrap();
            let mut trial = trial;
            trial.set_finish(false);
            start_then_close(built, &mirror, trial, n as u16, base);
        }
        let _ = trial;
        println!("{name}: theorem {n} started and closed on the Z80 as on the model");
    }
}
