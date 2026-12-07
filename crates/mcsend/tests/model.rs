//! The refusal of a calculator that is not a TI-84 Plus, in full, for a fetch and for a send.

mod common;

use common::{Calc, Peer, Signature, TempDir, Var, build_8xk, failed, fetch, one, sample_pages};
use mcsend::error::Error;
use mcsend::progress::Progress;
use mcsend::session::Session;
use mcsend::tifile::App;
use mcsend::transfer::transfer;
use std::time::Duration;

const TAIL: &str = "; mcsend works with the TI-84 Plus and TI-84 Plus Silver Edition";

fn calc(name: &'static str) -> Calc {
    Calc {
        product: 0x13,
        name,
        ..Calc::with_vars(vec![Var::appvar("MP0001", false, &[1; 6])])
    }
}

fn refused_fetch(name: &'static str) -> String {
    let dir = TempDir::new();
    let o = fetch(calc(name), &one("MP0001"), dir.path(), false);
    let e = failed(&o);
    assert!(matches!(e, Error::WrongModel(_)), "{e}");
    assert_eq!(o.peer.events, ["negotiate", "ping", "params"]);
    assert_eq!(dir.names(), Vec::<String>::new());
    e.to_string()
}

fn refused_send(name: &'static str) -> String {
    let pages = sample_pages(1, 100);
    let app = App::parse(&build_8xk("metacalc", &pages, 0x73, 0x24, Signature::Valid)).unwrap();
    let mut peer = Peer::new(calc(name));
    let (mut out, mut shown) = (Vec::new(), Vec::new());
    let e = {
        let mut session = Session::new(&mut peer, Duration::from_secs(120));
        let mut progress = Progress::new(&mut shown, false, app.page_count());
        transfer(&mut session, &app, &mut progress, &mut out).unwrap_err()
    };
    assert!(matches!(e, Error::WrongModel(_)), "{e}");
    assert_eq!(peer.events, ["negotiate", "ping", "params"]);
    assert!(out.is_empty());
    e.to_string()
}

#[test]
fn a_named_model_is_refused_by_name() {
    let want = format!("this calculator is TI-84 Plus CE{TAIL}");
    assert_eq!(refused_fetch("TI-84 Plus CE"), want);
    assert_eq!(refused_send("TI-84 Plus CE"), want);
}

#[test]
fn a_model_with_no_name_is_refused_as_an_unknown_model() {
    let want = format!("this calculator is an unknown model{TAIL}");
    assert_eq!(refused_fetch(""), want);
    assert_eq!(refused_send(""), want);
}
