//! What the calculator sends is bounded and printed safely. The calculator here is a queue of
//! packets, so each case says exactly what arrives.

use mcsend::calculator::{MAX_LISTING, describe_apps, identify, installed_apps};
use mcsend::error::Error;
use mcsend::fetch::fetch_variable;
use mcsend::packet::vtype;
use mcsend::progress::Progress;
use mcsend::session::{MAX_VIRTUAL_DATA, Session};
use mcsend::tifile::App;
use mcsend::transfer::transfer;
use mcsend::transport::Transport;
use std::collections::VecDeque;
use std::time::Duration;

struct Queue(VecDeque<Vec<u8>>);

impl Transport for Queue {
    fn send(&mut self, _data: &[u8], _timeout: Duration) -> Result<(), Error> {
        Ok(())
    }

    fn recv(&mut self, timeout: Duration) -> Result<Vec<u8>, Error> {
        self.0.pop_front().ok_or(Error::Timeout(timeout))
    }

    fn elapsed(&self) -> Duration {
        Duration::ZERO
    }

    fn reconnect(&mut self) -> Result<(), Error> {
        Ok(())
    }

    fn pause(&mut self, _time: Duration) {}
}

fn raw(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.push(kind);
    out.extend_from_slice(data);
    out
}

fn virt(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(data);
    out
}

fn packet(kind: u16, data: &[u8]) -> Vec<u8> {
    raw(4, &virt(kind, data))
}

/// The answers to the buffer request and the mode ping, with raw packets of `alloc` bytes.
fn opening(alloc: u32) -> Vec<Vec<u8>> {
    vec![
        raw(2, &alloc.to_be_bytes()),
        raw(5, &[0xE0, 0x00]),
        packet(vtype::MODE_ACK, &[]),
    ]
}

fn session(chunks: Vec<Vec<u8>>) -> Session<Queue> {
    Session::new(Queue(chunks.into()), Duration::from_secs(5))
}

fn named(kind: u8, name: &str) -> Vec<u8> {
    let mut out = vec![0, name.len() as u8];
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&[0, 0, 1, 0, 2, 0, 0, 4, 0xF0, 7, 0, kind]);
    out
}

fn params(number: u8, name: &str) -> Vec<u8> {
    let mut out = vec![0, 2, 0, 1, 0, 0, 1, number, 0, 2, 0, 0, name.len() as u8];
    out.extend_from_slice(name.as_bytes());
    out
}

/// A listing of `entries` apps, each named A, and its end.
fn listing(entries: usize) -> Vec<Vec<u8>> {
    let mut chunks = vec![raw(5, &[0xE0, 0x00])];
    chunks.extend((0..entries).map(|_| packet(vtype::VAR_HEADER, &named(0x24, "A"))));
    chunks.push(packet(vtype::EOT, &[]));
    chunks
}

fn begun(rest: Vec<Vec<u8>>) -> Session<Queue> {
    let mut chunks = opening(0x400);
    chunks.extend(rest);
    let mut s = session(chunks);
    s.begin().unwrap();
    s
}

#[test]
fn an_escape_in_an_app_name_is_printed_escaped() {
    let mut chunks = listing(0);
    chunks.splice(
        1..1,
        [packet(vtype::VAR_HEADER, &named(0x24, "\x1b[2JA\x07"))],
    );
    let apps = installed_apps(&mut begun(chunks)).unwrap();
    assert_eq!(apps, ["\x1b[2JA\x07"]);
    let text = describe_apps(&apps);
    assert_eq!(text, "\\u{1b}[2JA\\u{7}");
    assert!(!text.chars().any(char::is_control));
}

#[test]
fn a_character_that_turns_the_text_around_is_printed_escaped() {
    assert_eq!(
        describe_apps(&["a\u{202e}b\u{2066}c\u{2028}d".to_string()]),
        "a\\u{202e}b\\u{2066}c\\u{2028}d"
    );
}

#[test]
fn an_escape_in_the_product_name_is_escaped_in_the_found_line() {
    let mut chunks = opening(0x400);
    chunks.push(raw(5, &[0xE0, 0x00]));
    chunks.push(packet(vtype::PARAM_DATA, &params(0x0A, "TI\x1b]0;x\x07")));
    let app = App::parse(include_bytes!("fixtures/metacalc.8xk")).unwrap();
    let mut progress = Progress::new(Vec::new(), false, app.page_count());
    let mut out = Vec::new();
    transfer(&mut session(chunks), &app, &mut progress, &mut out).unwrap_err();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "found TI\\u{1b}]0;x\\u{7}\n"
    );
}

#[test]
fn ordinary_names_print_as_they_are() {
    let names = [
        "Finance".to_string(),
        "Cabri Jr".to_string(),
        "Ünï".to_string(),
    ];
    assert_eq!(describe_apps(&names), "Finance\nCabri Jr\nÜnï");
    assert_eq!(describe_apps(&[]), "no apps installed");
}

#[test]
fn an_escape_in_the_product_name_is_escaped_in_the_refusal() {
    let mut chunks = opening(0x400);
    chunks.push(raw(5, &[0xE0, 0x00]));
    chunks.push(packet(vtype::PARAM_DATA, &params(0x0B, "TI\x1b]0;x\x07")));
    let e = identify(&mut session(chunks)).unwrap_err().to_string();
    assert!(e.contains("TI\\u{1b}]0;x\\u{7}"), "{e}");
    assert!(!e.chars().any(char::is_control), "{e:?}");
}

#[test]
fn an_escape_in_a_name_a_protocol_message_quotes_is_escaped() {
    let mut chunks = opening(0x400);
    chunks.extend([
        raw(5, &[0xE0, 0x00]),
        packet(vtype::VAR_HEADER, &named(0x15, "\x1b[31mMP0001")),
    ]);
    let mut s = session(chunks);
    let e = fetch_variable(&mut s, "MP0001").unwrap_err().to_string();
    assert!(e.contains("\\u{1b}[31mMP0001"), "{e}");
    assert!(!e.chars().any(char::is_control), "{e:?}");
}

#[test]
fn a_listing_of_the_most_entries_is_read_and_one_more_is_refused() {
    let apps = installed_apps(&mut begun(listing(MAX_LISTING))).unwrap();
    assert_eq!(apps.len(), MAX_LISTING);
    let e = installed_apps(&mut begun(listing(MAX_LISTING + 1))).unwrap_err();
    let text = e.to_string();
    assert!(matches!(e, Error::Protocol(_)), "{text}");
    assert!(
        text.contains(&format!("more than {MAX_LISTING} entries")),
        "{text}"
    );
}

/// A virtual packet of `data` bytes as raw packets of `size` bytes.
fn chunked(kind: u16, data: usize, size: usize) -> Vec<Vec<u8>> {
    let bytes = virt(kind, &vec![7; data]);
    let parts: Vec<&[u8]> = bytes.chunks(size).collect();
    let last = parts.len() - 1;
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| raw(if i == last { 4 } else { 3 }, p))
        .collect()
}

#[test]
fn a_virtual_packet_of_the_most_data_is_read_and_one_byte_more_is_refused() {
    let got = begun(chunked(vtype::VAR_CONTENT, MAX_VIRTUAL_DATA, 0x400))
        .recv_virtual()
        .unwrap();
    assert_eq!(got.data.len(), MAX_VIRTUAL_DATA);
    let e = begun(chunked(vtype::VAR_CONTENT, MAX_VIRTUAL_DATA + 1, 0x400))
        .recv_virtual()
        .unwrap_err();
    assert!(e.to_string().contains("virtual packet of more than"), "{e}");
}

#[test]
fn a_raw_packet_of_the_requested_buffer_is_read_and_one_byte_more_is_refused() {
    for alloc in [0x100, 0x400] {
        let received = |data: usize| {
            let mut chunks = opening(alloc);
            chunks.push(raw(4, &virt(vtype::VAR_CONTENT, &vec![7; data])));
            let mut s = session(chunks);
            s.begin().unwrap();
            s.recv_virtual()
        };
        assert_eq!(received(1018).unwrap().data.len(), 1018);
        let e = received(1019).unwrap_err().to_string();
        assert!(
            e.contains("a raw packet of 1025 bytes where 1024 is the most"),
            "{e}"
        );
    }
}
