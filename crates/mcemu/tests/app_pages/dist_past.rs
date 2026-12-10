//! The partial draw of a scroll that enters row 23 or a row after it, which is reached by walking on from
//! the first pair of row 23 with nothing drawn: a refusal at the record, at each read and at each token of
//! the entering row's first and last pair and of the pair after the row, the stack it writes, and the
//! regions and variables it writes. The rows are those of dvall (47 rows, so every one has a row after it)
//! and of the last row of an assertion of 24 and of 25 rows, which has none.

use crate::app::*;
use crate::dist_depth::traced_draw;
use crate::dist_depth_long::at_top;
use crate::dist_edge;
use crate::dist_lib::{self, ALL};
use crate::dist_more::{dist_masks, scrolled_to};
use crate::dist_rig::*;
use crate::dist_watch::{names, set, watched};
use crate::frame_rig::{Mask, mask_counts_of, reset_mask_counts, thread_counts};
use crate::shellrig::*;
use crate::theorem_depth::{Trace, kept};
use crate::theorem_rig::*;
use crate::ui_support::same_frame;
use mcui::Key;
use std::collections::BTreeMap;

const READ: usize = 16;
const STATUS: u8 = 0x67;
pub const TABLE: usize = 23;

/// The build of a fixture library.
type Open = fn() -> &'static Built;

/// A scroll whose entering row is past the table: the assertion, the first row before the key and the way.
#[derive(Clone, Copy)]
struct Scroll {
    built: Open,
    label: &'static str,
    before: usize,
    down: bool,
}

impl Scroll {
    /// The first row after the key and the row that enters.
    fn rows(&self) -> (usize, usize) {
        if self.down {
            (self.before + 1, self.before + 6)
        } else {
            (self.before - 1, self.before - 1)
        }
    }

    fn name(&self) -> String {
        format!(
            "{}: {} into row {}",
            self.label,
            if self.down { "down" } else { "up" },
            self.rows().1
        )
    }
}

fn scrolls() -> Vec<Scroll> {
    let (dist, edge): (Open, Open) = (dist_lib::built, dist_edge::built);
    let s = |built, label, before, down| Scroll {
        built,
        label,
        before,
        down,
    };
    vec![
        s(dist, ALL, 17, true),
        s(dist, ALL, 18, true),
        s(dist, ALL, 24, false),
        s(dist, ALL, 25, false),
        s(edge, "dme24a", 17, true),
        s(edge, "dme25b", 18, true),
    ]
}

/// The pairs on each row of the model's layout.
fn lens_of(sc: &Scroll) -> Vec<usize> {
    let lib = lib_of((sc.built)());
    rows_of(&lib, index_of(&lib, sc.label))
        .iter()
        .map(Vec::len)
        .collect()
}

/// What the partial draw walks, from the model: the pairs placed before the entering row's first, the row's
/// pairs, and whether the first pair of the row after it is walked.
pub fn walk(lens: &[usize], row: usize) -> (usize, usize, bool) {
    assert!(row >= TABLE, "row {row} is past the table");
    (
        lens[TABLE..row].iter().sum(),
        lens[row],
        row + 1 < lens.len(),
    )
}

/// The pairs a full draw at first row `top` walks: from the first pair of the row it seeks, which is `top`
/// or row 23 when past it, to the first pair of the row after the six it draws, when there is one.
pub fn full_walk(lens: &[usize], top: usize) -> usize {
    let shown = lens.len().min(top + mcui::canvas::CONTENT_ROWS);
    let pairs: usize = lens[top.min(TABLE)..shown].iter().sum();
    pairs + usize::from(lens.len() > shown)
}

/// The calls a draw that walks `pairs` pairs makes to `stub`: the record once, a read for each 16 pairs and
/// two glyphs a pair.
fn calls(stub: &str, pairs: usize) -> u16 {
    match stub {
        "far_lib_record" => 1,
        "far_lib_read" => pairs.div_ceil(READ) as u16,
        "far_lib_glyph" => 2 * pairs as u16,
        _ => panic!("{stub}"),
    }
}

/// The refusals tried in the partial draw: the record, each read, and the glyph calls of the first pair
/// walked, of the entering row's first and last pair and of the pair after the row.
fn refusals(lens: &[usize], row: usize) -> Vec<(&'static str, u8)> {
    let (before, pairs, after) = walk(lens, row);
    let taken = before + pairs + usize::from(after);
    let mut out = vec![("far_lib_record", 1u8)];
    out.extend((1..=taken.div_ceil(READ)).map(|n| ("far_lib_read", n as u8)));
    let mut glyphs = vec![1, 2];
    for pair in [before, before + pairs - 1, before + pairs] {
        if pair < taken {
            glyphs.extend([2 * pair + 1, 2 * pair + 2]);
        }
    }
    glyphs.sort_unstable();
    glyphs.dedup();
    assert!(glyphs.iter().all(|&g| g <= 2 * taken));
    out.extend(glyphs.into_iter().map(|g| ("far_lib_glyph", g as u8)));
    out
}

#[test]
fn a_refusal_in_the_partial_draw_past_the_table_leaves_the_models_whole_frame_and_a_partial_draw_again()
 {
    reset_mask_counts();
    let (mut cases, mut partial, mut last_rows) = (0, 0, 0);
    for sc in scrolls() {
        let built = (sc.built)();
        let lens = lens_of(&sc);
        let (after, row) = sc.rows();
        let (_, _, has_next) = walk(&lens, row);
        last_rows += usize::from(!has_next);
        let full = full_walk(&lens, after);
        let (scan, key, back, back_key, back_flag) = if sc.down {
            (DOWN, Key::Down, UP, Key::Up, 2)
        } else {
            (UP, Key::Up, DOWN, Key::Down, 1)
        };
        let list = refusals(&lens, row);
        println!(
            "{}: {} refusals, the full draw walks {full}",
            sc.name(),
            list.len()
        );
        for (stub, call) in list {
            let at = format!("{}: {stub} {call}", sc.name());
            let mut walker = scrolled_to(built, sc.label, sc.before);
            walker.list.fail_at(0, stub, call, STATUS);
            walker.list.run.shell.expect_mask(Mask::Full);
            let blits = walker.list.run.blits();
            tap(&mut walker.list, scan);
            let frame = walker.list.run.next_blit();
            let flag = walker.var("scr_patch");
            walker.list.run.run(300_000);
            assert_eq!(walker.list.run.blits(), blits + 1, "{at}: one frame");
            assert_eq!(
                walker.list.fail_calls(0),
                u16::from(call) + calls(stub, full),
                "{at}: the refused call and the full draw's"
            );
            walker.list.ui.press(key);
            walker.list.log.push(key);
            assert_eq!(model_top(&walker), after, "{at}");
            same_frame(&at, &frame, &walker.list.shown());
            assert_eq!(flag, 0, "{at}: the fallback cleared the flag");
            assert_eq!(ui_sent(&mut walker), 0xFF, "{at}: every row was sent");
            walker.list.run.shell.clear_refusals();
            walker.list.disarm(0);
            assert!(press(&mut walker, back, back_key), "{at}: the key back");
            assert_eq!(walker.var("scr_patch"), back_flag, "{at}: partial again");
            assert_eq!(ui_sent(&mut walker), 0x7E, "{at}: and a partial blit");
            assert_eq!(model_top(&walker), sc.before);
            leave(&mut walker);
            cases += 1;
            partial += sc.before + 1;
        }
    }
    assert_eq!(
        last_rows, 2,
        "two of the scrolls enter the last row of their assertion"
    );
    println!("past the table: {cases} refusals");
    assert_eq!(
        mask_counts_of(KIND_DIST),
        dist_masks(partial, 2 * cases),
        "the Dist frames by mask: the opens and the refused frames are full"
    );
    let all = thread_counts();
    assert_eq!(
        all.frames - all.forced,
        cases,
        "the forced draw is off for the frame each refusal decided"
    );
    assert_eq!(all.frames - all.bounded, cases, "so is the model pair");
}

/// Each scroll's partial draw traced, and then the refusal of its record, its first read and its first and
/// the entering row's first token, at `speed`: the stack each writes and the answer.
fn figures_past(
    on_theorem: &dyn Fn(&str) -> Walker,
    set: &[Scroll],
    speed: u8,
    mask: bool,
) -> BTreeMap<String, (u16, u8)> {
    let mut found = BTreeMap::new();
    let both = (speed, mask);
    for sc in set {
        let lens = lens_of(sc);
        let (scan, key) = if sc.down {
            (DOWN, Key::Down)
        } else {
            (UP, Key::Up)
        };
        let (before, _, _) = walk(&lens, sc.rows().1);
        let first = 2 * before + 1;
        let mut put = |what: &str, t: Trace| {
            found.insert(
                format!("{}{what}", sc.name()),
                (kept(what, &[t], speed, mask), t.action),
            );
        };
        let mut walker = at_top(on_theorem, sc.label, sc.before);
        let (_, drawn) = traced_draw(&mut walker, scan, key, both, None);
        put("", drawn);
        for (stub, call) in [
            ("far_lib_record", 1),
            ("far_lib_read", 1),
            ("far_lib_glyph", 1),
            ("far_lib_glyph", first as u8),
        ] {
            let mut walker = at_top(on_theorem, sc.label, sc.before);
            let (_, drawn) = traced_draw(&mut walker, scan, key, both, Some((stub, call)));
            assert!(
                walker.list.fail_calls(0) >= u16::from(call),
                "{stub} {call}"
            );
            put(&format!(", refused at {stub} {call}"), drawn);
        }
    }
    found
}

/// The figures: 22 for the partial draw whichever row it enters, 26 for the fallback after any refusal.
fn same_past(
    got: &BTreeMap<String, (u16, u8)>,
    set: &[Scroll],
    mask: bool,
    real: bool,
    what: &str,
) {
    let mut want = BTreeMap::new();
    for sc in set {
        want.insert(sc.name(), (22, 0));
        for r in [
            ", refused at far_lib_record 1".to_string(),
            ", refused at far_lib_read 1".to_string(),
            ", refused at far_lib_glyph 1".to_string(),
        ] {
            want.insert(format!("{}{r}", sc.name()), (26, 0));
        }
        let (before, _, _) = walk(&lens_of(sc), sc.rows().1);
        want.insert(
            format!("{}, refused at far_lib_glyph {}", sc.name(), 2 * before + 1),
            (26, 0),
        );
    }
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>(),
        "{what}: the paths"
    );
    for (name, &(depth, answer)) in got {
        let (masked, status) = want[name];
        assert_eq!(answer, status, "{what}: {name}: the answer");
        if mask {
            assert_eq!(depth, masked, "{what}: {name}");
        } else {
            let top = masked + crate::dist_depth::handler_held(real);
            assert!((masked..=top).contains(&depth), "{what}: {name}: {depth}");
        }
    }
}

fn stub_of(built: &'static Built) -> impl Fn(&str) -> Walker {
    move |label: &str| {
        let n = index_of(&lib_of(built), label);
        let mut walker = Walker::at(built, None, 0, n);
        walker.mirrored = false;
        walker
    }
}

#[test]
fn on_the_stub_a_partial_draw_past_the_table_is_as_deep_as_the_enters_chain() {
    reset_mask_counts();
    for (sc_set, built) in [
        (scrolls()[..4].to_vec(), dist_lib::built()),
        (scrolls()[4..5].to_vec(), dist_edge::built()),
        (scrolls()[5..].to_vec(), dist_edge::built()),
    ] {
        let on_theorem = stub_of(built);
        for mask in [true, false] {
            for speed in [0, 1] {
                let got = figures_past(&on_theorem, &sc_set, speed, mask);
                same_past(
                    &got,
                    &sc_set,
                    mask,
                    false,
                    &format!("stub, masked {mask}, speed {speed}"),
                );
            }
        }
    }
}

/// What the draw wrote: the regions, APP_TEXT inside the variables and none of it the table or the note,
/// FM_SCRATCH only a symbol's codes and the copy of a first token, as the partial draws of dist_watch.rs.
fn written(sc: &Scroll) {
    let built = (sc.built)();
    let mut walker = at_top(&stub_of(built), sc.label, sc.before);
    let (scan, key) = if sc.down {
        (DOWN, Key::Down)
    } else {
        (UP, Key::Up)
    };
    walker.list.run.press(scan);
    watched(&mut walker, "dist_key");
    let draw = watched(&mut walker, "dist_draw");
    walker.list.run.release(scan);
    walker.list.run.run(3_000_000);
    walker.list.ui.press(key);
    walker.list.log.push(key);
    let app = &walker.list.run.shell.app;
    let (first, end) = (app.label("DV_ASSERT"), app.label("DV_VARS_END"));
    let (table, table_end) = (app.label("DV_TABLE"), app.label("DV_END"));
    let (base, copy) = (app.label("FM_SCRATCH"), app.label("DV_COPY"));
    let font = mcglyph::Font::builtin();
    let lib = lib_of(built);
    let codes = lib
        .dist(index_of(&lib, sc.label))
        .iter()
        .flat_map(|(a, b)| [a.clone(), b.clone()])
        .map(|t| {
            font.token_glyphs(&t)
                .map_or(t.chars().count(), <[String]>::len)
        })
        .max()
        .unwrap();
    let at = sc.name();
    assert_eq!(
        names(&draw),
        set(&[
            "APP_TEXT",
            "FM_SCRATCH",
            "FAR_VARS",
            "LIB_STATE",
            "UI_FRAME",
            "UI_VARS"
        ]),
        "{at}: the regions written"
    );
    assert!(
        draw.iter().any(|w| w.2),
        "{at}: the screen's code wrote variables"
    );
    let text: Vec<u16> = draw
        .iter()
        .filter(|w| w.0 == "APP_TEXT")
        .map(|w| w.1)
        .collect();
    assert!(!text.is_empty());
    assert!(
        text.iter().all(|a| (first..end).contains(a)),
        "{at}: every write to APP_TEXT is a variable of the screen"
    );
    assert!(
        draw.iter().all(|w| !(table..table_end).contains(&w.1)),
        "{at}: the table and the note are not the draw's"
    );
    let scratch: Vec<u16> = draw
        .iter()
        .filter(|w| w.0 == "FM_SCRATCH")
        .map(|w| w.1 - base)
        .collect();
    assert!(
        scratch.iter().any(|&a| a >= copy - base),
        "{at}: the first token is copied aside"
    );
    assert!(
        scratch.iter().all(|&a| usize::from(a) <= codes
            || (copy - base..copy - base + codes as u16 + 1).contains(&a)),
        "{at}: FM_SCRATCH is a symbol's codes and the copy: {scratch:?}"
    );
}

#[test]
fn a_partial_draw_past_the_table_writes_what_the_partial_draws_of_the_header_do() {
    for sc in scrolls() {
        written(&sc);
    }
}

#[test]
#[ignore = "needs the reference ROM image"]
fn on_the_reference_os_a_partial_draw_past_the_table_is_as_deep_as_the_enters_chain() {
    for (sc_set, built) in [
        (scrolls()[..4].to_vec(), dist_lib::built()),
        (scrolls()[4..5].to_vec(), dist_edge::built()),
        (scrolls()[5..].to_vec(), dist_edge::built()),
    ] {
        let lib = lib_of(built);
        let on_theorem = |label: &str| {
            let mut list = crate::list_rig::Lister::on_rom_of(built, 0);
            list.open_on_rom();
            let mut walker = Walker::new(list, 0, built);
            walker.gap = 600_000;
            walker.mirrored = false;
            walker.goto(index_of(&lib, label));
            walker.hold_preview();
            walker.open();
            walker
        };
        for mask in [true, false] {
            for speed in [0, 1] {
                let got = figures_past(&on_theorem, &sc_set, speed, mask);
                same_past(
                    &got,
                    &sc_set,
                    mask,
                    true,
                    &format!("ROM, masked {mask}, speed {speed}"),
                );
            }
        }
    }
}
