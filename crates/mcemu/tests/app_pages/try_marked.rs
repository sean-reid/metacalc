//! The reference OS rig with a status table: the shell is launched on the ROM as `Lister::on_rom_of` does, and MCSTAT is made
//! through the OS's own variable call (`plant`, as the sessions' AppVars are) before the list opens, so that the app reads
//! the table as it reads one the check job left. The cost in the rig is the table's bytes of RAM (842 for ring) and one OS
//! call of 35,000 T-states before the first key; the model is given the same statuses.

use crate::app::*;
use crate::list_rig::Lister;
use crate::shellrig::KIND_LIST;
use crate::theorem_rig::*;
use crate::try_open::plant;
use mcui::{Key, Status};

/// The reference OS on the Libraries screen with the cursor on `stage`, holding `table` as MCSTAT, and the model holding
/// `status`.
pub fn on_rom_marked(
    built: &'static Built,
    stage: usize,
    table: &[u8],
    status: &[Status],
) -> Lister {
    let lister = Lister::on_rom_of(built, stage);
    let mut walker = Walker::new(lister, stage, built);
    plant(&mut walker, "MCSTAT", table);
    let mut lister = walker.list;
    lister.ui = crate::shellrig::model::ui(built, status);
    for _ in 0..stage {
        lister.ui.press(Key::Down);
    }
    lister.status = status.to_vec();
    lister
}

/// `opened_on` for a rig that holds a status table: the theorem screen of assertion `n` of `stage`, the model listless and
/// showing the marks.
pub fn opened_marked(
    built: &'static Built,
    stage: usize,
    n: usize,
    table: &[u8],
    status: &[Status],
) -> Walker {
    let mut list = on_rom_marked(built, stage, table, status);
    list.open_on_rom();
    assert_eq!(list.run.top_kind(), KIND_LIST);
    let mut walker = Walker::new(list, stage, built);
    walker.gap = 600_000;
    walker.mirrored = false;
    calculator_model(&mut walker.list.ui);
    walker.goto(n);
    walker.open();
    walker
}

/// `opened_on` with every assertion of the library checked in the app's table and in the model, on either OS.
pub fn opened_checked(built: &'static Built, real: bool, stage: usize, n: usize) -> Walker {
    let status = vec![Status::Checked; lib_of(built).len()];
    let values = crate::table::values(built, &status);
    let table = crate::table::of(built.library.as_ref().expect("a library"), &values);
    if real {
        return opened_marked(built, stage, n, &table, &status);
    }
    let mut walker = Walker::on_list(built, Some((&table, &status)), stage);
    walker.mirrored = false;
    calculator_model(&mut walker.list.ui);
    walker.goto(n);
    walker.open();
    walker
}

/// `opened_on` for a rig that holds no status table, the state before a first check: every theorem is unchecked in the app
/// and in the model.
pub fn opened_unchecked(built: &'static Built, stage: usize, n: usize) -> Walker {
    let mut list = Lister::on_rom_of(built, stage);
    list.open_on_rom();
    assert_eq!(list.run.top_kind(), KIND_LIST);
    let mut walker = Walker::new(list, stage, built);
    walker.gap = 600_000;
    walker.mirrored = false;
    calculator_model(&mut walker.list.ui);
    walker.goto(n);
    walker.open();
    walker
}
