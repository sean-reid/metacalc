//! Every way a fetch fails, with what is left in the directory and what the calculator was asked.

mod common;

use common::{Calc, Fault, Fetched, TempDir, Var, expected_file, fetch, pattern};
use mcsend::error::Error;
use mcsend::fetch::Selection;
use std::path::Path;

const LISTED: [&str; 6] = ["negotiate", "ping", "params", "negotiate", "ping", "dir"];

fn one(name: &str) -> Selection {
    Selection::One(name.into())
}

fn three() -> Vec<Var> {
    vec![
        Var::appvar("MP0001", false, &[1; 6]),
        Var::appvar("MP0002", true, &[2; 7]),
        Var::appvar("MP0003", false, &[3; 8]),
    ]
}

fn failed(o: &Fetched) -> &Error {
    assert!(
        o.stdout.is_empty() || o.stdout.starts_with("fetched"),
        "{}",
        o.stdout
    );
    o.result.as_ref().expect_err("the fetch succeeded")
}

fn says(error: &Error, words: &[&str]) {
    let text = error.to_string();
    for word in words {
        assert!(text.contains(word), "{word:?} is not in {text:?}");
    }
}

fn nothing_written(dir: &TempDir) {
    assert_eq!(dir.names(), Vec::<String>::new());
}

fn proof_fails(fault: Fault, selection: Selection) -> (Fetched, TempDir) {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(three()).failing("MP0001", fault);
    let o = fetch(cfg, &selection, dir.path(), false);
    (o, dir)
}

#[test]
fn an_error_packet_for_the_header_names_the_proof_and_the_code() {
    let (o, dir) = proof_fails(Fault::ErrorForHeader(0x0011), one("MP0001"));
    let e = failed(&o);
    assert!(
        matches!(e, Error::Unreadable { code: 0x0011, name } if name == "MP0001"),
        "{e}"
    );
    says(e, &["MP0001", "0x0011", "deleted since the listing"]);
    assert_eq!(o.peer.requested(), ["MP0001"]);
    nothing_written(&dir);
}

#[test]
fn an_error_packet_for_the_content_names_the_proof_and_the_code() {
    let (o, dir) = proof_fails(Fault::ErrorForContent(0x0022), one("MP0001"));
    let e = failed(&o);
    assert!(
        matches!(e, Error::Unreadable { code: 0x0022, name } if name == "MP0001"),
        "{e}"
    );
    says(e, &["MP0001", "0x0022"]);
    nothing_written(&dir);
}

#[test]
fn a_header_for_another_name_is_a_protocol_error_naming_both() {
    let (o, dir) = proof_fails(Fault::HeaderFor("MP0009"), one("MP0001"));
    let e = failed(&o);
    assert!(matches!(e, Error::Protocol(_)), "{e}");
    says(e, &["MP0001", "MP0009"]);
    nothing_written(&dir);
}

#[test]
fn a_content_shorter_than_the_size_is_a_protocol_error_naming_both_counts() {
    let (o, dir) = proof_fails(Fault::ShortContent(3), one("MP0001"));
    let e = failed(&o);
    assert!(matches!(e, Error::Protocol(_)), "{e}");
    says(e, &["MP0001", "says 8 bytes", "holds 5"]);
    nothing_written(&dir);
}

#[test]
fn a_size_word_that_disagrees_is_a_protocol_error_naming_both() {
    let (o, dir) = proof_fails(Fault::SizeWord(9), one("MP0001"));
    let e = failed(&o);
    assert!(matches!(e, Error::Protocol(_)), "{e}");
    says(e, &["MP0001", "says 9 bytes", "leaves 6"]);
    nothing_written(&dir);
}

#[test]
fn a_header_with_no_size_is_a_protocol_error() {
    let (o, dir) = proof_fails(Fault::NoSizeAttr, one("MP0001"));
    let e = failed(&o);
    assert!(matches!(e, Error::Protocol(_)), "{e}");
    says(e, &["MP0001", "no size"]);
    nothing_written(&dir);
}

#[test]
fn a_size_too_small_for_the_size_word_is_a_protocol_error() {
    for content in [vec![], vec![0]] {
        let dir = TempDir::new();
        let size = content.len();
        let var = Var {
            content,
            ..Var::appvar("MP0001", false, &[])
        };
        let o = fetch(
            Calc::with_vars(vec![var]),
            &one("MP0001"),
            dir.path(),
            false,
        );
        let e = failed(&o);
        assert!(matches!(e, Error::Protocol(_)), "{e}");
        says(e, &["MP0001", &format!("{size} bytes"), "too few"]);
        nothing_written(&dir);
    }
}

#[test]
fn a_disconnect_after_the_header_is_the_disconnect_error_and_leaves_nothing() {
    let (o, dir) = proof_fails(Fault::DisconnectAfterHeader, one("MP0001"));
    let e = failed(&o);
    assert!(matches!(e, Error::Disconnected), "{e}");
    says(e, &["disconnected"]);
    nothing_written(&dir);
}

#[test]
fn a_disconnect_in_the_middle_of_a_long_content_leaves_nothing() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![Var::appvar("MP0001", false, &pattern(2000))])
        .failing("MP0001", Fault::DisconnectAfterFirstRaw);
    let o = fetch(cfg, &one("MP0001"), dir.path(), false);
    let e = failed(&o);
    assert!(matches!(e, Error::Disconnected), "{e}");
    nothing_written(&dir);
}

#[test]
fn silence_in_place_of_the_content_times_out_and_leaves_nothing() {
    let (o, dir) = proof_fails(Fault::SilentContent, one("MP0001"));
    let e = failed(&o);
    assert!(
        matches!(e, Error::Timeout(wait) if wait.as_secs() == 120),
        "{e}"
    );
    says(e, &["stopped answering for 120 s"]);
    nothing_written(&dir);
}

#[test]
fn a_disconnect_on_the_second_of_three_proofs_leaves_exactly_the_first() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![
        Var::appvar("MP0001", false, &[1; 6]),
        Var::appvar("MP0002", true, &pattern(2000)),
        Var::appvar("MP0003", false, &[3; 8]),
    ])
    .failing("MP0002", Fault::DisconnectAfterFirstRaw);
    let o = fetch(cfg, &Selection::All, dir.path(), false);
    let e = failed(&o);
    assert!(matches!(e, Error::Disconnected), "{e}");
    assert_eq!(o.peer.requested(), ["MP0001", "MP0002"]);
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(
        dir.read("MP0001.8xv"),
        expected_file("MP0001", 0, false, &[1; 6])
    );
    let path = dir.path().join("MP0001.8xv");
    assert_eq!(
        o.stdout,
        format!("fetched MP0001, 8 bytes, to {}\n", path.display())
    );
}

#[test]
fn a_calculator_that_is_not_a_ti_84_plus_is_refused_before_the_listing() {
    let dir = TempDir::new();
    let cfg = Calc {
        product: 0x0B,
        name: "TI-84 Plus CE",
        ..Calc::with_vars(three())
    };
    let o = fetch(cfg, &Selection::All, dir.path(), false);
    let e = failed(&o);
    assert!(matches!(e, Error::WrongModel(_)), "{e}");
    says(e, &["TI-84 Plus CE"]);
    assert_eq!(o.peer.events, &LISTED[..3]);
    nothing_written(&dir);
}

#[test]
fn fetch_all_of_nothing_says_the_calculator_holds_no_saved_proofs() {
    let dir = TempDir::new();
    let cfg = Calc::with_vars(vec![Var::other("MP0001", 0x05)]);
    let o = fetch(cfg, &Selection::All, dir.path(), false);
    let e = failed(&o);
    assert!(matches!(e, Error::NoProofs), "{e}");
    assert_eq!(e.to_string(), "the calculator holds no saved proofs");
    assert_eq!(o.peer.events, LISTED);
    nothing_written(&dir);
}

#[test]
fn a_name_the_listing_lacks_is_refused_with_the_names_it_has_and_nothing_is_requested() {
    let dir = TempDir::new();
    let o = fetch(Calc::with_vars(three()), &one("MP0008"), dir.path(), false);
    let e = failed(&o);
    assert!(matches!(e, Error::NoSuchProof { .. }), "{e}");
    assert_eq!(
        e.to_string(),
        "the calculator has no saved proof MP0008; it holds MP0001, MP0002, MP0003"
    );
    assert_eq!(o.peer.events, LISTED);
    assert!(o.peer.requested().is_empty());
    nothing_written(&dir);

    let o = fetch(Calc::with_vars(vec![]), &one("MP0008"), dir.path(), false);
    assert_eq!(
        failed(&o).to_string(),
        "the calculator has no saved proof MP0008; it holds none"
    );
    assert_eq!(o.peer.events, LISTED);
    nothing_written(&dir);
}

#[test]
fn a_file_that_exists_stops_the_fetch_before_anything_is_requested() {
    for selection in [one("MP0002"), Selection::All] {
        let dir = TempDir::new();
        dir.write("MP0002.8xv", b"mine");
        let o = fetch(Calc::with_vars(three()), &selection, dir.path(), false);
        let e = failed(&o);
        assert!(matches!(e, Error::File(_)), "{e}");
        let path = dir.path().join("MP0002.8xv");
        says(e, &[&path.display().to_string(), "--overwrite"]);
        assert_eq!(o.peer.events, LISTED);
        assert!(o.peer.requested().is_empty());
        assert_eq!(dir.names(), ["MP0002.8xv"]);
        assert_eq!(dir.read("MP0002.8xv"), b"mine");
        assert!(o.stdout.is_empty());
    }
}

#[test]
fn a_failed_fetch_with_overwrite_leaves_the_old_file_as_it_was() {
    let dir = TempDir::new();
    dir.write("MP0001.8xv", b"old bytes");
    let cfg = Calc::with_vars(three()).failing("MP0001", Fault::DisconnectAfterHeader);
    let o = fetch(cfg, &one("MP0001"), dir.path(), true);
    assert!(matches!(failed(&o), Error::Disconnected));
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(dir.read("MP0001.8xv"), b"old bytes");
}

#[test]
fn without_overwrite_the_old_file_stays_and_with_it_the_fetch_goes_ahead() {
    let dir = TempDir::new();
    dir.write("MP0001.8xv", b"old bytes");
    let o = fetch(Calc::with_vars(three()), &one("MP0001"), dir.path(), false);
    assert!(matches!(failed(&o), Error::File(_)));
    assert_eq!(dir.read("MP0001.8xv"), b"old bytes");
    let o = fetch(Calc::with_vars(three()), &one("MP0001"), dir.path(), true);
    o.result.unwrap();
    assert_eq!(
        dir.read("MP0001.8xv"),
        expected_file("MP0001", 0, false, &[1; 6])
    );
}

#[test]
fn a_file_that_cannot_be_written_is_a_file_error_with_the_path_and_leaves_no_temporary() {
    let dir = TempDir::new();
    let target = dir.path().join("MP0001.8xv");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("kept"), b"kept").unwrap();
    let o = fetch(Calc::with_vars(three()), &one("MP0001"), dir.path(), true);
    let e = failed(&o);
    assert!(matches!(e, Error::File(_)), "{e}");
    says(e, &[&target.display().to_string()]);
    assert_eq!(o.peer.requested(), ["MP0001"]);
    assert_eq!(dir.names(), ["MP0001.8xv"]);
    assert_eq!(std::fs::read(target.join("kept")).unwrap(), b"kept");
    assert!(o.stdout.is_empty());
}

#[test]
fn a_directory_that_does_not_exist_is_refused_before_the_calculator_is_asked_anything() {
    let dir = TempDir::new();
    let missing = dir.path().join("absent");
    let o = fetch(Calc::with_vars(three()), &Selection::All, &missing, false);
    let e = failed(&o);
    assert!(matches!(e, Error::File(_)), "{e}");
    says(e, &[&missing.display().to_string(), "no such directory"]);
    assert!(o.peer.events.is_empty());
    nothing_written(&dir);
    assert!(!Path::new(&missing).exists());
}

#[test]
fn a_proof_listed_without_a_size_or_a_type_is_a_protocol_error() {
    for (listed, word) in [
        (common::Listed::NoSize, "size"),
        (common::Listed::NoType, "type"),
    ] {
        let dir = TempDir::new();
        let var = Var {
            listed,
            ..Var::appvar("MP0001", false, &[1; 6])
        };
        let o = fetch(
            Calc::with_vars(vec![var]),
            &Selection::All,
            dir.path(),
            false,
        );
        let e = failed(&o);
        assert!(matches!(e, Error::Protocol(_)), "{e}");
        says(e, &["MP0001", &format!("no {word}")]);
        assert!(o.peer.requested().is_empty());
        nothing_written(&dir);
    }
}
