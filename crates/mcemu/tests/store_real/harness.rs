//! The probe on the reference OS: a script goes into its RAM, the APPS menu starts it, and the
//! test reads its log and what the OS holds, by the OS's own pointers and symbol table.

pub use crate::osvars::*;
use crate::realos::*;
use crate::rig::*;
use std::sync::OnceLock;

/// The probe's regions as (address, length), from the symbols of the build under test: its
/// script, state and log from probe/storeram.inc and the frame it draws into from ram_map.inc.
pub struct Probe {
    pub script: (u16, u16),
    pub state: (u16, u16),
    pub log: (u16, u16),
    pub frame: (u16, u16),
}

const ROUTINE: &str = "store_real.z80";

/// The address of a symbol of the probe as assembled for these tests.
pub fn symbol(name: &str) -> u16 {
    label_in(&routine_labels(ROUTINE), name)
}

pub fn probe() -> &'static Probe {
    static PROBE: OnceLock<Probe> = OnceLock::new();
    PROBE.get_or_init(|| {
        let region = |at: &str, len: &str| (symbol(at), symbol(len));
        Probe {
            script: region("SCRIPT", "SCRIPT_MAX"),
            state: region("STATE", "STATE_SIZE"),
            log: region("LOG", "LOG_SIZE"),
            frame: region("UI_FRAME", "UI_FRAME_SIZE"),
        }
    })
}

/// Every launch runs this long after the menu key, whatever the script, so a scenario and its
/// control stay in step.
const LAUNCH_MS: u32 = 2500;
const KEY_PRGM: u8 = 0x1F;
const KEY_RIGHT: u8 = 0x03;
const KEY_1: u8 = 0x22;
pub const PROGRAM: u8 = 0x05;

pub fn boot() -> RealOs {
    RealOs::boot(&assemble_routine(ROUTINE))
}

/// The table's bytes after its size word, from RAM or from the archive, and whether it is archived.
pub fn table(os: &mut RealOs) -> Option<(Vec<u8>, bool)> {
    appvar_data(os, VAR)
}

/// Writes into the table where the symbol table says it is. At the home screen that is not where
/// it is while an app runs: the OS parks the variables above the entry line under the symbol table.
pub fn poke_table(os: &mut RealOs, offset: usize, bytes: &[u8]) {
    poke_appvar(os, VAR, offset, bytes);
}

pub fn log(os: &mut RealOs) -> Vec<Rec> {
    let end = word(os, probe().log.0);
    if end <= probe().log.0 + 2 {
        return Vec::new();
    }
    parse_log(&ram(
        os,
        probe().log.0 + 2,
        usize::from(end - probe().log.0 - 2),
    ))
}

pub fn script_bytes(cmds: &[Cmd]) -> Vec<u8> {
    let mut bytes: Vec<u8> = cmds.iter().flat_map(|c| c.bytes()).collect();
    bytes.extend([CMD_WAIT, 0]);
    assert!(
        bytes.len() <= usize::from(probe().script.1),
        "the script fits"
    );
    bytes
}

pub const CMD_WAIT: u8 = 13;

/// Runs `cmds` in the app, started from the APPS menu, and returns their records. The app is left
/// waiting for CLEAR.
pub fn launch(os: &mut RealOs, cmds: &[Cmd]) -> Vec<Rec> {
    poke(os, probe().script.0, &script_bytes(cmds));
    poke(os, probe().log.0, &[0, 0]);
    os.start_from_menu();
    os.run_ms(LAUNCH_MS);
    let mut records = log(os);
    let wait = records.pop().expect("the script ran to its end");
    assert_eq!(
        (wait.cmd, wait.a),
        (CMD_WAIT, 0),
        "the script ran to its end"
    );
    let wanted = cmds.iter().filter(|c| !matches!(c, Cmd::Repeat(_))).count();
    assert_eq!(records.len(), wanted, "one record a command");
    assert_eq!(
        os.m.in_port(0x06),
        crate::realos::BASE,
        "the app is waiting"
    );
    records
}

/// Runs `cmds` as `launch` does and returns the T-states of the `skip + 1`th call of the store
/// routine `entry`: the window of `call_window`.
pub fn launch_window(os: &mut RealOs, cmds: &[Cmd], entry: &str, skip: usize) -> u32 {
    poke(os, probe().script.0, &script_bytes(cmds));
    poke(os, probe().log.0, &[0, 0]);
    os.tap(KEY_APPS, 150, 600);
    os.m.press_key(KEY_2);
    let took = call_window(&mut os.m, crate::realos::BASE, symbol(entry), skip);
    os.m.release_key(KEY_2);
    os.run_ms(LAUNCH_MS);
    let wanted = cmds.iter().filter(|c| !matches!(c, Cmd::Repeat(_))).count() + 1;
    assert_eq!(log(os).len(), wanted, "the script ran to its end");
    took
}

/// CLEAR, which ends the app's wait.
pub fn leave(os: &mut RealOs) {
    os.tap(KEY_CLEAR, 150, 1500);
    assert_ne!(os.m.in_port(0x06), crate::realos::BASE, "the app is gone");
}

/// PRGM, NEW, the name MCPROB, ENTER, one line holding a 1, 2nd QUIT: a program with the table's
/// name.
pub fn write_a_program_with_the_tables_name(os: &mut RealOs) {
    const LETTERS: [u8; 6] = [0x0D, 0x1F, 0x1C, 0x0C, 0x24, 0x27];
    for key in [KEY_PRGM, KEY_RIGHT, KEY_RIGHT, KEY_ENTER] {
        os.tap(key, 150, 500);
    }
    for key in LETTERS {
        os.tap(key, 150, 500);
    }
    os.tap(KEY_ENTER, 150, 800);
    os.tap(KEY_1, 150, 500);
    os.tap(KEY_2ND, 150, 500);
    os.tap(KEY_MODE, 150, 1500);
}
