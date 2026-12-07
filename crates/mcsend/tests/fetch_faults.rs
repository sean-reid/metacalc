//! A calculator that answers a fetch wrongly: the error, its figures, and what is left behind.

mod common;

use common::{
    Calc, Fault, Fetched, LISTED, TempDir, Var, expected_file, failed, fetch, nothing_written, one,
    pattern, says, three,
};
use mcsend::error::Error;
use mcsend::fetch::Selection;

fn proof_fails(fault: Fault) -> (Fetched, TempDir) {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(three()).failing("MP0001", fault);
    let o = fetch(cfg, &one("MP0001"), dir.path(), false);
    (o, dir)
}

fn protocol(o: &Fetched) -> &Error {
    let e = failed(o);
    assert!(matches!(e, Error::Protocol(_)), "{e}");
    e
}

#[test]
fn an_end_of_transmission_where_the_header_is_due_is_a_protocol_error() {
    let (o, dir) = proof_fails(Fault::EotForHeader);
    says(protocol(&o), &["0xdd00", "0x000a"]);
    assert_eq!(o.peer.requested(), ["MP0001"]);
    nothing_written(&dir);
}

#[test]
fn a_second_header_where_the_content_is_due_is_a_protocol_error() {
    let (o, dir) = proof_fails(Fault::SecondHeader);
    says(protocol(&o), &["0x000a", "0x000d"]);
    assert_eq!(o.peer.requested(), ["MP0001"]);
    nothing_written(&dir);
}

#[test]
fn a_size_attribute_of_2_bytes_is_no_size() {
    let (o, dir) = proof_fails(Fault::Attr(1, &[0, 8]));
    assert_eq!(
        protocol(&o).to_string(),
        "unexpected answer from the calculator: the header of MP0001 gives no size"
    );
    nothing_written(&dir);
}

#[test]
fn an_archived_attribute_of_2_bytes_writes_a_file_flagged_ram() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(three()).failing("MP0002", Fault::Attr(3, &[1, 1]));
    let o = fetch(cfg, &one("MP0002"), dir.path(), false);
    o.result.unwrap();
    assert_eq!(dir.names(), ["MP0002.8xv"]);
    assert_eq!(
        dir.read("MP0002.8xv"),
        expected_file("MP0002", 0, false, &[2; 7])
    );
}

#[test]
fn a_version_attribute_of_1_byte_writes_a_file_of_version_0() {
    let mut vars = three();
    vars[1].version = 3;
    for (fault, version) in [(Some(Fault::Attr(8, &[7])), 0), (None, 3)] {
        let dir = TempDir::new();
        let mut cfg = Calc::with_vars(vars.clone());
        cfg.fetch.fault = fault.map(|f| ("MP0002".to_string(), f));
        let o = fetch(cfg, &one("MP0002"), dir.path(), false);
        o.result.unwrap();
        assert_eq!(dir.names(), ["MP0002.8xv"]);
        assert_eq!(
            dir.read("MP0002.8xv"),
            expected_file("MP0002", version, true, &[2; 7])
        );
    }
}

#[test]
fn a_content_one_byte_short_of_the_size_is_a_protocol_error() {
    let (o, dir) = proof_fails(Fault::ShortContent(1));
    says(protocol(&o), &["MP0001", "says 8 bytes", "holds 7"]);
    nothing_written(&dir);
}

#[test]
fn a_size_word_one_off_in_either_direction_is_a_protocol_error() {
    for (word, figure) in [(5, "says 5 bytes"), (7, "says 7 bytes")] {
        let (o, dir) = proof_fails(Fault::SizeWord(word));
        says(protocol(&o), &["MP0001", figure, "leaves 6"]);
        nothing_written(&dir);
    }
}

#[test]
fn a_listed_size_that_differs_from_the_headers_does_not_stand_in_for_it() {
    let dir = TempDir::new();
    let var = Var {
        listed_size: Some(8),
        ..Var::appvar("MP0001", false, &[1; 98])
    };
    let cfg = Calc::with_vars(vec![var]).failing("MP0001", Fault::ShortContent(92));
    let o = fetch(cfg, &one("MP0001"), dir.path(), false);
    says(
        protocol(&o),
        &["MP0001", "says 100 bytes", "content holds 8"],
    );
    nothing_written(&dir);
}

#[test]
fn a_size_of_65537_with_a_size_word_of_65535_is_refused_and_writes_nothing() {
    let dir = TempDir::new();
    let data = pattern(65535);
    let cfg = Calc::with_vars(vec![Var::appvar("MP0001", false, &data)]);
    let o = fetch(cfg, &one("MP0001"), dir.path(), false);
    let e = protocol(&o);
    assert_eq!(
        e.to_string(),
        "unexpected answer from the calculator: MP0001: the AppVar does not fit a variable file"
    );
    assert_eq!(o.peer.requested(), ["MP0001"]);
    nothing_written(&dir);
}

#[test]
fn a_proof_the_listing_names_twice_stops_the_fetch_before_anything_is_requested() {
    let dir = TempDir::new();
    let mut vars = three();
    vars.push(Var::appvar("MP0002", false, &[9; 3]));
    let o = fetch(Calc::with_vars(vars), &Selection::All, dir.path(), false);
    let e = protocol(&o);
    says(e, &["MP0002", "twice"]);
    assert_eq!(o.peer.events, LISTED);
    assert!(o.peer.requested().is_empty());
    nothing_written(&dir);
}
