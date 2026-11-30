//! A cut goal build is refused by pw_goal_more once fm's store was written between the start and
//! the continue, also where the store's counts are back to what the start read.

use crate::app::*;
use crate::checking_frames::proofs;
use crate::fixture;
use crate::proof_calls as calls;
use crate::proof_calls::{MORE, NO_TABLE, goal, goal_more, spare};
use crate::pw_rom::{Ring, provable};
use crate::support::SPARE_PAGE;

const BAD: u8 = 6;

fn status(app: &mut App, name: &str, input: In) -> u8 {
    calls::far(app, name, input).status()
}

fn put_tokens(app: &mut App, ids: &[u8]) -> u8 {
    let scratch = app.label("FM_SCRATCH");
    app.poke(scratch, ids);
    let input = In {
        bc: (ids.len() as u16) << 8,
        hl: 0,
        ..In::default()
    };
    status(app, "far_fm_put", input)
}

struct Cut {
    n: usize,
    count: usize,
    tc: u8,
}

fn fixture_cut(app: &mut App, first_goal_cut: bool) -> Cut {
    let bytes = fixture::proofs();
    let (tc, ring) = (provable(&bytes), Ring::of(&bytes));
    for &n in &ring.theorems {
        calls::open(app);
        if calls::shape(app, tc, n).status() == 0 {
            let count = usize::from(spare(app, "pv_goals", 1)[0]);
            if count < 3 {
                continue;
            }
            if first_goal_cut {
                assert_eq!(calls::drop_walk(app).status(), 0);
                if goal(app, 0, 1).status() != MORE {
                    continue;
                }
            }
            return Cut { n, count, tc };
        }
    }
    panic!("no theorem of three goals");
}

/// A walk, a drop, `first` tokens put by hand if any, then goals up to the first one a budget of
/// 1 cuts. out: that goal's number.
fn start_cut(app: &mut App, cut: &Cut, first: &[u8]) -> usize {
    calls::open(app);
    assert_eq!(calls::shape(app, cut.tc, cut.n).status(), 0);
    assert_eq!(calls::drop_walk(app).status(), 0);
    if !first.is_empty() {
        assert_eq!(put_tokens(app, first), 0);
    }
    for g in 0..cut.count {
        let built = goal(app, g, 1);
        match built.status() {
            MORE => return g,
            0 => assert_eq!(calls::put(app, &built).status(), 0),
            other => panic!("goal {g}: status {other}"),
        }
    }
    panic!("no goal is cut at a budget of 1");
}

fn counts(app: &mut App) -> (u16, u8) {
    (calls::word(app, "fv_tokp"), spare(app, "fv_nw", 1)[0])
}

/// The continue after the interference: refused with 48, writing no byte but the call's own
/// scratch, and not the buffer.
fn refused_continue(app: &mut App, how: &str) {
    let (vars, top, room) = (
        app.label("PW_VARS"),
        app.label("PW_STACK_TOP"),
        app.label("PW_STACK_ROOM"),
    );
    let scratch = app.label("FM_SCRATCH");
    let page = |app: &mut App| {
        let mut bytes = app.m.ram_page(SPARE_PAGE).to_vec();
        let at = usize::from(vars - 0xC000);
        bytes[at..at + 0x80].fill(0);
        bytes[usize::from(top - room - 0xC000)..usize::from(top - 0xC000)].fill(0);
        bytes
    };
    let (before, buffer) = (page(app), app.peek(scratch, 255));
    assert_eq!(goal_more(app), NO_TABLE, "{how}");
    assert!(page(app) == before, "{how}: the spare page changed");
    assert_eq!(app.peek(scratch, 255), buffer, "{how}: the buffer changed");
}

#[test]
fn a_refused_put_that_wrote_token_records_leaves_a_cut_build_refused() {
    let mut app = App::start(proofs());
    let cut = fixture_cut(&mut app, false);
    for first in [&[][..], &[0, 0][..]] {
        let g = start_cut(&mut app, &cut, first);
        let at = calls::word(&mut app, "fv_tokp");
        let held = calls::spare_at(&mut app, at, 8);
        let before = counts(&mut app);
        let symbols = spare(&mut app, "fv_nsyms", 1)[0];
        assert_eq!(put_tokens(&mut app, &[0, symbols]), BAD, "goal {g}");
        assert_eq!(
            counts(&mut app),
            before,
            "a refused put restores the counts"
        );
        let written = calls::spare_at(&mut app, at, 8);
        assert_ne!(
            written, held,
            "the refused put wrote records at the token end"
        );
        refused_continue(&mut app, "a refused put");
    }
}

#[test]
fn a_put_and_a_trim_back_leave_a_cut_build_refused() {
    let mut app = App::start(proofs());
    let cut = fixture_cut(&mut app, false);
    for first in [&[][..], &[0, 0][..]] {
        start_cut(&mut app, &cut, first);
        let before = counts(&mut app);
        assert_eq!(put_tokens(&mut app, &[0]), 0);
        assert_ne!(counts(&mut app), before);
        assert_eq!(calls::trim(&mut app, before.1).status(), 0);
        assert_eq!(counts(&mut app), before, "the trim brings the counts back");
        refused_continue(&mut app, "a put and a trim back");
    }
}

#[test]
fn a_statement_load_leaves_a_cut_build_refused_at_the_same_counts_and_at_other_ones() {
    let bytes = fixture::proofs();
    let mut app = App::start(proofs());
    let cut = fixture_cut(&mut app, true);
    let lib = mcui::data::Lib::new(
        mcui::data::Installed {
            name: "proofs".into(),
            bytes: bytes.clone(),
        },
        vec![mcui::Status::Unchecked; Ring::of(&bytes).labels.len()],
    )
    .unwrap();
    let width = lib.statement(cut.n).conclusion.tokens().len();
    for (tokens, same) in [(width, true), (width + 1, false)] {
        assert_eq!(start_cut(&mut app, &cut, &vec![0; tokens]), 0);
        let before = counts(&mut app);
        let input = In {
            de: 0xFF,
            hl: cut.n as u16,
            ..In::default()
        };
        assert_eq!(status(&mut app, "far_fm_statement", input), 0);
        assert_eq!(counts(&mut app) == before, same, "{tokens} tokens");
        refused_continue(&mut app, "fm_statement");
    }
}
