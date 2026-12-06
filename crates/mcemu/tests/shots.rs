//! The mcemu-shots binary: what its script grammar refuses, how a run fails, and the PNGs of a run.

#[allow(dead_code)]
#[path = "app_pages/built.rs"]
mod built;
#[path = "shots/faults.rs"]
mod faults;
#[allow(dead_code)]
#[path = "fm/fixture.rs"]
mod fixture;
#[path = "shots/keys.rs"]
mod keys;
#[path = "shots/model.rs"]
mod model;
#[path = "shots/oracle.rs"]
mod oracle;
#[path = "shots/pic.rs"]
mod pic;
#[path = "common/realos.rs"]
mod realos;
#[path = "shots/rig.rs"]
mod rig;
#[path = "shots/rollback.rs"]
mod rollback;
#[path = "shots/run.rs"]
mod run;
#[path = "shots/sample.rs"]
mod sample;
#[allow(dead_code)]
#[path = "reader/support.rs"]
mod support;
#[path = "shots/taps.rs"]
mod taps;
#[path = "shots/usage.rs"]
mod usage;
#[path = "shots/waits.rs"]
mod waits;
