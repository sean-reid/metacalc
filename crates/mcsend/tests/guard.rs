//! The scripted calculator refuses a write to a calculator it may only read, also while it is
//! deaf after a listing or after a variable's content.

mod common;

use common::{Calc, Peer, Var};
use mcsend::calculator::Proof;
use mcsend::error::Error;
use mcsend::fetch::{fetch_variable, list_proofs};
use mcsend::session::Session;
use std::time::Duration;

fn peer() -> Peer {
    Peer::new(Calc::with_vars(vec![Var::appvar(
        "MP0008",
        false,
        &[1, 2, 3],
    )]))
}

fn after_listing(kind: u16) {
    let mut peer = peer();
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    let proofs = list_proofs(&mut session).unwrap();
    assert_eq!(proofs.len(), 1);
    let _ = session.send_virtual(kind, &[], &mut |_| {});
}

fn after_content(kind: u16) {
    let mut peer = peer();
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    list_proofs(&mut session).unwrap();
    let variable = fetch_variable(&mut session, "MP0008").unwrap();
    assert_eq!(variable.data, [1, 2, 3]);
    let _ = session.send_virtual(kind, &[], &mut |_| {});
}

macro_rules! refused {
    ($name:ident, $after:ident, $kind:expr) => {
        #[test]
        #[should_panic(expected = "may only read")]
        fn $name() {
            $after($kind);
        }
    };
}

refused!(request_to_send_after_a_listing, after_listing, 0x000B);
refused!(content_after_a_listing, after_listing, 0x000D);
refused!(end_of_transmission_after_a_listing, after_listing, 0xDD00);
refused!(request_to_send_after_a_content, after_content, 0x000B);
refused!(content_after_a_content, after_content, 0x000D);
refused!(end_of_transmission_after_a_content, after_content, 0xDD00);

#[test]
fn a_request_a_fetch_may_send_is_not_refused_while_the_calculator_is_deaf() {
    let mut peer = peer();
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    let proofs = list_proofs(&mut session).unwrap();
    assert_eq!(
        proofs,
        [Proof {
            name: "MP0008".into(),
            size: 5,
            archived: false
        }]
    );
    let sent = session.send_virtual(0x0009, &[], &mut |_| {});
    assert!(matches!(sent, Err(Error::Timeout(_))), "{sent:?}");
}
