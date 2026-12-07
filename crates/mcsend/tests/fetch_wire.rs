//! The request for a saved proof and the listing's filter, against byte sequences stated here.

mod common;

use common::{Calc, Peer, Var};
use mcsend::calculator::Proof;
use mcsend::error::Error;
use mcsend::fetch::list_proofs;
use mcsend::message::request_var;
use mcsend::session::Session;
use std::time::Duration;

#[test]
fn the_request_for_mp0008_is_34_bytes() {
    let want: [u8; 34] = [
        0x00, // no folder
        0x06, b'M', b'P', b'0', b'0', b'0', b'8', 0x00, // name and its terminator
        0x01, 0xFF, 0xFF, 0xFF, 0xFF, // the flag and the all-ones field
        0x00, 0x03, // three attributes wanted
        0x00, 0x03, 0x00, 0x08, 0x00, 0x01, // archived, version, size
        0x00, 0x01, // one attribute given
        0x00, 0x11, 0x00, 0x04, 0xF0, 0x07, 0x00, 0x15, // the data type, an AppVar
        0x00, 0x00,
    ];
    assert_eq!(request_var("MP0008"), want);
}

fn proofs(cfg: Calc) -> Result<Vec<Proof>, Error> {
    let mut peer = Peer::new(cfg);
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    list_proofs(&mut session)
}

#[test]
fn only_an_appvar_named_mp_and_four_upper_case_hex_digits_is_a_saved_proof() {
    let program = Var {
        kind: 0x05,
        ..Var::appvar("MP0008", false, &[9; 4])
    };
    let cfg = Calc::with_vars(vec![
        Var::appvar("MPXYZW", false, &[1; 4]),
        Var::appvar("MP0008A", false, &[2; 4]),
        program,
        Var::appvar("mp0008", false, &[3; 4]),
        Var::appvar("MP0001", false, &[4; 10]),
        Var::appvar("MP06AF", true, &[5; 20]),
        Var::appvar("MP00G8", false, &[6; 4]),
        Var::appvar("MP008", false, &[7; 4]),
    ]);
    assert_eq!(cfg.apps, ["Finance"]);
    assert_eq!(cfg.variable, "A");
    let want = vec![
        Proof {
            name: "MP0001".into(),
            size: 12,
            archived: false,
        },
        Proof {
            name: "MP06AF".into(),
            size: 22,
            archived: true,
        },
    ];
    assert_eq!(proofs(cfg).unwrap(), want);
}
