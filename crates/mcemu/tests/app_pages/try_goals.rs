//! Goals that hold an unbound unknown on the Try screen, through the shell: a saved proof of a library made for these
//! tests is planted and opened, and the settled frame is the host model's, which draws the goal with its "?N" leaves.
//! The rules of the library leave one unknown, two different ones, the same one twice, unknowns under a node whose shape
//! is not in the order of its hypotheses, a goal that folds, goals of 192 and 193 bytes, and a goal past the caps. Each
//! body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::shellrig::F4;
use crate::theorem_rig::*;
use crate::try_open::plant;
use crate::try_pending::{PHASE, SETTLED, done_byte, drain_scan, live_frame, settled_phases_of};
use crate::try_screen::*;
use crate::try_use::{FRAME_GOAL, log_name, saved};
use mcui::{Key, SavedProof};
use std::sync::OnceLock;

/// Statements after the fixture's header. `rv` is a node whose display order is the reverse of its hypotheses' (the
/// shape [0, 2, 1]), `sq` one with a constant and two children, `bgc` ten constants and two children. Each rule has one
/// hypothesis and a conclusion that leaves the hypothesis's other variables unbound.
pub const STATEMENTS: &str = "$c rv sq bgc $.\n\
    wrv $a wff rv ps ph $.\n\
    wsq $a wff sq ph ps $.\n\
    wbg $a wff bgc bgc bgc bgc bgc bgc bgc bgc bgc bgc ph ps $.\n\
    ${ r1.1 $e |- ( ph -> ps ) $. r1 $a |- ps $. $}\n\
    ${ r2.1 $e |- ( ph -> ( ps -> ch ) ) $. r2 $a |- ch $. $}\n\
    ${ r3.1 $e |- ( ph -> ( ph -> ps ) ) $. r3 $a |- ps $. $}\n\
    ${ r4.1 $e |- rv ps ph $. r4 $a |- th $. $}\n\
    ${ r5.1 $e |- A. x ph $. r5 $a |- x = x $. $}\n\
    ${ r6.1 $e |- sq ph ps $. r6 $a |- ps $. $}\n\
    ${ r7.1 $e |- bgc bgc bgc bgc bgc bgc bgc bgc bgc bgc ph ps $. r7 $a |- ps $. $}\n\
    $v et $. wet $f wff et $.\n\
    $c WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW $.\n\
    wnarrow $a wff WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW $.\n\
    wwide $a wff WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW $.\n\
    ${ r10.1 $e |- ( ph -> WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW ) $. r10 $a |- ps $. $}\n\
    ${ r11.1 $e |- ( ph -> WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW ) $. r11 $a |- ps $. $}\n\
    ${ r9.1 $e |- sq ph sq ps sq ch sq th sq ta et $. r9 $a |- et $. $}\n\
    ${ r13.1 $e |- ( ph -> ps ) $. r13.2 $e |- ( th -> ps ) $. r13 $a |- ps $. $}\n\
    ${ hy.1 $e |- ( ph -> ch ) $. hy $p |- ch $= wch $. $}\n\
    ${ hl.1 $e |- ( ph -> ( ( ph /\\ ps ) -> ( ( ch \\/ th ) <-> ( ta /\\ ph ) ) ) ) $.\n\
       hl $p |- ( ( ph /\\ ps ) -> ( ( ch \\/ th ) <-> ( ta /\\ ph ) ) ) $= wph $. $}\n\
    t0 $p |- ( ch -> ch ) $= wch $.\n\
    t1 $p |- -. ( ch -> ch ) $= wch $.\n\
    tx $p |- x = x $= vx $.\n\
    tlong $p |- ( ( ph /\\ ps ) -> ( ( ch \\/ th ) <-> ( ta /\\ ph ) ) ) $= wph $.\n";

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-goals", &crate::fixture::custom(STATEMENTS)))
}

pub fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

fn header() -> Vec<u8> {
    let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    h
}

/// The steps that apply each rule of `runs` to the newest goal, as many times as it says, in turn.
pub fn steps(runs: &[(&str, usize)]) -> Vec<(u8, u16)> {
    let mut out = Vec::new();
    for &(rule, times) in runs {
        for _ in 0..times {
            out.push((0x80 | out.len() as u8, number(rule) as u16));
        }
    }
    out
}

/// What a settled Try screen shows of its goal: the model's tokens and term bytes, and the calculator's term length and
/// rows.
#[derive(Debug)]
pub struct Shown {
    pub tokens: Vec<String>,
    pub bytes: usize,
    pub tlen: usize,
    pub rows: u8,
}

impl Shown {
    pub fn unknowns(&self) -> Vec<&str> {
        self.tokens
            .iter()
            .map(String::as_str)
            .filter(|t| t.len() > 1 && t.starts_with('?'))
            .collect()
    }
}

/// The theorem screen of `theorem` with the saved proof of `steps` planted for the app and restored in the model.
pub fn prepared(real: bool, theorem: &str, steps: &[(u8, u16)]) -> Walker {
    let n = number(theorem);
    let bytes = saved(&header(), n, steps.len() as u8, steps);
    let mut w = opened(built(), real, n);
    plant(&mut w, &log_name(n), &bytes);
    w.list
        .ui
        .restore_proof(SavedProof { library: 0, bytes })
        .expect("the model takes the saved proof");
    w
}

/// `prepared` with the Try key pressed and the frame the model draws for it.
fn pressed(real: bool, theorem: &str, steps: &[(u8, u16)]) -> (Walker, Vec<u8>) {
    let mut w = prepared(real, theorem, steps);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let want = w.list.shown();
    w.tap(F4);
    (w, want)
}

fn shown_by(w: &mut Walker, steps: usize) -> Shown {
    assert_eq!(w.frame()[FRAME_GOAL], steps as u8);
    Shown {
        tokens: w.list.ui.goal_tokens().expect("the model shows a goal"),
        bytes: w.list.ui.goal_term_bytes().expect("the model shows a goal"),
        tlen: w.var16("TY_TLEN"),
        rows: w.frame()[9],
    }
}

/// Opens Try on `theorem` with the saved proof of `steps` (the last goal on screen) for the app and the model, and waits
/// for the replay to settle, every frame the model's.
pub fn opened_with(real: bool, theorem: &str, steps: &[(u8, u16)]) -> (Walker, Shown) {
    let (mut w, want) = pressed(real, theorem, steps);
    let lib = lib_of(built());
    let what = format!("{theorem} with {} steps", steps.len());
    settled_phases_of(&mut w, &want, &what, &|k| lib.label(k).to_string());
    let shown = shown_by(&mut w, steps.len());
    println!("{theorem} {} steps: {shown:?}", steps.len());
    (w, shown)
}

/// `opened_with` that stops at the settled frame without comparing it: the app's frame and the model's.
pub fn opened_unchecked(
    real: bool,
    theorem: &str,
    steps: &[(u8, u16)],
) -> (Walker, Shown, Vec<u8>, Vec<u8>) {
    let (mut w, want) = pressed(real, theorem, steps);
    let mut last = Vec::new();
    for _ in 0..200 {
        last = crate::try_pending::next_try_blit(&mut w.list);
        if live_frame(&mut w)[PHASE] == SETTLED {
            break;
        }
    }
    assert_eq!(live_frame(&mut w)[PHASE], SETTLED, "the replay settles");
    drain_scan(&mut w.list, "the open");
    let shown = shown_by(&mut w, steps.len());
    println!("{theorem} {} steps: {shown:?}", steps.len());
    (w, shown, last, want)
}

fn toks(tokens: &[&str]) -> Vec<String> {
    tokens.iter().map(|t| t.to_string()).collect()
}

fn one_unknown_is_drawn(real: bool) {
    let (_, s) = opened_with(real, "t0", &steps(&[("r1", 1)]));
    assert_eq!(
        s.tokens,
        toks(&["|-", "(", "?0", "->", "(", "ch", "->", "ch", ")", ")"])
    );
    assert_eq!((s.bytes, s.tlen, s.rows), (6, 6, 1));
}

fn two_different_unknowns_are_drawn(real: bool) {
    let (_, s) = opened_with(real, "t0", &steps(&[("r2", 1)]));
    let want = [
        "|-", "(", "?0", "->", "(", "?1", "->", "(", "ch", "->", "ch", ")", ")", ")",
    ];
    assert_eq!(s.tokens, toks(&want));
    assert_eq!((s.bytes, s.tlen), (9, 9));
}

fn the_same_unknown_twice_is_drawn(real: bool) {
    let (_, s) = opened_with(real, "t0", &steps(&[("r3", 1)]));
    let want = [
        "|-", "(", "?0", "->", "(", "?0", "->", "(", "ch", "->", "ch", ")", ")", ")",
    ];
    assert_eq!(s.tokens, toks(&want));
    assert_eq!((s.bytes, s.tlen), (9, 9));
}

/// The node's hypotheses are ph then ps and it is displayed as ps then ph, so the ids in display order, 1 and 0, are not
/// the tree's order.
fn unknowns_under_a_permuted_shape_are_drawn_in_display_order(real: bool) {
    let (_, s) = opened_with(real, "t0", &steps(&[("r4", 1)]));
    assert_eq!(s.tokens, toks(&["|-", "rv", "?1", "?0"]));
    assert_eq!((s.bytes, s.tlen), (5, 5));
}

fn an_unknown_under_the_bound_variable_is_drawn(real: bool) {
    let (_, s) = opened_with(real, "tx", &steps(&[("r5", 1)]));
    assert_eq!(s.tokens, toks(&["|-", "A.", "x", "?0"]));
    assert_eq!((s.bytes, s.tlen), (4, 4));
}

fn a_goal_that_folds_to_two_rows_holds_its_unknowns(real: bool) {
    let (_, s) = opened_with(real, "tlong", &steps(&[("r1", 3)]));
    assert_eq!(s.unknowns().len(), 3, "{s:?}");
    assert!(
        s.tokens.len() >= 34,
        "too long for two rows unfolded: {s:?}"
    );
    assert_eq!((s.rows, s.tlen), (2, s.bytes));
}

/// `r9` adds 15 bytes a step and `r6` 3: 12 and 3 steps on a goal of 3 bytes make 192, on one of 4 make 193.
fn the_term_room_ends_at_192_bytes(real: bool) {
    let chain = steps(&[("r9", 12), ("r6", 3)]);
    let (mut at_walker, at) = opened_with(real, "t0", &chain);
    assert_eq!((at.bytes, at.tlen), (192, 192), "{at:?}");
    assert_eq!(at.tokens.len(), 6 + 10 * 12 + 2 * 3);
    assert_eq!(at.rows, 2);
    assert_eq!(
        done_byte(&mut at_walker.list),
        1,
        "a goal of 192 bytes is scanned"
    );
    let (mut over_walker, over) = opened_with(real, "t1", &chain);
    assert_eq!(
        done_byte(&mut over_walker.list),
        2,
        "a goal of 193 bytes is never scanned"
    );
    assert_eq!((over.bytes, over.tlen, over.rows), (193, 0, 1), "{over:?}");
    assert_eq!(over.tokens.len(), 7 + 10 * 12 + 2 * 3);
}

/// 24 steps of `r7` on a goal of 3 bytes make 75 bytes and 270 tokens, past the caps of one statement.
fn a_goal_past_the_caps_is_the_ellipsis_row(real: bool) {
    let (_, s) = opened_with(real, "t0", &steps(&[("r7", 24)]));
    assert_eq!((s.bytes, s.tokens.len()), (75, 6 + 11 * 24), "{s:?}");
    assert_eq!((s.tlen, s.rows), (0, 1));
}

macro_rules! twin {
    ($stub:ident, $real:ident, $body:ident) => {
        #[test]
        fn $stub() {
            $body(false);
        }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() {
            $body(true);
        }
    };
}

twin!(one_stub, one_real, one_unknown_is_drawn);
twin!(two_stub, two_real, two_different_unknowns_are_drawn);
twin!(same_stub, same_real, the_same_unknown_twice_is_drawn);
twin!(
    permuted_stub,
    permuted_real,
    unknowns_under_a_permuted_shape_are_drawn_in_display_order
);
twin!(
    bound_stub,
    bound_real,
    an_unknown_under_the_bound_variable_is_drawn
);
twin!(
    folds_stub,
    folds_real,
    a_goal_that_folds_to_two_rows_holds_its_unknowns
);
twin!(edge_stub, edge_real, the_term_room_ends_at_192_bytes);
twin!(
    caps_stub,
    caps_real,
    a_goal_past_the_caps_is_the_ellipsis_row
);

/// `a` steps of `r7` and `b` of `r6`: 11 and 2 tokens a step, 3 bytes each.
fn mixed(a: usize, b: usize) -> Vec<(u8, u16)> {
    steps(&[("r7", a), ("r6", b)])
}

/// The first goal of the token room that the calculator cannot hold: 238 tokens are drawn and 239 are not, though the
/// model's caps hold a statement of 255. The work stack takes room from the tokens, so a goal with deeper pending parts
/// is refused sooner.
fn the_token_room_ends_one_token_before_the_models_caps(real: bool) {
    let (_, at) = opened_with(real, "t1", &steps(&[("r7", 21)]));
    assert_eq!(at.tokens.len(), 238, "{at:?}");
    assert_ne!(at.tlen, 0);
    let (_, over, got, want) = opened_unchecked(real, "t0", &mixed(21, 1));
    assert_eq!(over.tokens.len(), 239, "{over:?}");
    assert!(over.bytes <= 192 && over.tokens.len() <= 255, "{over:?}");
    assert_eq!(
        (over.tlen, over.rows),
        (0, 1),
        "the calculator's ellipsis row"
    );
    assert_ne!(got, want, "the model draws the goal");
}

twin!(
    room_stub,
    room_real,
    the_token_room_ends_one_token_before_the_models_caps
);

/// A token of 40 letters is held and drawn as the model draws it; one of 80 is wider than the 255 pixels fm holds, which
/// fm_put refuses with FM_ERR_BAD: the calculator's goal is the ellipsis row and the model's is the token.
fn a_token_wider_than_fm_holds_is_the_ellipsis_row(real: bool) {
    let (_, held) = opened_with(real, "t0", &steps(&[("r10", 1)]));
    assert_eq!((held.tlen, held.bytes), (4, 4), "{held:?}");
    let (_, wide, got, want) = opened_unchecked(real, "t0", &steps(&[("r11", 1)]));
    assert_eq!(
        (wide.bytes, wide.tokens.len()),
        (4, held.tokens.len()),
        "{wide:?}"
    );
    assert_eq!(
        (wide.tlen, wide.rows),
        (0, 1),
        "the calculator's ellipsis row"
    );
    assert_ne!(got, want, "the model draws the token");
}

twin!(
    wide_stub,
    wide_real,
    a_token_wider_than_fm_holds_is_the_ellipsis_row
);
