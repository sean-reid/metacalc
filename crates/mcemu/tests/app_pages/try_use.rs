//! Use, the last goal and Undo on the proving screen, through the shell: every frame against the host model with
//! its candidate search off, the log in the AppVar against the model's saved form, and what a refusal, the log's
//! last step and leaving do to the session and the variables. Each body runs on the stub OS and, ignored, on the
//! reference OS.

use crate::app::*;
use crate::list_rig::Lister;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_views::*;
use crate::ui_support::same_frame;
use mcemu::{Reached, Regs};
use mcui::{Key, SavedProof};

pub const NOTICE_TRY: u8 = 9;
const OVERHEAD: usize = 15;

/// The statements of the library of these tests, after the fixture's header.
pub fn use_statements() -> String {
    let mut src = String::new();
    src += "${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}\n";
    src += "${ one.1 $e |- ph $. one $p |- ph $= one.1 $. $}\n";
    src += "${ two.1 $e |- ph $. two.2 $e |- ( ph -> ps ) $. two $p |- ps $= wph wps two.1 two.2 ax-mp $. $}\n";
    src += "${ pick.1 $e |- ph $. pick.2 $e |- ps $. pick $p |- ps $= pick.2 $. $}\n";
    src += "${ rule.1 $e |- ( ph -> ps ) $. rule $a |- ps $. $}\n";
    src += "ax-id2 $a |- ( ph -> ( ps -> ps ) ) $.\n";
    src += "nv $p |- ( ch -> ch ) $= wch wch ax-id2 $.\n";
    src +=
        "${ unk.1 $e |- ( ph -> ( ch -> ch ) ) $. unk $p |- ( ch -> ch ) $= wch wch ax-id2 $. $}\n";
    for k in 0..17 {
        src += &format!("${{ k{k}.1 $e |- ph $. k{k} $p |- ph $= k{k}.1 $. $}}\n");
    }
    src
}

pub fn built() -> &'static Built {
    static BUILT: std::sync::OnceLock<&'static Built> = std::sync::OnceLock::new();
    BUILT.get_or_init(|| around("try-use", &crate::fixture::custom(&use_statements())))
}

/// The assertion number of the label `name`.
pub fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

pub fn log_name(n: usize) -> String {
    format!("MP{n:04X}")
}

/// The AppVar `name`: the address of its size word and its bytes.
pub fn appvar(w: &mut Walker, name: &str) -> Option<(u16, Vec<u8>)> {
    appvar_in(&mut w.list, name)
}

/// `len` bytes of RAM from `at`, read from the pages the OS keeps there (page 1 below C000h, page 0 above) whatever port 5
/// maps at the moment: a stop inside a reader call has the spare page mapped over bank C.
pub fn ram_pages(m: &mut mcemu::Machine, at: u16, len: usize) -> Vec<u8> {
    (usize::from(at)..usize::from(at) + len)
        .map(|a| {
            if a < 0xC000 {
                m.ram_page(1)[a - 0x8000]
            } else {
                m.ram_page(0)[a - 0xC000]
            }
        })
        .collect()
}

/// `appvar` for a lister.
pub fn appvar_in(list: &mut Lister, name: &str) -> Option<(u16, Vec<u8>)> {
    let m = list.run.m();
    let word = |m: &mut mcemu::Machine, at: u16| {
        let b = ram_pages(m, at, 2);
        u16::from_le_bytes([b[0], b[1]])
    };
    let (named, low) = (word(m, 0x9830), word(m, 0x982E));
    let mut at = 0xFE66;
    while at > low {
        let b = ram_pages(m, at - 6, 7);
        if at > named {
            at -= 9;
            continue;
        }
        let len = usize::from(b[0]);
        let stored: Vec<u8> = ram_pages(m, at - 6 - len as u16, len)
            .into_iter()
            .rev()
            .collect();
        let data = u16::from_le_bytes([b[3], b[2]]);
        if stored == name.as_bytes() {
            let size = usize::from(word(m, data));
            return Some((data, ram_pages(m, data + 2, size)));
        }
        at -= 7 + len as u16;
    }
    None
}

pub fn sum(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |a, &b| a.wrapping_add(u16::from(b)))
}

/// A log as crates/mcedit's Trial::save writes it: the first 9 bytes of the header (magic, version and the library's
/// checksum), the theorem, the goal on screen, the steps' count, the sum, then each step as its goal byte and word.
pub fn saved(header: &[u8], n: usize, goal: u8, steps: &[(u8, u16)]) -> Vec<u8> {
    let mut out = header[..9].to_vec();
    out.extend((n as u16).to_le_bytes());
    out.push(goal);
    out.extend((steps.len() as u16).to_le_bytes());
    out.extend([0, 0]);
    for &(goal, word) in steps {
        out.push(goal);
        out.extend(word.to_le_bytes());
    }
    let check = sum(&out[..14]).wrapping_add(sum(&out[16..]));
    out[14..16].copy_from_slice(&check.to_le_bytes());
    out
}

/// The model's saved form of the proof in progress, or None when it holds none.
pub fn model_bytes(w: &Walker) -> Option<Vec<u8>> {
    w.list.ui.saved_proofs().next().map(|p| p.bytes.clone())
}

/// The log's bytes in the AppVar are the model's saved form for the same keys, and the rest of the AppVar, which
/// is as long as the log can grow, is not read.
#[track_caller]
pub fn same_log(w: &mut Walker, n: usize, what: &str) {
    let (_, bytes) = appvar(w, &log_name(n)).expect("the log is there");
    assert_eq!(bytes.len(), 304, "{what}: the log is made whole");
    let steps = usize::from(u16::from_le_bytes([bytes[12], bytes[13]]));
    match model_bytes(w) {
        Some(want) => {
            assert_eq!(want.len(), 16 + 3 * steps, "{what}: the model's steps");
            assert_eq!(&bytes[..want.len()], &want[..], "{what}: the log");
        }
        None => assert_eq!(
            steps, 0,
            "{what}: the model keeps no proof, the log no step"
        ),
    }
}

/// The bytes a refused step leaves as they were, by the label file: the session's tables and variables.
pub fn session(w: &mut Walker) -> Vec<u8> {
    let (_, work) = appvar(w, "MCWORK").expect("the workspace");
    let app = &mut w.list.run.shell.app;
    let at = |name: &str| usize::from(app.label(name));
    let mut out = work[at("EG_GOALS")..at("EG_ARITY")].to_vec();
    for (name, len) in [
        ("V_NGOAL", 1),
        ("V_NUNK", 1),
        ("V_HEAP", 2),
        ("V_NCOND", 1),
        ("V_NHYP", 1),
        ("V_NPAIR", 1),
        ("V_THEOREM", 2),
        ("V_NSYN", 1),
        ("V_NCONST", 1),
        ("V_NOPEN", 1),
        ("V_STATE", 1),
        ("V_PROV", 1),
    ] {
        out.extend(&work[at(name)..at(name) + len]);
    }
    out
}

/// The frame as text, for the one who reads the run.
pub fn show(what: &str, frame: &[u8]) {
    println!("{what}");
    for y in 0..64 {
        let row: String = (0..96)
            .map(|x| {
                if frame[y * 12 + x / 8] & (0x80 >> (x % 8)) != 0 {
                    '#'
                } else {
                    '.'
                }
            })
            .collect();
        println!("{row}");
    }
}

/// A routine called on `page` with the workspace at `ix`, from the machine where the shell waits for a key, which keeps
/// its registers.
pub fn engine(w: &mut Walker, page: u8, entry: &str, a: u8, hl: u16, bc: u16, ix: u16) -> u8 {
    let app = &mut w.list.run.shell.app;
    let saved = app.m.regs();
    let bank = app.m.in_port(0x06);
    let (driver, stack) = (app.driver, app.stack);
    let [ixl, ixh] = ix.to_le_bytes();
    let [tl, th] = app.label(entry).to_le_bytes();
    let [sl, sh] = STOP.to_le_bytes();
    let m = &mut app.m;
    m.load_ram(driver, &[0xDD, 0x21, ixl, ixh, 0xCD, tl, th, 0xC3, sl, sh]);
    m.out_port(0x06, page);
    m.set_regs(&Regs {
        af: u16::from(a) << 8 | 0xFF,
        bc,
        de: 0x1234,
        hl,
        ix,
        iy: 0x89F0,
        sp: stack,
        pc: driver,
        af2: 0x2222,
        bc2: 0x3333,
        de2: 0x4444,
        hl2: 0x5555,
        i: 0xFF,
        iff1: 0,
        iff2: 0,
        im: 1,
    });
    assert_eq!(
        m.run_to(page, STOP, 200_000_000),
        Reached::Target,
        "{entry}"
    );
    let status = (m.regs().af >> 8) as u8;
    m.out_port(0x06, bank);
    m.set_regs(&saved);
    status
}

/// Where the engine call stops: an address near the end of the page that no code of the app runs at.
const STOP: u16 = 0x7FE0;

fn frame_addr(w: &mut Walker) -> u16 {
    let depth = w.list.run.depth() as u16;
    w.list.run.shell.app.label("SCR_STACK") + 16 * (depth - 1)
}

/// Waits for the frame a tap draws and lets the blit finish.
pub fn settle(w: &mut Walker) {
    crate::try_pending::next_try_blit(&mut w.list);
    w.list.run.run(300_000);
}

/// The proving screen of `theorem` in the Candidates view, in both the app and the model, after `steps` that the
/// engine took from the start: the model opens the saved proof, the app is given the same bytes and replays them.
/// The goal on screen is `goal`. The goal is put under the scan by resetting it, as a landing does.
pub fn seeded(real: bool, theorem: &str, steps: &[(u8, u16)], goal: u8) -> (Walker, usize) {
    let n = number(theorem);
    let mut w = opened(built(), real, n);
    let header = {
        let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
        h.splice(0..0, *b"MCTP\x01");
        h
    };
    let bytes = saved(&header, n, goal, steps);
    w.list
        .ui
        .restore_proof(SavedProof {
            library: 0,
            bytes: bytes.clone(),
        })
        .expect("the model takes the saved proof");
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    w.tap(F4);
    settle(&mut w);
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    drain_scan(&mut w.list, "before the seeded steps");
    let (work, _) = appvar(&mut w, "MCWORK").expect("the workspace");
    let (log, was) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(
        &was[..9],
        &header[..9],
        "the library's checksum is the app's"
    );
    w.list.run.shell.app.poke(log + 2, &bytes);
    let len = bytes.len() as u16;
    assert_eq!(
        engine(&mut w, KERNEL_PAGE, "eg_open", 0, log + 2, len, work + 2),
        0
    );
    assert_eq!(
        engine(&mut w, KERNEL_PAGE, "eg_replay", 0, log + 2, 0, work + 2),
        0
    );
    let at = frame_addr(&mut w);
    w.list.run.shell.app.poke(at + 5, &[goal]);
    let app = &mut w.list.run.shell.app;
    let (base, goal_at) = (app.label("TY_BASE"), app.label("TY_GOAL"));
    app.poke(base, &(work + 2).to_le_bytes());
    app.poke(goal_at, &[goal]);
    engine(&mut w, TRY_PAGE, "ty_reset", 0, 0, 0, 0);
    let redraw = if goal == 0xFF { [F5, CLEAR] } else { [F2, F2] };
    for scan in redraw {
        w.tap(scan);
        settle(&mut w);
    }
    follow_scan(&mut w.list, "the screen after the seeded steps");
    (w, n)
}

/// Enter or F1 on the hypothesis `hyp`, in the Hyps view, compared with the model.
#[track_caller]
pub fn use_hyp(w: &mut Walker, hyp: usize, scan: u8, key: Key) {
    assert!(w.key(F2, Key::F2), "the Hyps view");
    for _ in 0..hyp {
        assert!(w.key(DOWN, Key::Down));
    }
    assert!(w.key(scan, key), "Use draws");
}

fn use_finishes_a_theorem_whose_conclusion_is_a_hypothesis_and_undo_takes_it_back(real: bool) {
    let n = number("one");
    let mut w = opened(built(), real, n);
    let before = variables(&mut w);
    assert!(w.key(F4, Key::F4));
    use_hyp(&mut w, 0, ENTER, Key::Enter);
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    let frame = w.frame();
    assert_eq!(
        (frame[FRAME_GOAL], frame[FRAME_VIEW]),
        (0xFF, 0),
        "no goal, the Candidates view"
    );
    show("Proof finished", &w.list.run.frame());
    same_log(&mut w, n, "after Use");
    for (scan, key) in [
        (ENTER, Key::Enter),
        (F1, Key::F1),
        (F2, Key::F2),
        (F3, Key::F3),
        (UP, Key::Up),
        (DOWN, Key::Down),
        (LEFT, Key::Left),
        (RIGHT, Key::Right),
    ] {
        assert!(!w.key(scan, key), "{key:?} with no goal draws nothing");
    }
    same_log(&mut w, n, "after the keys with no goal");
    crate::tree_rig::open_tree(&mut w, "Tree with no goal");
    assert!(w.key(F5, Key::F5), "F5 back to Candidates");
    assert!(w.key(F4, Key::F4), "Undo draws");
    show("after Undo", &w.list.run.frame());
    assert_eq!(w.frame()[FRAME_GOAL], 0, "the goal is open again");
    same_log(&mut w, n, "after Undo");
    notice_and_back(&mut w, F4, Key::F4, "nothing left to undo");
    assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
    assert_eq!(
        variables(&mut w),
        before,
        "every step undone leaves no AppVar and the free RAM as it was"
    );
    assert!(w.key(F4, Key::F4));
    use_hyp(&mut w, 0, F1, Key::F1);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "F1 is Use as Enter is");
    assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves with a step taken");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
    let (_, kept) = appvar(&mut w, &log_name(n)).expect("the log stays");
    assert_eq!(
        Some(kept.clone()),
        model_bytes(&w),
        "the log is the saved proof"
    );
    assert_eq!(kept.len(), 16 + 3);
    let after = variables(&mut w);
    assert_eq!(
        after.0.len(),
        before.0.len() + 1,
        "the log is the one variable more"
    );
    assert_eq!(
        usize::from(before.1 - after.1),
        OVERHEAD + kept.len(),
        "the free RAM is what it was less the AppVar"
    );
    assert!(appvar(&mut w, "MCWORK").is_none(), "the workspace is gone");
    // The proof Use saved opens by replay, finished, and leaves the log as it was.
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    assert!(settled(&mut w, &want, "Try on the saved proof").len() > 1);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF, "the proof is finished");
    assert!(w.key(CLEAR, Key::Clear));
    same_vars("the saved log is left as it is", &variables(&mut w), &after);
}

#[test]
fn use_stub() {
    use_finishes_a_theorem_whose_conclusion_is_a_hypothesis_and_undo_takes_it_back(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn use_real() {
    use_finishes_a_theorem_whose_conclusion_is_a_hypothesis_and_undo_takes_it_back(true);
}

fn a_refused_use_shows_the_models_notice_and_changes_nothing(real: bool) {
    let n = number("pick");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(F2, Key::F2));
    let (vars, frame) = (variables(&mut w), w.frame());
    let (session_was, log_was) = (session(&mut w), appvar(&mut w, &log_name(n)));
    assert!(w.key(ENTER, Key::Enter), "the notice is drawn");
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    assert_eq!(w.frame()[..3], [KIND_NOTICE, NOTICE_TRY, 7], "No match");
    assert!(w.key(CLEAR, Key::Clear));
    assert_eq!(w.list.run.top_kind(), KIND_TRY);
    assert_eq!(w.frame(), frame, "the frame is as it was");
    assert_eq!(session(&mut w), session_was, "the session");
    assert_eq!(appvar(&mut w, &log_name(n)), log_was, "the log");
    let after = variables(&mut w);
    assert_eq!(after.1, vars.1, "free RAM");
    assert_eq!(after.0.len(), vars.0.len());
    same_log(&mut w, n, "after the refusal");
    assert!(w.key(DOWN, Key::Down));
    assert!(w.key(ENTER, Key::Enter), "the second hypothesis closes it");
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    same_log(&mut w, n, "after Use");
}

#[test]
fn refusal_stub() {
    a_refused_use_shows_the_models_notice_and_changes_nothing(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn refusal_real() {
    a_refused_use_shows_the_models_notice_and_changes_nothing(true);
}

/// A log of `steps` steps of the pattern a test can tell apart.
fn pattern(header: &[u8], n: usize, steps: usize) -> Vec<u8> {
    let all: Vec<(u8, u16)> = (0..steps)
        .map(|i| (0x80, 0x4000 | (i as u16 & 0xFF)))
        .collect();
    saved(header, n, 0, &all)
}

fn the_log_takes_the_step_that_fills_it_and_the_next_is_refused_untouched(real: bool) {
    let n = number("one");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(F2, Key::F2));
    let (log, was) = appvar(&mut w, &log_name(n)).expect("the log");
    let (full, under) = (pattern(&was, n, 96), pattern(&was, n, 95));
    assert_eq!((full.len(), under.len()), (304, 301), "the boundary");
    w.list.run.shell.app.poke(log + 2, &under);
    assert!(w.key(ENTER, Key::Enter), "the 96th step is taken");
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    let mut steps: Vec<(u8, u16)> = (0..95)
        .map(|i| (0x80, 0x4000 | (i as u16 & 0xFF)))
        .collect();
    steps.push((0x80, 0x4000));
    let (_, got) = appvar(&mut w, &log_name(n)).unwrap();
    assert_eq!(got, saved(&was, n, 0xFE, &steps), "the log of 96 steps");
    // The 97th: the log is as full as it holds and the next press is refused before the engine runs.
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(F2, Key::F2));
    let (log, _) = appvar(&mut w, &log_name(n)).unwrap();
    w.list.run.shell.app.poke(log + 2, &full);
    let vars = variables(&mut w);
    w.tap(ENTER);
    let drawn = crate::try_pending::next_try_blit(&mut w.list);
    w.list.run.run(2_000);
    same_frame(
        "the 97th step",
        &drawn,
        &model::notice("Use", "Its proof is too large"),
    );
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    same_vars("the 97th step", &variables(&mut w), &vars);
}

#[test]
fn boundary_stub() {
    the_log_takes_the_step_that_fills_it_and_the_next_is_refused_untouched(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn boundary_real() {
    the_log_takes_the_step_that_fills_it_and_the_next_is_refused_untouched(true);
}

/// The goals ax-mp's apply on the goal 0 of `two` leaves, as the engine and the model number them.
pub const APPLY: fn(usize) -> (u8, u16) = |ax_mp| (0x80, ax_mp as u16);

fn two_goals_use_use_and_undo_follow_the_model_and_the_save_is_taken_each_time(real: bool) {
    let steps = [APPLY(number("ax-mp"))];
    let (mut w, n) = seeded(real, "two", &steps, 2);
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    use_hyp(&mut w, 1, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 1, "the goal that is left");
    same_log(&mut w, n, "after the first Use");
    use_hyp(&mut w, 0, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    show("Proof finished after two Uses", &w.list.run.frame());
    same_log(&mut w, n, "after the second Use");
    assert!(w.key(F4, Key::F4), "Undo");
    assert_eq!(
        w.frame()[FRAME_GOAL],
        1,
        "the second Use is taken back, not the first"
    );
    show("after the first Undo", &w.list.run.frame());
    same_log(&mut w, n, "after the first Undo");
    assert!(
        undo_settled(&mut w, "Undo by replay") > 1,
        "a replay draws its pending frame"
    );
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    same_log(&mut w, n, "after the second Undo");
    assert!(undo_settled(&mut w, "Undo of the seeded apply") > 1);
    assert_eq!(w.frame()[FRAME_GOAL], 0);
    same_log(&mut w, n, "after the third Undo");
    notice_and_back(&mut w, F4, Key::F4, "nothing left");
}

#[test]
fn two_goals_stub() {
    two_goals_use_use_and_undo_follow_the_model_and_the_save_is_taken_each_time(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn two_goals_real() {
    two_goals_use_use_and_undo_follow_the_model_and_the_save_is_taken_each_time(true);
}

fn an_undo_after_a_refused_use_takes_back_the_step_before_it(real: bool) {
    let steps = [APPLY(number("ax-mp"))];
    let (mut w, n) = seeded(real, "two", &steps, 2);
    use_hyp(&mut w, 1, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    assert!(w.key(F2, Key::F2));
    assert!(w.key(DOWN, Key::Down));
    assert!(
        w.key(ENTER, Key::Enter),
        "ph does not match the second hypothesis"
    );
    assert_eq!(w.list.run.top_kind(), KIND_NOTICE);
    assert!(w.key(CLEAR, Key::Clear));
    let (session_was, vars) = (session(&mut w), variables(&mut w));
    assert!(undo_settled(&mut w, "Undo with the copy gone replays") > 1);
    assert_eq!(w.frame()[FRAME_GOAL], 2);
    same_log(&mut w, n, "after the Undo");
    assert_ne!(session(&mut w), session_was, "the step is taken back");
    assert_eq!(variables(&mut w).1, vars.1);
}

#[test]
fn undo_after_refusal_stub() {
    an_undo_after_a_refused_use_takes_back_the_step_before_it(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn undo_after_refusal_real() {
    an_undo_after_a_refused_use_takes_back_the_step_before_it(true);
}

/// The log's bytes and the model's saved form of the same proof.
type Kept = (Vec<u8>, Option<Vec<u8>>);

/// A session on `one` left by 2nd+QUIT, with a step taken or not: the free RAM afterwards and the log if there is one.
fn put_away_after(real: bool, step: bool) -> (u16, Option<Kept>) {
    let n = number("one");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4));
    if step {
        use_hyp(&mut w, 0, ENTER, Key::Enter);
    }
    let want = model_bytes(&w);
    put_away(&mut w.list.run, real);
    assert!(
        appvar(&mut w, "MCWORK").is_none(),
        "2nd+QUIT closes the session"
    );
    let kept = appvar(&mut w, &log_name(n)).map(|(_, bytes)| (bytes, want));
    (variables(&mut w).1, kept)
}

fn the_putaway_with_a_step_taken_keeps_the_log_and_gives_the_workspace_back(real: bool) {
    let (bare, none) = put_away_after(real, false);
    assert!(none.is_none(), "a proof with no step leaves no AppVar");
    let (free, kept) = put_away_after(real, true);
    let (bytes, want) = kept.expect("the log stays");
    assert_eq!(
        Some(bytes.clone()),
        want,
        "the log is cut to the saved proof"
    );
    if real {
        // After the reference OS has left the app its free memory pointers do not hold what they held in it.
        return;
    }
    assert_eq!(
        usize::from(bare - free),
        OVERHEAD + bytes.len(),
        "the free RAM is what the same putaway with no step leaves, less the AppVar"
    );
}

#[test]
fn putaway_use_stub() {
    the_putaway_with_a_step_taken_keeps_the_log_and_gives_the_workspace_back(false);
}

#[test]
#[ignore = "needs the reference ROM image"]
fn putaway_use_real() {
    the_putaway_with_a_step_taken_keeps_the_log_and_gives_the_workspace_back(true);
}

/// Use, Undo and CLEAR with a step taken on the one hypothesis theorem, each from the key's entry to scr_key to the
/// end of its blit on the reference OS: main's figure, the head's, the engine calls and the interrupts taken in the
/// window, less the handlers and their acceptance.
#[test]
#[ignore = "needs the reference ROM image"]
fn use_and_undo_cost_what_they_print() {
    let n = number("one");
    let mut w = opened(built(), true, n);
    assert!(w.key(F4, Key::F4));
    assert!(w.key(F2, Key::F2));
    let used = timed_to_the_end_of_the_blit(&mut w, ENTER, Key::Enter);
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    let undone = timed_to_the_end_of_the_blit(&mut w, F4, Key::F4);
    assert_eq!(w.frame()[FRAME_GOAL], 0);
    assert!(w.key(F2, Key::F2));
    assert!(w.key(ENTER, Key::Enter));
    let leave = timed_to_the_end_of_the_blit(&mut w, CLEAR, Key::Clear);
    for (what, got, account) in [
        ("Use", used, USE),
        ("Undo", undone, UNDO),
        ("CLEAR with a step", leave, CLEAR_STEP),
    ] {
        account.holds(what, &got);
    }
}

/// What the finish adds to a Use that ends a proof with no unknown to bind: eg_finish's setup and recheck and the second log
/// screen write, less the crossings of the two calls (step.rs has the same term).
const FINISH_NOTHING_TO_BIND: i32 = 6_936 - 2 * CROSSING as i32;
/// Old and new. Use moved from 290,084 (9 engine calls) to 296,957 (11 calls) with the finish, then to 297,067 (+110, ty_finish's
/// zeroing of bytes 10 and 11 before its first call): the finish's own cost is FINISH_NOTHING_TO_BIND and `left` holds the
/// rest, 3,941 + 110 less it. Undo in the same test went from 310,199 to 310,217 (+18, the landing's test of FFh).
const USE: Account = Account::new(288_334, 297_067, 11, 7)
    .moved(SHORTER_COPY)
    .table(2_132)
    .moved(order::ENTER + order::DRAW)
    .moved(FINISH_NOTHING_TO_BIND)
    .left(3_941 + 110 - FINISH_NOTHING_TO_BIND);
const UNDO: Account = Account::new(285_293, 310_217, 8, 7)
    .moved(SHORTER_COPY + BLANK_THIRD_KEY)
    .table(3_198)
    .moved(ARITY_COPY)
    .moved(order::UNDO + order::LAND_VIEW + order::DRAW)
    .left(21_283);
const CLEAR_STEP: Account = Account::new(314_514, 324_288, 0, 7)
    .table(9_830)
    .moved(order::CLEAR)
    .left(-80);

pub const FRAME_GOAL: usize = 5;
pub const FRAME_VIEW: usize = 6;

fn the_last_goal_closed_with_an_unknown_left_is_finished_with_a_variable_and_undo_opens_the_goals_again(
    real: bool,
) {
    let n = number("nv");
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    follow_scan(&mut w.list, "the list fills");
    // rule on the goal 0 leaves ( ?1 -> ( ch -> ch ) ), and ax-id2 closes goal 1 and leaves ?1 for the finish.
    crate::try_aply::aply(&mut w, n, "rule");
    crate::try_aply::aply(&mut w, n, "ax-id2");
    assert_eq!(w.frame()[FRAME_GOAL], 0xFF);
    let (_, log) = appvar(&mut w, &log_name(n)).expect("the log");
    assert_eq!(log[11], 0xFE, "the finish gave the unknown a variable");
    show("Proof finished", &w.list.run.frame());
    for (scan, key) in [
        (ENTER, Key::Enter),
        (F1, Key::F1),
        (F2, Key::F2),
        (F3, Key::F3),
        (UP, Key::Up),
        (RIGHT, Key::Right),
    ] {
        assert!(!w.key(scan, key), "{key:?} with no goal draws nothing");
    }
    crate::tree_rig::open_tree(&mut w, "Tree with no goal");
    assert!(w.key(F5, Key::F5), "F5 back to Candidates");
    assert_eq!(
        undo_settled(&mut w, "Undo by the copy opens goal 1 again"),
        1,
        "a restore draws one frame"
    );
    assert_eq!(w.frame()[FRAME_GOAL], 1);
    show("after Undo", &w.list.run.frame());
    same_log(&mut w, n, "after the first Undo");
    assert!(
        undo_settled(&mut w, "Undo by replay") > 1,
        "a replay draws its pending frame"
    );
    assert_eq!(w.frame()[FRAME_GOAL], 0);
    same_log(&mut w, n, "after the second Undo");
}

#[test]
fn finished_with_a_variable_stub() {
    the_last_goal_closed_with_an_unknown_left_is_finished_with_a_variable_and_undo_opens_the_goals_again(
        false,
    );
}

#[test]
#[ignore = "needs the reference ROM image"]
fn finished_with_a_variable_real() {
    the_last_goal_closed_with_an_unknown_left_is_finished_with_a_variable_and_undo_opens_the_goals_again(true);
}
