//! Small libraries and key helpers the tests of the proving screen on the logged trial share.

use mcglyph::Bitmap;
use mcpack::library;
use mcui::Key::{self, *};
use mcui::canvas::{CONTENT_ROWS, TEXT_WIDTH, text_width, wrap};
use mcui::{SavedProof, State, Ui, View};

use super::{check_frame, db, open, pack_all, press, text_at, ui_over};

/// Three assertions that fit the same goals and come first in their order, the first and second
/// of which the tests mark failed and unchecked, then theorems the keys prove.
pub const MARKS: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}
${ a1f.1 $e |- ph $.
   a1f $p |- ( ps -> ph ) $= wph wps wph wi a1f.1 wph wps ax-1 ax-mp $. $}
${ a1u.1 $e |- ph $.
   a1u $p |- ( ps -> ph ) $= wph wps wph wi a1u.1 wph wps ax-1 ax-mp $. $}
${ a1k.1 $e |- ph $.
   a1k $p |- ( ps -> ph ) $= wph wps wph wi a1k.1 wph wps ax-1 ax-mp $. $}
${ tg2.1 $e |- ph $.
   tg2 $p |- ( ps -> ( ch -> ph ) ) $= wch wph wi wps wph wch tg2.1 a1k a1k $. $}
${ axtwo.1 $e |- ph $. axtwo.2 $e |- ps $. axtwo $a |- ( ph -> ps ) $. $}
${ axfour.1 $e |- ph $. axfour.2 $e |- ( ps -> ph ) $. axfour $a |- ( ph -> ps ) $. $}
${ tt3.1 $e |- ph $. tt3.2 $e |- ps $.
   tt3 $p |- ( ph -> ps ) $= wph wps tt3.1 tt3.2 axtwo $. $}
";

/// Goals made by one assertion with three, two and one hypotheses, to reach the goals cap.
pub const CAP: &str = "
${ axk.1 $e |- ph $. axk.2 $e |- ph $. axk.3 $e |- ph $. axk $a |- ph $. $}
${ axj.1 $e |- ph $. axj.2 $e |- ph $. axj $a |- ph $. $}
${ axi.1 $e |- ph $. axi $a |- ph $. $}
${ tcap.1 $e |- ph $. tcap $p |- ( ps -> ph ) $= wph wps tcap.1 a1i $. $}
";

/// Three unknowns and one goal an application, then one unknown and no goal, to reach the
/// unknowns cap.
pub const UNKNOWNS: &str = "
${ sa.1 $e |- ( ph -> ps ) $. sa $a |- ( ph -> ch ) $. $}
sone $a |- ( ph -> ph ) $.
${ tun.1 $e |- ph $. tun $p |- ( ps -> ph ) $= wph wps tun.1 a1i $. $}
";

/// A theorem of 5 heap bytes, then assertions of the same conclusion that cost 16 (hb), 19 (hc)
/// and 20 (hd) bytes, so that 86 of the first leave 1381 and one more of hc lands on 1400.
pub const HEAP: &str = "
${ hb.1 $e |- ( ph -> ( ps -> ph ) ) $. hb $a |- ( ph -> ( ps -> ph ) ) $. $}
${ hc.1 $e |- ( ph -> ps ) $. hc.2 $e |- ph $. hc.3 $e |- ph $. hc.4 $e |- ph $.
   hc $a |- ( ph -> ( ps -> ph ) ) $. $}
${ hd.1 $e |- ( ph -> ps ) $. hd.2 $e |- ( ph -> ps ) $. hd.3 $e |- ph $.
   hd $a |- ( ph -> ( ps -> ph ) ) $. $}
tz $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.
";

/// A theorem whose proof is two applications of one assertion.
pub const TWO_STEPS: &str = "
${ axs.1 $e |- ps $. axs $a |- ( ph -> ps ) $. $}
${ tt.1 $e |- ch $.
   tt $p |- ( ph -> ( ps -> ch ) ) $= wph wps wch wi wps wch tt.1 axs axs $. $}
";

/// Writes the sum of every byte but the sum's own two into `bytes`.
pub fn summed(mut bytes: Vec<u8>) -> Vec<u8> {
    let sum = [&bytes[..14], &bytes[16..]]
        .concat()
        .iter()
        .fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
    bytes
}

pub fn pack(src: &str) -> Vec<u8> {
    let bytes = pack_all(&db(src)).expect("the library packs");
    library::check(&bytes).expect("the kernel accepts the library");
    bytes
}

pub fn marks() -> Vec<u8> {
    pack(MARKS)
}

/// A logic, then `junk` axioms that fit a goal's top symbol and fit nothing, then an assertion
/// that solves the goal of the theorem after it. Candidates come in the order they are numbered.
pub fn junk(junk: usize) -> Vec<u8> {
    let axioms: String = (1..=junk)
        .map(|n| format!("axz{n} $a |- ( ph -> ph ) $.\n"))
        .collect();
    let (head, _) = MARKS.split_once("${ a1f.1").expect("the logic comes first");
    pack(&format!(
        "{head}{axioms}
${{ a1k.1 $e |- ph $.
   a1k $p |- ( ps -> ph ) $= wph wps wph wi a1k.1 wph wps ax-1 ax-mp $. $}}
${{ tj.1 $e |- ph $.
   tj $p |- ( ps -> ph ) $= wph wps tj.1 a1k $. $}}"
    ))
}

pub fn try_open(ui: &mut Ui, label: &str) {
    open(ui, label);
    ui.press_settled(F4);
}

pub fn marked() -> Ui {
    ui_over(marks(), &["a1u"], &["a1f"])
}

pub fn kept(ui: &Ui) -> Vec<SavedProof> {
    ui.saved_proofs().cloned().collect()
}

/// Whether `frame` is a notice that draws `text`, wrapped and centred as the notice screen does.
pub fn says(frame: &Bitmap, text: &str) -> bool {
    let lines = wrap(text, TEXT_WIDTH);
    assert!(!lines.is_empty() && lines.len() <= CONTENT_ROWS, "{text}");
    let first = 1 + (CONTENT_ROWS - lines.len()) / 2;
    lines
        .iter()
        .enumerate()
        .all(|(i, line)| text_at(frame, (96 - text_width(line)) / 2, first + i, line, false))
}

/// Presses `keys`, expects the notice `title` saying `text`, dismisses it, and expects the screen
/// and every kept proof to be what they were before the keys.
pub fn refused(ui: &mut Ui, keys: &[Key], title: &str, text: &str, name: Option<&str>) {
    refused_as(ui, keys, title, text, name, text);
}

/// [`refused`] with `case` in the message of every assertion, for a loop over cases.
pub fn refused_as(
    ui: &mut Ui,
    keys: &[Key],
    title: &str,
    text: &str,
    name: Option<&str>,
    case: &str,
) {
    let (screen, before, depth) = (ui.frame(), kept(ui), ui.depth());
    press(ui, keys);
    assert_eq!(notice(ui), title, "{case}");
    assert!(says(&ui.frame(), text), "{case}: {text}");
    if let Some(name) = name {
        check_frame(&ui.frame(), name);
    }
    ui.press_settled(Clear);
    assert_eq!(ui.depth(), depth, "{case}");
    assert!(ui.frame() == screen, "{case}: the screen changed");
    assert_eq!(kept(ui), before, "{case}: a kept proof changed");
}

/// The theorem and the numbers of the steps a saved proof holds, each with whether it starts a group.
pub fn steps_of(saved: &SavedProof) -> Vec<(u8, u16)> {
    saved.bytes[16..]
        .chunks(3)
        .map(|s| (s[0], u16::from_le_bytes([s[1], s[2]])))
        .collect()
}

/// Applies `label` to the goal on screen.
pub fn aply(ui: &mut Ui, label: &str) {
    press(ui, &[Up; 40]);
    select(ui, label);
    ui.press_settled(F1);
}

pub struct Where {
    pub open: usize,
    pub finished: bool,
    pub view: View,
    pub steps: usize,
    pub candidate: Option<String>,
    pub goal: Option<u32>,
    pub new_goals: Option<usize>,
    pub mark: Option<char>,
}

pub fn at(ui: &Ui) -> Where {
    match ui.state() {
        State::Proving {
            open,
            finished,
            view,
            steps,
            candidate,
            goal,
            new_goals,
            mark,
            ..
        } => Where {
            open,
            finished,
            view,
            steps,
            candidate,
            goal,
            new_goals,
            mark,
        },
        other => panic!("not the proving screen: {other:?}"),
    }
}

pub fn replayed(ui: &Ui) -> usize {
    match ui.state() {
        State::Proving { replayed, .. } => replayed,
        other => panic!("not the proving screen: {other:?}"),
    }
}

pub fn undone(ui: &Ui) -> usize {
    match ui.state() {
        State::Proving { undone, .. } => undone,
        other => panic!("not the proving screen: {other:?}"),
    }
}

pub fn notice(ui: &Ui) -> String {
    match ui.state() {
        State::Notice { title } => title,
        other => panic!("not a notice: {other:?}"),
    }
}

/// Opens theorem `label` of `bytes` and presses Try.
pub fn prove(bytes: &[u8], label: &str) -> Ui {
    let mut ui = ui_over(bytes.to_vec(), &[], &[]);
    open(&mut ui, label);
    ui.press_settled(Key::F4);
    ui
}

/// Moves the highlight to candidate `label`.
pub fn select(ui: &mut Ui, label: &str) {
    for _ in 0..300 {
        if at(ui).candidate.as_deref() == Some(label) {
            return;
        }
        ui.press_settled(Key::Down);
    }
    panic!("no candidate {label}");
}

/// The labels of the candidates the screen lists for its open goal, top to bottom.
pub fn offered(ui: &mut Ui) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..400 {
        match at(ui).candidate {
            Some(label) if !seen.contains(&label) => seen.push(label),
            _ => break,
        }
        ui.press_settled(Key::Down);
    }
    seen
}

/// `saved` with `change` applied to its bytes and the header's sum written again, so the reader
/// meets the change and not a wrong sum.
pub fn forged(saved: &SavedProof, change: impl FnOnce(&mut Vec<u8>)) -> SavedProof {
    let mut bytes = saved.bytes.clone();
    change(&mut bytes);
    let sum = |part: &[u8]| part.iter().fold(0u16, |a, &b| a.wrapping_add(u16::from(b)));
    let check = sum(&bytes[..14]).wrapping_add(sum(&bytes[16..]));
    bytes[14..16].copy_from_slice(&check.to_le_bytes());
    SavedProof {
        library: saved.library,
        bytes,
    }
}
