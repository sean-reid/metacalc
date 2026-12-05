//! The candidate list of the Try screen, through the shell: the scan finds the theorems whose conclusion fits the goal in idle
//! slices and every frame, from the landing to the one with the mark down, is the host model's for the rows found so far.
//! The library is made for these tests: rules whose conclusion is a variable fit every goal, so the number of candidates of
//! a theorem is the number of rules before it. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::shellrig::F4;
use crate::theorem_rig::*;
use crate::try_open::plant;
use crate::try_pending::*;
use crate::try_use::{appvar_in, log_name, saved};
use mcui::{Key, SavedProof, Status};
use std::sync::OnceLock;

const CAP: usize = 200;

/// `nocand` has nothing before it that fits. `g0` to `g5` are rules whose conclusion is a variable, with 0 to 5
/// hypotheses; `five` and `six` are theorems that fit the same goals. `sym` has the hypothesis its conclusion repeats,
/// which `kl` has as its own, so that applying `sym` leaves no goal. The 205 rules `m001` to `m205` come after them, so
/// that `big` has 215 candidates (g0 to g5, five, six, sym and kl before m001, which is row 10, and the 205 rules) and the
/// list stops at 200. `bu` leaves a bare unknown.
fn statements() -> String {
    let mut out = String::from(
        "nocand $p |- ( ph <-> ps ) $= wph $.\n\
         g0 $a |- ps $.\n\
         ${ g1.1 $e |- ( ph -> ps ) $. g1 $a |- ps $. $}\n\
         ${ g2.1 $e |- ( ph -> ps ) $. g2.2 $e |- ( ps -> ph ) $. g2 $a |- ps $. $}\n\
         ${ g3.1 $e |- ( ph -> ps ) $. g3.2 $e |- ( ps -> ph ) $. g3.3 $e |- ( ph -> ph ) $. g3 $a |- ps $. $}\n\
         ${ g4.1 $e |- ( ph -> ps ) $. g4.2 $e |- ( ps -> ph ) $. g4.3 $e |- ( ph -> ph ) $. g4.4 $e |- ( ps -> ps ) $.\n\
            g4 $a |- ps $. $}\n\
         ${ g5.1 $e |- ( ph -> ps ) $. g5.2 $e |- ( ps -> ph ) $. g5.3 $e |- ( ph -> ph ) $. g5.4 $e |- ( ps -> ps ) $.\n\
            g5.5 $e |- ( ph -> ( ps -> ph ) ) $. g5 $a |- ps $. $}\n\
         five $p |- ( ch -> ch ) $= wch $.\n\
         six $p |- ( ch -> ch ) $= wch $.\n\
         ${ sym.1 $e |- ( ph -> ph ) $. sym $a |- ( ph -> ph ) $. $}\n\
         ${ kl.1 $e |- ( ch -> ch ) $. kl $p |- ( ch -> ch ) $= wch $. $}\n",
    );
    for i in 1..=205 {
        out += &format!("m{i:03} $a |- ps $.\n");
    }
    out += "big $p |- ( ch -> ch ) $= wch $.\n\
         ${ bu.1 $e |- ph $. bu $a |- ps $. $}\n\
         unk $p |- ( ch -> ch ) $= wch $.\n";
    out
}

pub fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-cands", &crate::fixture::custom(&statements())))
}

pub fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// The status table of the library with `unchecked` and `failed` marked, as the app holds it and the model reads it.
fn table_of(unchecked: &[&str], failed: &[&str]) -> (Vec<u8>, Vec<Status>) {
    let lib = lib_of(built());
    let status: Vec<Status> = (0..lib.len())
        .map(|i| {
            if failed.contains(&lib.label(i)) {
                Status::Failed
            } else if unchecked.contains(&lib.label(i)) {
                Status::Unchecked
            } else {
                Status::Checked
            }
        })
        .collect();
    let values = crate::table::values(built(), &status);
    let table = crate::table::of(built().library.as_ref().unwrap(), &values);
    (table, status)
}

fn header() -> Vec<u8> {
    let mut h = lib_of(built()).crc().to_le_bytes().to_vec();
    h.splice(0..0, *b"MCTP\x01");
    h
}

/// The theorem screen of `theorem` with the status table and the saved proof of `steps`, if any, planted for the app and
/// restored in the model.
pub fn prepared(
    real: bool,
    theorem: &str,
    steps: &[(u8, u16)],
    marks: (&[&str], &[&str]),
) -> Walker {
    let n = number(theorem);
    let (table, status) = table_of(marks.0, marks.1);
    let mut w = if real {
        crate::try_marked::opened_marked(built(), 0, n, &table, &status)
    } else {
        let mut w = Walker::on_list(built(), Some((&table, &status)), 0);
        w.mirrored = false;
        crate::theorem_rig::calculator_model(&mut w.list.ui);
        w.list.ui.set_marks(true);
        w.goto(n);
        w.open();
        w
    };
    if !steps.is_empty() {
        let bytes = saved(&header(), n, steps.len() as u8, steps);
        plant(&mut w, &log_name(n), &bytes);
        w.list
            .ui
            .restore_proof(SavedProof { library: 0, bytes })
            .expect("the model takes the saved proof");
    }
    w
}

/// What the app's scan holds: the entries as label and goals left, whether it is done, and the mark.
pub fn held(w: &mut Walker) -> (Vec<(String, usize)>, bool, bool) {
    held_in(w, built())
}

/// `held` over the library `built` the walker has open.
pub fn held_in(w: &mut Walker, built: &'static Built) -> (Vec<(String, usize)>, bool, bool) {
    let (_, work) = appvar_in(&mut w.list, "MCWORK").expect("the workspace");
    let b = w.list.run.shell.app.label("EG_SIZE") as usize;
    let list = b + w.list.run.shell.app.label("CB_LIST") as usize;
    let lib = lib_of(built);
    let rows = (0..usize::from(work[b + 2]))
        .map(|i| {
            let at = list + 3 * i;
            let n = usize::from(work[at]) | usize::from(work[at + 1]) << 8;
            (lib.label(n).to_string(), usize::from(work[at + 2]))
        })
        .collect();
    (rows, work[b + 3] != 0, work[b + 6] != 0)
}

/// The model's candidates as label and goals left.
pub fn model_rows(w: &Walker) -> Vec<(String, usize)> {
    w.list
        .ui
        .candidates()
        .into_iter()
        .map(|(label, goals, _)| (label, goals))
        .collect()
}

/// Opens Try on `theorem` and follows the scan to its end; the list the app holds is the model's.
fn listed(
    real: bool,
    theorem: &str,
    steps: &[(u8, u16)],
    marks: (&[&str], &[&str]),
) -> (Walker, Vec<(String, usize)>) {
    let mut w = prepared(real, theorem, steps, marks);
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let landing = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    settled_phases_of(&mut w, &landing, theorem, &|n| lib.label(n).to_string());
    let (rows, done, mark) = held(&mut w);
    assert!(
        done && !mark,
        "{theorem}: the scan ended and the mark is down"
    );
    assert_eq!(rows, model_rows(&w), "{theorem}: the list is the model's");
    (w, rows)
}

fn five_candidates(real: bool) {
    let mut w = prepared(real, "five", &[], (&[], &[]));
    w.list.ui.press(Key::F4);
    w.list.log.push(Key::F4);
    let landing = w.list.shown();
    w.tap(F4);
    let lib = lib_of(built());
    let (_, _, frames) = settled_scan_of(&mut w, &landing, "five", &|n| lib.label(n).to_string());
    let (rows, done, mark) = held(&mut w);
    assert!(done && !mark);
    let want: Vec<(&str, usize)> = vec![
        ("g0", 0),
        ("g1", 1),
        ("g2", 2),
        ("g3", 3),
        ("g4", 4),
        ("g5", 5),
    ];
    assert_eq!(
        rows.iter()
            .map(|(l, k)| (l.as_str(), *k))
            .collect::<Vec<_>>(),
        want,
        "six candidates in database order, each with its hypothesis count"
    );
    assert_eq!(rows, model_rows(&w));
    println!(
        "five: {} scan frames, found {:?}",
        frames.len(),
        frames.iter().map(|f| f.found).collect::<Vec<_>>()
    );
    assert_eq!(frames.len(), 5, "the list fills over five frames");
    let (last, rest) = frames.split_last().unwrap();
    assert!(
        rest.iter().all(|f| f.mark),
        "the mark is up in every frame but the last"
    );
    assert!(!last.mark, "and down in the last");
    assert!(
        rest.windows(2).all(|p| p[0].found <= p[1].found) && rest[0].found >= 1,
        "the rows found never go back, and the first frame holds one"
    );
    assert_eq!(last.found, 6);
    assert!(
        frames.windows(2).all(|p| p[0].frame != p[1].frame),
        "every frame the scan draws differs from the one before"
    );
}

fn two_hundred(real: bool) {
    let (_, rows) = listed(real, "big", &[], (&[], &[]));
    assert_eq!(rows.len(), CAP, "the cap");
    assert_eq!(rows[0].0, "g0");
    assert_eq!(rows[10].0, "m001");
    assert_eq!(rows[CAP - 1].0, format!("m{:03}", CAP - 10));
}

fn none_fit(real: bool) {
    let (_, rows) = listed(real, "nocand", &[], (&[], &[]));
    assert!(rows.is_empty(), "nothing fits");
}

fn bare_unknown(real: bool) {
    let n = number("bu") as u16;
    let (mut w, rows) = listed(real, "unk", &[(0x80, n)], (&[], &[]));
    assert!(rows.is_empty());
    let (_, done, mark) = held(&mut w);
    assert!(done && !mark, "a bare unknown is done at once");
    let key_len = {
        let (_, work) = appvar_in(&mut w.list, "MCWORK").unwrap();
        let b = w.list.run.shell.app.label("EG_SIZE") as usize;
        (work[b + 5], work[b + 7], work[b + 8 + 64])
    };
    assert_eq!(key_len.0, 2, "the key is the unknown's two bytes");
    assert_eq!(key_len.1, 1, "marked unknown");
    assert_eq!(key_len.2, 0xFF);
}

fn fewer_goals_than_hypotheses(real: bool) {
    let (_, rows) = listed(real, "kl", &[], (&[], &[]));
    let sym = rows.iter().find(|r| r.0 == "sym").expect("sym is listed");
    assert_eq!(sym.1, 0, "its hypothesis is the theorem's own");
    assert!(
        rows.iter().any(|r| r.0 == "g1" && r.1 == 1),
        "a rule whose hypothesis is not closed leaves its goal"
    );
}

fn marks(real: bool) {
    let (w, _) = listed(real, "kl", &[], (&["five"], &["six"]));
    let marked: Vec<(String, Option<char>)> = w
        .list
        .ui
        .candidates()
        .into_iter()
        .map(|r| (r.0, r.2))
        .collect();
    let at = |l: &str| marked.iter().position(|r| r.0 == l).expect(l);
    assert_eq!(marked[at("five")].1, Some('?'), "unchecked");
    assert_eq!(marked[at("six")].1, Some('\u{2717}'), "failed");
    assert_eq!(
        marked.iter().filter(|r| r.1.is_some()).count(),
        2,
        "no other candidate is marked"
    );
}

macro_rules! both {
    ($($stub:ident, $real:ident, $body:ident);* $(;)?) => {$(
        #[test]
        fn $stub() { $body(false); }
        #[test]
        #[ignore = "needs the reference ROM image"]
        fn $real() { $body(true); }
    )*};
}

both! {
    five_stub, five_real, five_candidates;
    cap_stub, cap_real, two_hundred;
    none_stub, none_real, none_fit;
    unknown_stub, unknown_real, bare_unknown;
    fewer_stub, fewer_real, fewer_goals_than_hypotheses;
    marks_stub, marks_real, marks;
}
