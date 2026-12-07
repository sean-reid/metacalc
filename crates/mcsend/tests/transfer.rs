//! The whole send against the scripted calculator in `common`, which is written from the same
//! documents as the sender and so cannot catch a misreading of them. Time is virtual: the peer
//! adds to a clock instead of sleeping.

mod common;

use common::{After, Calc, Hold, PAGE, Peer, Signature, build_8xk, expected_image, sample_pages};
use mcsend::error::Error;
use mcsend::progress::Progress;
use mcsend::session::Session;
use mcsend::tifile::App;
use mcsend::transfer::{Sent, transfer};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

struct Outcome {
    result: Result<Sent, Error>,
    peer: Peer,
    stdout: String,
    progress: String,
    /// Both streams in the order they were written.
    printed: String,
}

#[derive(Default)]
struct Tee {
    own: Vec<u8>,
    all: Rc<RefCell<Vec<u8>>>,
}

impl Write for Tee {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.all.borrow_mut().extend_from_slice(data);
        self.own.write(data)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn run(cfg: Calc, timeout: u64, pages: &[Vec<u8>]) -> Outcome {
    let file = build_8xk("metacalc", pages, 0x73, 0x24, Signature::Valid);
    let app = App::parse(&file).unwrap();
    let mut peer = Peer::new(cfg);
    let mut out = Tee::default();
    let mut shown = Tee {
        all: out.all.clone(),
        ..Tee::default()
    };
    let result = {
        let mut session = Session::new(&mut peer, Duration::from_secs(timeout));
        let mut progress = Progress::new(&mut shown, false, app.page_count());
        transfer(&mut session, &app, &mut progress, &mut out)
    };
    Outcome {
        result,
        peer,
        printed: String::from_utf8(out.all.take()).unwrap(),
        stdout: String::from_utf8(out.own).unwrap(),
        progress: String::from_utf8(shown.own).unwrap(),
    }
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn root(o: Outcome) -> Error {
    match o.result {
        Err(e) => match e {
            Error::Send(inner) => *inner,
            other => other,
        },
        Ok(sent) => panic!("the send succeeded: {sent:?}"),
    }
}

const SEQUENCE: [&str; 16] = [
    "negotiate",
    "ping",
    "params",
    "negotiate",
    "ping",
    "dir",
    "reconnect",
    "negotiate",
    "ping",
    "rts",
    "content",
    "eot",
    "reconnect",
    "negotiate",
    "ping",
    "dir",
];

#[test]
fn a_three_page_app_is_sent_and_confirmed_by_a_listing_on_a_fresh_link() {
    let pages = sample_pages(3, 5000);
    let o = run(Calc::default(), 120, &pages);
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    assert!(o.peer.pauses.is_empty());
    assert_eq!(o.peer.image.unwrap(), expected_image(&pages));
    assert_eq!(o.peer.events, SEQUENCE);
    assert_eq!(o.peer.rts_name.as_deref(), Some("metacalc"));
    assert_eq!(
        o.stdout,
        "found TI-84 Plus Silver Edition, 1536 KB flash free\napp sent, asking the calculator to confirm it\n"
    );
    assert_eq!(
        o.progress,
        "page 1 of 3 sent\npage 2 of 3 sent\npage 3 of 3 sent\n"
    );
}

#[test]
fn a_calculator_that_cannot_be_asked_afterwards_leaves_the_send_unconfirmed() {
    for (after, reason) in [
        (After::Silent, "stopped answering for 15 s"),
        (After::Gone, "disconnected"),
    ] {
        let o = run(
            Calc {
                after_send: after,
                ..Calc::default()
            },
            120,
            &sample_pages(1, 100),
        );
        assert!(
            matches!(o.result, Ok(Sent::NotConfirmed(ref r)) if r.contains(reason)),
            "{:?}",
            o.result
        );
        assert!(
            o.stdout
                .ends_with("app sent, asking the calculator to confirm it\n")
        );
        let sent = o.peer.events.iter().position(|e| *e == "eot").unwrap();
        let tries = o.peer.events[sent..].iter().filter(|e| **e == "reconnect");
        assert_eq!(tries.count(), 4, "the listing is tried four times");
        assert_eq!(o.peer.pauses, [secs(3); 3], "a pause between tries only");
    }
}

#[test]
fn an_app_missing_from_the_listing_afterwards_is_a_failed_send() {
    let cfg = Calc {
        after_send: After::Absent,
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    let err = o.result.unwrap_err();
    assert!(
        matches!(err.root(), Error::NotInstalled(n) if n == "metacalc"),
        "{err}"
    );
    assert!(err.to_string().contains("unplug and replug"));
}

#[test]
fn delay_packets_are_waited_out_instead_of_timing_out() {
    let cfg = Calc {
        delays: vec![(30_000_000, 140); 3],
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(2, 100));
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    assert!(o.peer.clock >= secs(420), "{:?}", o.peer.clock);
}

#[test]
fn a_delay_between_content_packets_is_acknowledged_and_waited_out() {
    let hold = Hold {
        at: 5,
        delay_micros: Some(30_000_000),
        quiet_secs: 140,
    };
    let o = run(
        Calc {
            holds: vec![hold],
            ..Calc::default()
        },
        120,
        &sample_pages(2, 100),
    );
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    assert!(o.peer.clock >= secs(140));
}

#[test]
fn silence_shorter_than_the_timeout_between_content_packets_is_waited_out() {
    let hold = Hold {
        at: 7,
        delay_micros: None,
        quiet_secs: 100,
    };
    let o = run(
        Calc {
            holds: vec![hold],
            ..Calc::default()
        },
        120,
        &sample_pages(2, 100),
    );
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    assert!(o.peer.clock >= secs(100));
}

#[test]
fn silence_longer_than_the_timeout_between_content_packets_fails() {
    let hold = Hold {
        at: 7,
        delay_micros: None,
        quiet_secs: 130,
    };
    let o = run(
        Calc {
            holds: vec![hold],
            ..Calc::default()
        },
        120,
        &sample_pages(2, 100),
    );
    assert!(matches!(root(o), Error::Timeout(d) if d == secs(120)));
}

/// A write may be held off while the calculator writes flash, so a write waits as long as a read.
#[test]
fn writes_wait_as_long_as_reads_including_an_announced_delay() {
    let hold = Hold {
        at: 5,
        delay_micros: Some(30_000_000),
        quiet_secs: 10,
    };
    let o = run(
        Calc {
            holds: vec![hold],
            ..Calc::default()
        },
        90,
        &sample_pages(2, 100),
    );
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    assert_eq!(o.peer.write_waits[0], secs(90));
    assert!(
        o.peer.write_waits.contains(&secs(120)),
        "{:?}",
        &o.peer.write_waits[..8]
    );
}

#[test]
fn silence_past_the_timeout_fails_with_the_timeout() {
    let cfg = Calc {
        silent_after_content: Some(secs(500)),
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    let err = o.result.unwrap_err();
    assert!(
        matches!(err.root(), Error::Timeout(d) if *d == secs(120)),
        "{err}"
    );
    assert!(err.to_string().contains("stopped answering for 120 s"));
    assert!(err.to_string().contains("--timeout"));
}

#[test]
fn the_timeout_option_sets_the_wait() {
    let cfg = Calc {
        silent_after_content: Some(secs(500)),
        ..Calc::default()
    };
    let o = run(cfg, 30, &sample_pages(1, 100));
    assert!(matches!(root(o), Error::Timeout(d) if d == secs(30)));
}

#[test]
fn a_delay_extends_the_wait_by_what_it_announces_and_no_more() {
    let cfg = Calc {
        delays: vec![(10_000_000, 500)],
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    assert!(matches!(root(o), Error::Timeout(d) if d == secs(130)));
}

#[test]
fn an_error_packet_mid_transfer_stops_the_send() {
    let cfg = Calc {
        error_at_content_packet: Some((40, 0x000C)),
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(2, 100));
    assert!(o.peer.image.is_none());
    let err = o.result.unwrap_err();
    assert!(matches!(err.root(), Error::Calculator(0x000C)), "{err}");
    assert!(err.to_string().contains("0x000c"));
    assert!(err.to_string().contains("unplug and replug"));
}

#[test]
fn an_app_name_already_installed_is_refused_before_anything_is_sent() {
    let cfg = Calc {
        apps: vec!["Finance".into(), "metacalc".into()],
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    assert!(!o.peer.events.contains(&"rts"));
    let err = o.result.unwrap_err();
    assert!(
        matches!(err, Error::Duplicate(ref n) if n == "metacalc"),
        "{err}"
    );
    assert!(err.to_string().contains("MEM, Mem Mgmt/Del, Apps"));
    assert!(!err.to_string().contains("replug"));
}

#[test]
fn the_link_is_opened_again_after_every_end_of_transmission() {
    let o = run(Calc::default(), 120, &sample_pages(1, 100));
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    let events = &o.peer.events;
    for (i, event) in events.iter().enumerate() {
        if matches!(*event, "dir" | "eot") && i + 1 < events.len() {
            assert_eq!(events[i + 1], "reconnect", "after {event} at {i}");
        }
    }
}

#[test]
fn a_variable_that_shares_the_apps_name_is_not_a_duplicate() {
    let cfg = Calc {
        variable: "metacalc".into(),
        ..Calc::default()
    };
    run(cfg, 120, &sample_pages(1, 100)).result.unwrap();
}

#[test]
fn a_refusal_of_the_request_to_send_says_to_delete_the_app() {
    let cfg = Calc {
        refuse_rts: Some(0x000E),
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    let err = o.result.unwrap_err();
    assert!(
        matches!(err.root(), Error::Refused { code: 0x000E, .. }),
        "{err}"
    );
    let text = err.to_string();
    assert!(
        text.contains("metacalc") && text.contains("Mem Mgmt/Del"),
        "{text}"
    );
    assert!(!text.contains("replug"), "{text}");
}

#[test]
fn a_delay_packet_after_the_end_of_transmission_does_not_derail_the_confirmation() {
    let cfg = Calc {
        late_delay: true,
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
}

#[test]
fn names_padded_with_nuls_in_the_listing_still_match() {
    let dup = Calc {
        apps: vec!["metacalc".into()],
        pad_listing: 2,
        ..Calc::default()
    };
    assert!(matches!(
        run(dup, 120, &sample_pages(1, 100)).result,
        Err(Error::Duplicate(_))
    ));
    let o = run(
        Calc {
            pad_listing: 3,
            ..Calc::default()
        },
        120,
        &sample_pages(1, 100),
    );
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
}

#[test]
fn a_disconnect_mid_transfer_is_reported_as_one() {
    let cfg = Calc {
        disconnect_at_content_packet: Some(10),
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(2, 100));
    let err = o.result.unwrap_err();
    assert!(matches!(err.root(), Error::Disconnected), "{err}");
    assert!(err.to_string().contains("disconnected"));
}

#[test]
fn another_model_is_refused_before_the_directory_is_read() {
    let cfg = Calc {
        product: 0x13,
        name: "TI-84 Plus CE",
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    assert_eq!(o.peer.events, ["negotiate", "ping", "params"]);
    assert!(o.stdout.is_empty());
    let err = o.result.unwrap_err();
    assert!(matches!(err, Error::WrongModel(_)));
    assert!(err.to_string().contains("TI-84 Plus CE"));
}

#[test]
fn a_calculator_that_allocates_a_small_buffer_gets_small_packets() {
    let pages = sample_pages(1, 3000);
    let o = run(
        Calc {
            alloc: 64,
            ..Calc::default()
        },
        120,
        &pages,
    );
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
    assert!(o.peer.pauses.is_empty());
    assert_eq!(o.peer.image.unwrap(), expected_image(&pages));
}

#[test]
fn progress_rewrites_one_line_on_a_terminal() {
    let mut out = Vec::new();
    {
        let mut p = Progress::new(&mut out, true, 2);
        p.update(0);
        p.update(PAGE / 2);
        p.update(PAGE / 2 + 1);
        p.update(PAGE);
        p.update(2 * PAGE);
        p.finish();
    }
    let text = String::from_utf8(out).unwrap();
    assert_eq!(
        text,
        "\rsending 25% (0/2 pages)\rsending 50% (1/2 pages)\rsending 100% (2/2 pages)\n"
    );
}

#[test]
fn finishing_the_progress_line_twice_ends_it_once() {
    let mut out = Vec::new();
    {
        let mut p = Progress::new(&mut out, true, 1);
        p.update(PAGE);
        p.finish();
        p.finish();
    }
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "\rsending 100% (1/1 pages)\n"
    );
}

#[test]
fn a_failure_before_any_app_byte_does_not_ask_for_a_replug() {
    let cfg = Calc {
        drop_rts_ack: true,
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    let err = o.result.unwrap_err();
    assert!(matches!(err, Error::Disconnected), "{err}");
    assert!(!err.to_string().contains("replug"));
}

#[derive(Clone, Default)]
struct Shared(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl std::io::Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// On a terminal the percentage line is ended before the line about asking for confirmation.
#[test]
fn the_confirmation_line_starts_on_a_line_of_its_own_on_a_terminal() {
    let file = build_8xk(
        "metacalc",
        &sample_pages(1, 100),
        0x73,
        0x24,
        Signature::Valid,
    );
    let app = App::parse(&file).unwrap();
    let mut peer = Peer::new(Calc::default());
    let shared = Shared::default();
    let mut session = Session::new(&mut peer, Duration::from_secs(120));
    let mut progress = Progress::new(shared.clone(), true, app.page_count());
    transfer(&mut session, &app, &mut progress, &mut shared.clone()).unwrap();
    let text = String::from_utf8(shared.0.borrow().clone()).unwrap();
    assert!(
        text.contains("100% (1/1 pages)\napp sent, asking the calculator to confirm it\n"),
        "{text:?}"
    );
}

#[test]
fn an_app_still_installing_is_asked_about_again_and_found() {
    let slow = |tries: usize| {
        run(
            Calc {
                slow_install: tries,
                ..Calc::default()
            },
            120,
            &sample_pages(1, 100),
        )
    };
    let found = slow(3);
    let listings = found.peer.events.iter().filter(|e| **e == "dir").count();
    assert_eq!(found.result.unwrap(), Sent::Confirmed);
    assert_eq!(listings, 5, "one before the send and four after");
    assert_eq!(found.peer.pauses, [secs(3); 3]);
    let err = slow(4).result.unwrap_err();
    assert!(matches!(err.root(), Error::NotInstalled(_)), "{err}");
}

#[test]
fn one_failed_try_among_listings_without_the_app_leaves_the_send_unconfirmed() {
    let cfg = Calc {
        after_send: After::Absent,
        fail_reconnect: Some(3),
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    assert!(
        matches!(o.result, Ok(Sent::NotConfirmed(ref r)) if r.contains("disconnected")),
        "{:?}",
        o.result
    );
    let sent = o.peer.events.iter().position(|e| *e == "eot").unwrap();
    let listings = o.peer.events[sent..].iter().filter(|e| **e == "dir");
    assert_eq!(
        listings.count(),
        3,
        "the tries after the failed one still run"
    );
}

#[test]
fn a_calculator_gone_at_the_reconnect_before_the_send_gets_no_app_and_no_replug_advice() {
    let cfg = Calc {
        fail_reconnect: Some(1),
        ..Calc::default()
    };
    let o = run(cfg, 120, &sample_pages(1, 100));
    assert!(!o.peer.events.contains(&"rts"));
    let err = o.result.unwrap_err();
    assert!(matches!(err, Error::Disconnected), "{err}");
    assert!(!err.to_string().contains("replug"));
}

fn flash_calc(free: Option<u64>) -> Calc {
    Calc {
        flash: free,
        ..Calc::default()
    }
}

#[test]
fn an_app_one_page_over_the_free_flash_is_warned_about_before_the_first_page_and_still_sent() {
    let free = 3 * PAGE as u64 - 1;
    let o = run(flash_calc(Some(free)), 120, &sample_pages(3, 100));
    assert!(o.stdout.contains("needs 48 KB of flash"), "{}", o.stdout);
    assert!(o.stdout.contains("47 KB free"), "{}", o.stdout);
    assert!(o.stdout.contains("Mem Mgmt/Del"), "{}", o.stdout);
    assert!(
        o.printed.find("needs").unwrap() < o.printed.find("page 1 of 3 sent").unwrap(),
        "{}",
        o.printed
    );
    assert!(o.peer.events.contains(&"content"));
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
}

#[test]
fn an_app_already_installed_gets_no_warning_as_nothing_is_sent() {
    let cfg = Calc {
        apps: vec!["metacalc".into()],
        ..flash_calc(Some(PAGE as u64))
    };
    let o = run(cfg, 120, &sample_pages(3, 100));
    assert!(!o.stdout.contains("needs"), "{}", o.stdout);
    assert!(matches!(o.result, Err(Error::Duplicate(_))));
}

#[test]
fn an_app_that_exactly_fits_the_free_flash_gets_no_warning() {
    let o = run(
        flash_calc(Some(3 * PAGE as u64)),
        120,
        &sample_pages(3, 100),
    );
    assert!(!o.stdout.contains("needs"), "{}", o.stdout);
    assert_eq!(o.stdout.lines().count(), 2, "{}", o.stdout);
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
}

#[test]
fn a_calculator_that_gives_no_flash_figure_gets_no_warning_and_no_figure_is_printed() {
    let o = run(flash_calc(None), 120, &sample_pages(3, 100));
    assert!(
        o.stdout.starts_with("found TI-84 Plus Silver Edition\n"),
        "{}",
        o.stdout
    );
    assert!(!o.stdout.contains("needs"), "{}", o.stdout);
    assert_eq!(o.result.unwrap(), Sent::Confirmed);
}

#[test]
fn a_refusal_after_the_warning_repeats_both_figures() {
    let cfg = Calc {
        refuse_rts: Some(0x000E),
        ..flash_calc(Some(2 * PAGE as u64))
    };
    let o = run(cfg, 120, &sample_pages(3, 100));
    assert!(o.stdout.contains("needs 48 KB"), "{}", o.stdout);
    let err = o.result.unwrap_err();
    assert!(
        matches!(
            err.root(),
            Error::Refused {
                code: 0x000E,
                short: Some((48, 32)),
                ..
            }
        ),
        "{err}"
    );
    let text = err.to_string();
    assert!(
        text.contains("48 KB") && text.contains("32 KB free"),
        "{text}"
    );
}

#[test]
fn a_refusal_of_an_app_that_fits_repeats_no_figures() {
    let cfg = Calc {
        refuse_rts: Some(0x000E),
        ..flash_calc(Some(4 * PAGE as u64))
    };
    let text = run(cfg, 120, &sample_pages(3, 100))
        .result
        .unwrap_err()
        .to_string();
    assert!(!text.contains("KB"), "{text}");
}
