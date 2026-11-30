//! A walk begun with the kernel's ready mark held by something else leaves a mark that a failed
//! kernel_init, which leaves 0, does not. A find after such a kernel_init, whose cache clear
//! writes over the walk's tables, must be refused.

use crate::proofs::*;
use crate::rig::*;
use crate::support::*;
use mcemu::Machine;

const NO_TABLE: u8 = 48;

fn mark(rig: &mut Rig) -> u16 {
    let at = usize::from(rig.label("KV_READY") - 0xC000);
    let page = rig.m.ram_page(SPARE_PAGE);
    u16::from_le_bytes([page[at], page[at + 1]])
}

#[test]
fn a_find_after_a_kernel_init_that_failed_late_is_refused_not_answered_from_cleared_tables() {
    let bytes = packed(&multi_source(1100));
    let tc = provable(&bytes).unwrap();
    let n = mcpack::library::decode(&bytes)
        .unwrap()
        .assertions
        .iter()
        .rposition(|a| a.label.starts_with("mp"))
        .unwrap() as u16;
    let interrupted = constant_of(PW_KERNEL.labels, "ST_INTERRUPTED") as u8;
    let mut rig = Rig::with_image(PW_KERNEL);
    rig.load(&bytes);
    rig.open_ok();
    assert_eq!(rig.kernel_init(), 0);
    rig.seed_result();
    assert_eq!(rig.sliced(n, tc, 0).0, ST_OK);
    let own = constant_of(PW_KERNEL.labels, "PW_MARK_OWN") as u16;
    assert_eq!(
        mark(&mut rig),
        own,
        "a walk over the kernel's mark leaves its own"
    );
    rig.seed_find();
    let before = rig.find(1);
    assert_eq!(before.status(), 0);
    let table = rig.find_bytes();
    assert!(found(&table).by != 0, "a goal with an assertion");
    let tables = (rig.label("PW_STEP"), rig.label("PW_STACK_TOP"));
    let kept = |rig: &mut Rig| {
        let page = rig.m.ram_page(SPARE_PAGE);
        page[usize::from(tables.0 - 0xC000)..usize::from(tables.1 - 0xC000)].to_vec()
    };
    let walked = kept(&mut rig);
    rig.m.press_key(Machine::KEY_ON);
    assert_eq!(rig.kernel_init(), interrupted);
    let changed = walked
        .iter()
        .zip(kept(&mut rig))
        .filter(|(a, b)| *a != b)
        .count();
    println!("the failed kernel_init changed {changed} bytes of the walk's tables");
    assert!(changed > 0, "its cache clear wrote over the tables");
    assert_eq!(mark(&mut rig), 0, "the failed init leaves 0 too");
    rig.m.release_key(Machine::KEY_ON);
    rig.seed_find();
    let after = rig.find(1);
    assert_eq!(
        after.status(),
        NO_TABLE,
        "answered {:?}, before {:?}",
        found(&rig.find_bytes()),
        found(&table)
    );
}
