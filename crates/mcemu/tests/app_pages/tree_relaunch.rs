//! The app started a second time from the APPS menu on the reference OS, after 2nd+QUIT or 2nd+OFF and ON, from the theorem
//! screen with no Try, from Try after an Aply, and from the Tree view with rows still to draw. The machine holds nothing the
//! build did not put there: no counter, no hook in the app's pages or in the kernel's entries. Keys are timed, and a screen is
//! compared with the model's once the LCD has stopped changing. The second start reaches the Libraries screen and the proof
//! is opened again by keys; a saved proof is given to the model as it is kept in the calculator.

use crate::built::Built;
use crate::checking_real::{SETTLE, launched_bare};
use crate::checkrig::Run;
use crate::frame_rig::set_forced_draw;
use crate::list_rig::Lister;
use crate::realos::{BASE, KEY_2, KEY_APPS};
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::tree_quit::{Leave, leave_keys};
use crate::tree_wake::pending;
use crate::try_aply::number;
use crate::try_pending::{live_frame_of, scan_state};
use crate::try_use::{appvar, log_name, model_bytes};
use crate::ui_support::same_frame;
use mcui::{Key, SavedProof};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Case {
    Theorem,
    Try,
    Tree,
}

/// The lit pixels of the LCD packed as the model's frames are.
fn lcd(run: &mut Run) -> Vec<u8> {
    let lcd = run.m().lcd();
    (0..64)
        .flat_map(|y| {
            lcd.row(y)
                .chunks(8)
                .map(|px| px.iter().fold(0u8, |b, &lit| (b << 1) | u8::from(lit)))
                .collect::<Vec<u8>>()
        })
        .collect()
}

/// Runs until the LCD has held one picture for two seconds, and returns it.
#[track_caller]
fn rest(run: &mut Run, what: &str) -> Vec<u8> {
    let mut last = lcd(run);
    let mut still = 0;
    for _ in 0..400 {
        run.step_us(100_000);
        let now = lcd(run);
        if now == last {
            still += 1;
            if still == 20 {
                return now;
            }
        } else {
            still = 0;
            last = now;
        }
    }
    panic!("{what}: the screen never came to rest");
}

/// The model with its idle work done and a scan that has run to its end.
fn settle_model(w: &mut Walker) {
    for _ in 0..8 {
        if !w.list.ui.idle() {
            break;
        }
    }
    w.list.ui.set_filling(None);
}

/// The screen at rest is the model's at rest.
#[track_caller]
pub fn same_screen(w: &mut Walker, what: &str) {
    let got = rest(&mut w.list.run, what);
    settle_model(w);
    same_frame(what, &got, &w.list.shown());
}

/// A key held for 150 ms, the model given the same key, and the screens compared once at rest.
#[track_caller]
pub fn tap(w: &mut Walker, scan: u8, key: Key, what: &str) {
    w.list.run.press_us(scan, 150_000);
    w.list.ui.press(key);
    w.list.log.push(key);
    same_screen(w, &format!("{what}, after {scan:02X}"));
}

/// The list's cursor taken to assertion `n` by arrow keys.
#[track_caller]
fn goto(w: &mut Walker, n: usize, what: &str) {
    loop {
        let at = w.list.pos().cursor;
        if at == n {
            break;
        }
        let (scan, key) = match () {
            () if n >= at + 5 => (RIGHT, Key::Right),
            () if n > at => (DOWN, Key::Down),
            () if at >= n + 5 => (LEFT, Key::Left),
            () => (UP, Key::Up),
        };
        tap(w, scan, key, what);
    }
}

/// The app and the model over `run`, the model on the Libraries screen as the calculator draws it.
pub fn over(run: Run, built: &'static Built) -> Walker {
    let mut ui = crate::shellrig::model::ui(built, &[]);
    crate::theorem_rig::calculator_model(&mut ui);
    let list = Lister {
        run,
        ui,
        built,
        status: Vec::new(),
        log: Vec::new(),
        seen: (0, 0),
        title_from: None,
        stale_titles: 0,
    };
    Walker::new(list, 0, built)
}

/// Every page of the app in the machine's flash is the build's page, byte for byte.
#[track_caller]
pub fn assert_unhooked(run: &mut Run, built: &Built, what: &str) {
    let pages = mcemu::decode_app(&built.file).expect("the build decodes");
    assert!(pages.len() >= 4, "{what}: the app's pages");
    for (k, page) in pages.iter().enumerate() {
        let held = run.m().read_flash(BASE - k as u8, 0, page.len());
        assert!(
            held == *page,
            "{what}: page {k} of the app is not the build's"
        );
    }
}

/// The APPS menu and its second entry, from the home screen.
pub fn start_from_apps(run: &mut Run, what: &str) {
    run.step_us(1_000_000);
    let home = lcd(run);
    run.press_us(KEY_APPS, 150_000);
    run.step_us(600_000);
    run.m().press_key(KEY_2);
    run.step_us(20_000);
    run.m().release_key(KEY_2);
    run.step_us(SETTLE);
    assert_ne!(lcd(run), home, "{what}: the screen changed with the start");
}

/// Aply on the candidate `label`: the cursor goes down to it, ENTER takes it, and the list of the new goal settles.
#[track_caller]
fn aply(w: &mut Walker, label: &str, what: &str) {
    let at = w
        .list
        .ui
        .candidates()
        .iter()
        .position(|c| c.0 == label)
        .unwrap_or_else(|| panic!("{what}: {label} is listed"));
    assert_eq!(
        live_frame_of(&mut w.list)[12],
        0,
        "{what}: the cursor starts the list"
    );
    for _ in 0..at {
        tap(w, DOWN, Key::Down, what);
    }
    tap(w, ENTER, Key::Enter, &format!("{what}, Aply {label}"));
}

/// F4 and the settled candidate list, the scan done.
#[track_caller]
fn try_up(w: &mut Walker, what: &str) {
    tap(w, F4, Key::F4, what);
    let scan = scan_state(&mut w.list);
    assert!(
        scan.is_some_and(|s| s.1),
        "{what}: the scan has run to its end: {scan:?}"
    );
}

/// The first start as far as `case` goes: the theorem's number and the saved proof the model holds.
pub fn first_start(w: &mut Walker, case: Case, what: &str) -> (usize, Option<Vec<u8>>) {
    let n = number("tmp");
    tap(w, ENTER, Key::Enter, what);
    goto(w, n, what);
    tap(w, ENTER, Key::Enter, what);
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM, "{what}");
    if case == Case::Theorem {
        assert!(model_bytes(w).is_none(), "{what}: no proof is kept");
        return (n, None);
    }
    try_up(w, what);
    for i in 0..3 {
        aply(w, "ax-mp", &format!("{what}, step {i}"));
        let scan = scan_state(&mut w.list);
        assert!(
            scan.is_some_and(|s| s.1),
            "{what}: the scan of step {i} ended"
        );
    }
    if case == Case::Tree {
        w.list.run.m().press_key(F5);
        let before = lcd(&mut w.list.run);
        let mut waited = 0;
        while lcd(&mut w.list.run) == before {
            w.list.run.step_us(500);
            waited += 500;
            assert!(waited < 3_000_000, "{what}: F5 draws the view");
        }
        w.list.run.m().release_key(F5);
        w.list.ui.press(Key::F5);
        let (bits, _) = pending(w);
        assert_ne!(
            bits, 0,
            "{what}: rows are still to draw when the view is up"
        );
    }
    let bytes = model_bytes(w).expect("the model keeps the proof");
    (n, Some(bytes))
}

/// The app started again after leaving by `how` from `case`, and the proof opened by keys.
fn leave_and_start_again(how: Leave, case: Case) {
    let _plain = set_forced_draw(false);
    let what = format!("{how:?}, {case:?}");
    let built = crate::try_use::built();
    let mut w = over(launched_bare(built), built);
    same_screen(&mut w, &format!("{what}, the first start"));
    assert_unhooked(&mut w.list.run, built, &format!("{what}, first start"));
    let (n, kept) = first_start(&mut w, case, &what);
    leave_keys(&mut w, true, how, case == Case::Tree, &what);
    assert!(
        appvar(&mut w, "MCWORK").is_none(),
        "{what}: the workspace is gone"
    );
    match &kept {
        Some(bytes) => {
            let (_, log) = appvar(&mut w, &log_name(n)).expect("the log stays");
            assert_eq!(&log, bytes, "{what}: the saved proof");
        }
        None => assert!(
            appvar(&mut w, &log_name(n)).is_none_or(|(_, log)| log[12..14] == [0, 0]),
            "{what}: no step is kept"
        ),
    }
    let mut run = w.list.run;
    assert_unhooked(&mut run, built, &format!("{what}, before the second start"));
    start_from_apps(&mut run, &what);
    let mut w = over(run, built);
    if let Some(bytes) = kept {
        w.list
            .ui
            .restore_proof(SavedProof { library: 0, bytes })
            .expect("the model takes the saved proof");
    }
    same_screen(&mut w, &format!("{what}, the second start"));
    assert_unhooked(&mut w.list.run, built, &format!("{what}, second start"));
    tap(&mut w, ENTER, Key::Enter, &what);
    goto(&mut w, n, &what);
    tap(&mut w, ENTER, Key::Enter, &what);
    try_up(&mut w, &format!("{what}, Try again"));
}

macro_rules! relaunch {
    ($($name:ident: $how:expr, $case:expr;)*) => {$(
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $name() {
            leave_and_start_again($how, $case);
        }
    )*};
}

relaunch! {
    quit_from_the_theorem: Leave::Quit, Case::Theorem;
    quit_from_try: Leave::Quit, Case::Try;
    quit_from_the_tree: Leave::Quit, Case::Tree;
    off_from_the_theorem: Leave::Off, Case::Theorem;
    off_from_try: Leave::Off, Case::Try;
    off_from_the_tree: Leave::Off, Case::Tree;
}
