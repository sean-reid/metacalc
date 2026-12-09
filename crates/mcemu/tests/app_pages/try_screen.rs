//! The proving screen Try opens, through the shell: keys from the list, every frame compared with the
//! host model with its candidate search switched off, and the variables the OS holds before, during and
//! after. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::list_rig::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_exact::exact_key;
use crate::try_ring_cost::TS_COUNT_WALK;
use crate::try_views::{ARITY_COPY, Account, BLANK_THIRD_KEY, SHAPE_NODE, SHORTER_COPY, order};
use mcemu::{Machine, Stop};
use mcui::Key;
use mcui::canvas::STATEMENT_WIDTH;
use mcui::fold::{fit_one, layout};

pub const KIND_TRY: u8 = 11;
/// The keys the Candidates view ignores; the others push a notice or switch the view (try_views.rs).
const KEYS: [u8; 5] = [UP, DOWN, LEFT, RIGHT, LETTER];

/// The app and the model on the theorem screen of assertion `n` of stage 0, the model listless.
pub fn opened(built: &'static Built, real: bool, n: usize) -> Walker {
    opened_on(built, real, 0, n)
}

/// `opened` for the list of `stage`, with a status table of the library in which every assertion is checked.
pub fn opened_on(built: &'static Built, real: bool, stage: usize, n: usize) -> Walker {
    crate::try_marked::opened_checked(built, real, stage, n)
}

pub fn word(m: &mut Machine, at: u16) -> u16 {
    let b = m.read_ram(at, 2);
    u16::from_le_bytes([b[0], b[1]])
}

pub type Vars = (Vec<(u8, Vec<u8>, Vec<u8>)>, u16);

/// The bytes of the workspace the engine writes in every resolve and nothing reads between calls: its pointers
/// and temporary (V_PA to V_FSP, V_TMP to V_BASE_ID), the frame area, and the Try screen's block, which the scan
/// changes in every idle slice. They hold what the last hypothesis
/// resolved left, which a partial draw that resolves fewer hypotheses than a full one leaves differently.
fn engine_scratch(w: &mut Walker) -> Vec<std::ops::Range<usize>> {
    let app = &mut w.list.run.shell.app;
    let at = |name: &str| usize::from(app.label(name));
    let frames = at("EG_FRAMES");
    vec![
        at("V_PA")..at("V_FSP"),
        at("V_TMP")..at("V_BASE_ID"),
        frames..frames + at("EG_FRAMES_SIZE"),
        at("EG_SIZE")..at("EG_SIZE") + at("CB_SIZE"),
    ]
}

/// Every variable of the OS's symbol table with its bytes, and the free bytes; the workspace without the
/// engine's scratch.
pub fn variables(w: &mut Walker) -> Vars {
    let scratch = engine_scratch(w);
    let m = w.list.run.m();
    let (named, low) = (word(m, 0x9830), word(m, 0x982E));
    let mut at = 0xFE66;
    let mut out = Vec::new();
    while at > low {
        let b = m.read_ram(at - 6, 7);
        if at > named {
            at -= 9;
            continue;
        }
        let len = u16::from(b[0]);
        let name = m.read_ram(at - 6 - len, usize::from(len));
        let data = u16::from_le_bytes([b[3], b[2]]);
        if b[1] != 0 {
            let pages: Vec<u8> = [b[1], b[1] + 1]
                .iter()
                .flat_map(|&p| m.read_flash(p, 0, 0x4000))
                .collect();
            let from = usize::from(data - 0x4000) + 10 + name.len();
            let size = usize::from(u16::from_le_bytes([pages[from], pages[from + 1]]));
            let mut bytes = vec![b[1]];
            bytes.extend_from_slice(&pages[from..from + 2 + size]);
            out.push((b[6], name, bytes));
            at -= 7 + len;
            continue;
        }
        let size = usize::from(word(m, data));
        let mut bytes = m.read_ram(data + 2, size);
        if name.iter().rev().eq(b"MCWORK") {
            for r in &scratch {
                bytes[r.clone()].fill(0);
            }
        }
        out.push((b[6], name, bytes));
        at -= 7 + len;
    }
    let free = word(m, 0x9828) + 1 - word(m, 0x9824);
    (out, free)
}

/// `a` equals `b`, or the first variable and the offsets where its bytes differ are named.
#[track_caller]
pub fn same_vars(what: &str, a: &Vars, b: &Vars) {
    assert_eq!(a.0.len(), b.0.len(), "{what}: the count of variables");
    for (x, y) in a.0.iter().zip(&b.0) {
        let at: Vec<usize> = (0..x.2.len().min(y.2.len()))
            .filter(|&i| x.2[i] != y.2[i])
            .collect();
        assert!(
            x.0 == y.0 && x.1 == y.1 && x.2.len() == y.2.len() && at.is_empty(),
            "{what}: variable {:?} differs at offsets {at:?} of {} and {} bytes: {:?} against {:?}",
            x.1,
            x.2.len(),
            y.2.len(),
            at.iter().map(|&i| x.2[i]).collect::<Vec<_>>(),
            at.iter().map(|&i| y.2[i]).collect::<Vec<_>>()
        );
    }
    assert_eq!(a.1, b.1, "{what}: free bytes");
}

pub fn names(w: &mut Walker) -> Vec<Vec<u8>> {
    variables(w)
        .0
        .into_iter()
        .filter(|v| v.0 == 0x15)
        .map(|v| v.1.into_iter().rev().collect())
        .collect()
}

/// The regions the screen's keys must not change, by the label file. In SCR_VARS the framework's scratch
/// (scr_status, scr_vec, scr_de: the last dispatch's status, routine and DE) is zeroed, since it holds
/// whichever routine ran last.
pub fn regions(w: &mut Walker) -> Vec<Vec<u8>> {
    let app = &mut w.list.run.shell.app;
    let scratch: Vec<u16> = ["scr_status", "scr_vec", "scr_de"]
        .iter()
        .map(|n| app.label(n))
        .collect();
    ["SCR_VARS", "SCR_STACK", "UI_FRAME"]
        .iter()
        .map(|name| {
            let at = app.label(name);
            let size = usize::from(app.label(&format!("{name}_SIZE")));
            let mut bytes = app.peek(at, size);
            if *name == "SCR_VARS" {
                for (&label, len) in scratch.iter().zip([1, 2, 2]) {
                    let from = usize::from(label - at);
                    bytes[from..from + len].fill(0);
                }
            }
            bytes
        })
        .collect()
}

/// The rows the model's fit gives the root goal, and whether it folds.
pub fn shape(lib: &mcui::data::Lib, n: usize) -> (usize, bool) {
    let statement = lib.statement(n);
    let all = statement.all();
    let goal = all[statement.hyps.len()];
    let folds = fit_one(goal, STATEMENT_WIDTH, 2);
    let rows = layout(goal, &folds, STATEMENT_WIDTH)
        .clipped(STATEMENT_WIDTH, 2)
        .rows();
    (rows, folds.count() > 0)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub screens: usize,
    pub notices: usize,
    pub one_row: usize,
    pub two_rows: usize,
    pub folded: usize,
}

/// Try on each assertion of `ns`, then CLEAR: every frame is the model's, the session's two variables are
/// there while the screen is, and nothing is left, nor any byte of free RAM taken, once it is gone.
pub fn every(built: &'static Built, real: bool, stage: usize, ns: &[usize]) -> Counts {
    let lib = lib_of(built);
    let mut walker = opened_on(built, real, stage, ns[0]);
    let mut counts = Counts::default();
    for (i, &n) in ns.iter().enumerate() {
        if i > 0 {
            walker.back();
            crate::theorem_rig::calculator_model(&mut walker.list.ui);
            walker.hold_preview();
            walker.goto(n);
            walker.hold_preview();
            walker.open();
        }
        let before = variables(&mut walker);
        let appvars = names(&mut walker).len();
        let depth = walker.list.run.depth();
        assert!(walker.key(F4, Key::F4), "assertion {n}: a frame is drawn");
        assert_eq!(walker.list.run.depth(), depth + 1);
        if walker.list.run.top_kind() == KIND_TRY {
            let vars = names(&mut walker);
            assert!(
                vars.contains(&b"MCWORK".to_vec()),
                "assertion {n}: the workspace"
            );
            assert_eq!(vars.len(), appvars + 2, "assertion {n}: the two variables");
            let (rows, folded) = shape(&lib, n);
            counts.screens += 1;
            counts.one_row += usize::from(rows == 1);
            counts.two_rows += usize::from(rows == 2);
            counts.folded += usize::from(folded);
        } else {
            counts.notices += 1;
            assert_eq!(
                variables(&mut walker),
                before,
                "assertion {n}: a refusal makes nothing"
            );
        }
        assert!(walker.key(CLEAR, Key::Clear), "assertion {n}: CLEAR pops");
        assert_eq!(walker.list.run.top_kind(), KIND_THEOREM);
        assert_eq!(
            variables(&mut walker),
            before,
            "assertion {n}: nothing is left"
        );
    }
    counts
}

fn the_root_frame_of_every_assertion_of_the_proofs_fixtures_first_stage_is_the_models(real: bool) {
    let built = proofs_three();
    let end = built.stages[0].end;
    let counts = every(built, real, 0, &(0..end).collect::<Vec<_>>());
    println!("fixture of {end}: {counts:?}");
    assert_eq!(counts.screens + counts.notices, end);
    assert_eq!(
        counts,
        Counts {
            screens: 18,
            notices: 6,
            one_row: 17,
            two_rows: 1,
            folded: 0
        }
    );
}

#[test]
fn root_frames_stub() {
    the_root_frame_of_every_assertion_of_the_proofs_fixtures_first_stage_is_the_models(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn root_frames_real() {
    the_root_frame_of_every_assertion_of_the_proofs_fixtures_first_stage_is_the_models(true);
}

/// A theorem of the fixture the Try screen opens on.
fn a_theorem(built: &'static Built) -> usize {
    let lib = lib_of(built);
    (0..lib.len())
        .find(|&n| lib.is_theorem(n) && !facts(&lib, n).large && !lib.statement(n).hyps.is_empty())
        .expect("the fixture has a theorem")
}

fn every_other_key_changes_nothing(real: bool) {
    let built = proofs_three();
    let n = a_theorem(built);
    let mut walker = opened(built, real, n);
    assert!(walker.key(F4, Key::F4));
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    crate::try_pending::follow_scan(&mut walker.list, "before the keys");
    for scan in KEYS {
        let blits = walker.list.run.blits();
        let (vars, frame) = (variables(&mut walker), walker.list.run.frame());
        let regs = regions(&mut walker);
        walker.tap(scan);
        walker.list.run.run(300_000);
        assert_eq!(
            walker.list.run.blits(),
            blits,
            "{scan:02X}: nothing is drawn"
        );
        assert_eq!(
            walker.list.run.top_kind(),
            KIND_TRY,
            "{scan:02X}: the screen stays"
        );
        same_vars(&format!("{scan:02X}"), &variables(&mut walker), &vars);
        assert_eq!(walker.list.run.frame(), frame, "{scan:02X}: the frame");
        assert_eq!(regions(&mut walker), regs, "{scan:02X}: the regions");
    }
}

#[test]
fn other_keys_stub() {
    every_other_key_changes_nothing(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn other_keys_real() {
    every_other_key_changes_nothing(true);
}

/// 2nd+QUIT with the screen up, on the OS `real` names.
pub fn put_away(run: &mut crate::checkrig::Run, real: bool) {
    if real {
        run.press_us(SECOND, 150_000);
        run.step_us(1_500_000);
        run.press_us(MODE, 150_000);
        run.step_us(1_500_000);
    } else {
        run.m().press_key(SECOND);
        run.run(200_000);
        run.m().release_key(SECOND);
        run.run(300_000);
        run.m().press_key(MODE);
        assert_eq!(
            run.m().run_app(3_000_000).stop,
            Stop::Exited,
            "the app left"
        );
    }
}

fn the_putaway_with_the_screen_up_leaves_no_workspace(real: bool) {
    let built = proofs_three();
    let n = a_theorem(built);
    let mut walker = opened(built, real, n);
    assert!(walker.key(F4, Key::F4));
    assert!(names(&mut walker).contains(&b"MCWORK".to_vec()));
    put_away(&mut walker.list.run, real);
    assert!(
        !names(&mut walker).contains(&b"MCWORK".to_vec()),
        "2nd+QUIT closes the session"
    );
}

#[test]
fn putaway_stub() {
    the_putaway_with_the_screen_up_leaves_no_workspace(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn putaway_real() {
    the_putaway_with_the_screen_up_leaves_no_workspace(true);
}

/// T-states from the key's entry to scr_key to the end of the blit of the frame it draws, on the reference OS.
pub fn timed_try(walker: &mut Walker) -> u32 {
    timed_try_counted(walker).0
}

/// `timed_try` and the far calls from page 4 to the engine's page that the window made, counted to the end of the window
/// and not through the scan's slices that run after it.
pub fn timed_try_counted(walker: &mut Walker) -> (u32, u32) {
    walker
        .list
        .run
        .count_far_calls(crate::app::TRY_PAGE, "far_page3");
    let calls = walker.list.run.far_calls();
    let before = walker.list.shown();
    let blits = walker.list.run.blits();
    walker.list.ui.press(Key::F4);
    walker.list.log.push(Key::F4);
    let want = walker.list.shown();
    walker.list.run.shell.expect_model(before, want.clone());
    let entered = tap(&mut walker.list, F4);
    for _ in 0..2_000 {
        if walker.list.run.blits() > blits {
            break;
        }
        walker.list.run.run(2_000);
    }
    assert!(walker.list.run.blits() > blits, "the frame was drawn");
    let end = walker.list.run.m().clock();
    let calls = walker.list.run.far_calls() - calls;
    walker.list.run.run(300_000);
    (end.wrapping_sub(entered.clock), calls)
}

/// The cost of Try to the first frame over `ns`, with the assertion each belongs to, for those that open
/// the screen and not a notice.
pub fn costs(built: &'static Built, real: bool, stage: usize, ns: &[usize]) -> Vec<(u32, usize)> {
    let mut walker = opened_on(built, real, stage, ns[0]);
    let mut out = Vec::new();
    for (i, &n) in ns.iter().enumerate() {
        if i > 0 {
            walker.back();
            crate::theorem_rig::calculator_model(&mut walker.list.ui);
            walker.hold_preview();
            walker.goto(n);
            walker.hold_preview();
            walker.open();
        }
        let cost = timed_try(&mut walker);
        if walker.list.run.top_kind() == KIND_TRY {
            out.push((cost, n));
        }
        assert!(walker.key(CLEAR, Key::Clear), "assertion {n}: CLEAR pops");
    }
    out
}

/// Every `step`th assertion of ring's list from `first`.
fn sample(first: usize, step: usize) -> Vec<usize> {
    (first..3326).step_by(step).collect()
}

/// Ring's list of the stage that holds all of it: every 97th assertion from the third, the goals of which are one
/// row, two rows and, for one of them, folded.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_root_frame_of_a_sample_of_the_shipped_library_is_the_models() {
    let counts = every(shipped_staged(), true, 2, &sample(3, 97));
    println!("shipped sample: {counts:?}");
    assert_eq!(
        counts,
        Counts {
            screens: 29,
            notices: 6,
            one_row: 19,
            two_rows: 10,
            folded: 1
        }
    );
}

/// Polled and banded by `within` (2% below, 1% above): the median and the worst of Try over the sample of 29 theorems.
/// The exact test of the same key, over theorems 488 and 2622 which are that median and worst, is
/// `try_and_clear_end_at_the_blit_are_the_calls_times_the_crossing`.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn try_to_the_first_frame_costs_what_it_prints_on_ring() {
    let built = shipped_staged();
    let lib = lib_of(built);
    let ns: Vec<usize> = sample(3, 97)
        .into_iter()
        .filter(|&n| lib.is_theorem(n) && !facts(&lib, n).large)
        .collect();
    let mut all = costs(built, true, 2, &ns);
    all.sort();
    let (median, worst) = (all[all.len() / 2], all[all.len() - 1]);
    println!(
        "ring sample of {}: median {median:?}, worst {worst:?}",
        all.len()
    );
    assert_eq!((all.len(), median.1, worst.1), (29, 488, 2622));
    // The full draw spends 4,866 less (the third key's label 4,746, a shorter copy 120), and the polled end moves by up to a poll.
    // From 558,880: the rig's status table adds 5,961 and the Z80 -46. The window ends at the first poll after the blit starts, a
    // poll being 334 µs or 2,004 T-states, so ty_library's 611, which every exact window holds, moves the end by nothing here
    // and the -46 is the drift. The worst, from 890,553, takes 5,956 and -92.
    within("ring median", median.0, 560_788);
    within("ring worst", worst.0, 892_404);
}

/// T-states from CLEAR's key to the end of the blit of the theorem frame it draws, on the reference OS.
fn timed_clear(walker: &mut Walker) -> u32 {
    crate::try_pending::follow_scan(&mut walker.list, "before CLEAR");
    let (before, blits) = (walker.list.shown(), walker.list.run.blits());
    walker.list.ui.press(Key::Clear);
    walker.list.log.push(Key::Clear);
    let want = walker.list.shown();
    walker.list.run.shell.expect_model(before, want);
    let entered = tap(&mut walker.list, CLEAR);
    for _ in 0..2_000 {
        if walker.list.run.blits() > blits {
            break;
        }
        walker.list.run.run(2_000);
    }
    assert!(walker.list.run.blits() > blits, "the frame was drawn");
    let end = walker.list.run.m().clock();
    walker.list.run.run(300_000);
    end.wrapping_sub(entered.clock)
}

/// What Try to the first frame and CLEAR cost on the reference OS at 6 MHz, for the fixture's assertion
/// 6 (one goal row, three hypotheses), printed. Both end at a poll after the blit starts, so the pins are polled; the
/// test of the windows that end at the blit is below.
fn costs_of_the_fixture_theorem() -> (u32, u32) {
    let mut walker = opened(proofs_three(), true, 6);
    let try_cost = timed_try(&mut walker);
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    let clear = timed_clear(&mut walker);
    assert_eq!(walker.list.run.top_kind(), KIND_THEOREM);
    println!("fixture assertion 6: Try {try_cost} T-states, CLEAR {clear}");
    (try_cost, clear)
}

/// Polled and banded by `within` (2% below, 1% above): Try and CLEAR on the fixture. The exact test of the same keys is
/// `try_and_clear_end_at_the_blit_are_the_calls_times_the_crossing`.
#[test]
#[ignore = "needs the reference ROM image"]
fn try_and_clear_cost_what_they_print_on_the_fixture() {
    let (try_cost, clear) = costs_of_the_fixture_theorem();
    println!("fixture polled: Try {try_cost}, CLEAR {clear}");
    // Try loses the full draw's 4,866 and its polled end moves with it; CLEAR draws the theorem screen and is unchanged.
    // From 321,773 and 406,051: the rig's status table adds 6,099 and 12,078 (the OS's lookups, creates and deletes walk one
    // more entry), the Z80 2,039 to Try, ty_library's 611 and 1,428 more because it moves the blit's start past a poll (334 µs,
    // 2,004 T-states) and the end to the next, and nothing to CLEAR.
    within("Try to the first frame", try_cost, 323_862);
    within("CLEAR to the theorem frame", clear, 418_129);
}

#[test]
fn a_workspace_over_the_old_hook_addresses_leaves_the_rigs_hooks_and_counters() {
    let mut walker = opened(proofs_three(), false, 6);
    let before = walker.list.run.blits();
    assert!(walker.key(F4, Key::F4), "a frame is drawn");
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    let m = &mut walker.list.run.shell.app.m;
    let work = m.read_var("MCWORK").expect("the workspace exists");
    let end = usize::from(work.pointer) + 2 + work.data.len();
    assert!(
        work.pointer < 0xB440 && end > 0xB600,
        "MCWORK {:04X} to {end:04X} lies over where the hooks were",
        work.pointer
    );
    assert!(walker.key(CLEAR, Key::Clear), "CLEAR comes back");
    assert!(
        walker.list.run.blits() >= before + 2,
        "the counter counts on"
    );
}

/// Try to the first frame and CLEAR on the fixture's assertion 6, and Try on ring's median and worst theorem of the
/// sample above, each from the key to the instruction after the blit, less handlers and their acceptance: main's figure,
/// the head's and the engine calls. The figures above end at a poll, so they are polled.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn try_and_clear_end_at_the_blit_are_the_calls_times_the_crossing() {
    let mut walker = opened(proofs_three(), true, 6);
    let tried = exact_key(&mut walker, F4, Key::F4);
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    let cleared = exact_key(&mut walker, CLEAR, Key::Clear);
    assert_eq!(walker.list.run.top_kind(), KIND_THEOREM);
    println!("EXACT fixture: Try {tried:?}, CLEAR {cleared:?}");
    FIXTURE_TRY.holds_figures("fixture Try", tried.cost, tried.calls, tried.interrupts);
    FIXTURE_CLEAR.holds_figures(
        "fixture CLEAR",
        cleared.cost,
        cleared.calls,
        cleared.interrupts,
    );
    let built = shipped_staged();
    for (n, account) in [(488, RING_MEDIAN), (2622, RING_WORST)] {
        let mut walker = opened_on(built, true, 2, n);
        let tried = exact_key(&mut walker, F4, Key::F4);
        assert_eq!(walker.list.run.top_kind(), KIND_TRY);
        println!("EXACT ring theorem {n}: Try {tried:?}");
        account.holds_figures(
            &format!("ring theorem {n}"),
            tried.cost,
            tried.calls,
            tried.interrupts,
        );
    }
}

/// The fixture's Try moved from 390,216 to 390,282 (+66, in `left`, 20,704 to 20,770): ty_finish zeroes bytes 10 and 11 of
/// a key's frame before its first call.
const FIXTURE_TRY: Account = Account::new(362_253, 390_282 + TS_COUNT_WALK as u32, 9, 7)
    .moved(SHORTER_COPY + BLANK_THIRD_KEY)
    .moved(TS_COUNT_WALK)
    .table(6_045)
    .z80(611)
    .moved(order::DRAW)
    .moved(ARITY_COPY)
    .left(20_770);
const FIXTURE_CLEAR: Account = Account::new(459_327, 481_819, 0, 9)
    .table(10_924)
    .moved(order::CLEAR)
    .left(11_544);
/// The median ring theorem's Try moved from 620,753 to 620,819 (+66, `left` 35,655 to 35,721), as the fixture's did.
const RING_MEDIAN: Account = Account::new(577_568, 620_819 + TS_COUNT_WALK as u32, 9, 11)
    .moved(SHORTER_COPY + BLANK_THIRD_KEY)
    .moved(TS_COUNT_WALK)
    .table(5_989)
    .z80(611)
    .moved(order::DRAW)
    .moved(3 * SHAPE_NODE)
    .moved(ARITY_COPY)
    .left(35_721);
/// The worst ring theorem's Try moved from 947,136 to 947,202 (+66, `left` 49,139 to 49,205), as the median's did.
const RING_WORST: Account = Account::new(889_704, 947_202 + TS_COUNT_WALK as u32, 9, 16)
    .moved(SHORTER_COPY + BLANK_THIRD_KEY)
    .moved(TS_COUNT_WALK)
    .table(5_989)
    .z80(611)
    .moved(order::DRAW)
    .moved(10 * SHAPE_NODE)
    .moved(ARITY_COPY)
    .left(49_205);

/// The same window less handlers and acceptance: main's figure, the head's and the engine calls (main's whole window
/// is 2,042,441 T-states, 340 ms).
const ISMND: Account = Account::new(2_009_288, 2_120_769 + TS_COUNT_WALK as u32, 9, 31)
    .moved(SHORTER_COPY + BLANK_THIRD_KEY)
    .moved(TS_COUNT_WALK)
    .table(5_989)
    .z80(611)
    .moved(order::DRAW)
    .moved(36 * SHAPE_NODE)
    .moved(ARITY_COPY)
    .left(100_354);
const SCREEN: &str = include_str!("../../../../app/src/screen_try.inc");

/// A fresh Try on ismnd, assertion 3243 of ring and its slowest theorem to open, from the key to the end of the blit on
/// the reference OS, the interrupt handlers included: the figure screen_try.inc's header states.
#[test]
#[ignore = "needs the reference ROM image and the built libraries: MC_LIBRARIES=<dir holding prop.mclib, pred.mclib, ring.mclib>"]
fn the_header_states_the_slowest_fresh_try_over_ring() {
    let mut walker = opened_on(shipped_staged(), true, 2, 3243);
    let tried = exact_key(&mut walker, F4, Key::F4);
    assert_eq!(walker.list.run.top_kind(), KIND_TRY);
    println!("EXACT ismnd: {tried:?}");
    ISMND.holds_figures("ismnd", tried.cost, tried.calls, tried.interrupts);
    let ms = (f64::from(tried.whole) / 6000.0).round() as u32;
    let sentence = format!(
        "{ms} ms at 6 MHz from the key to the end of the blit, ismnd's, the slowest of ring's theorems on the reference OS."
    );
    let header: String = SCREEN.replace("\n; ", " ");
    assert!(
        header.contains(&sentence),
        "screen_try.inc lacks: {sentence}"
    );
}
