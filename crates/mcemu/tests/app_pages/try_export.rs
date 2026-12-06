//! A proof made with the app's own keys, cut to its steps when Try is left, read from the machine's RAM, wrapped as a
//! .8xv file and given to mcexport with the library's bytes and its export. The statement is checked by the reference
//! verifier in the test, not by the command's word. Each body runs on the stub OS and, ignored, on the reference OS.

use crate::app::*;
use crate::shellrig::*;
use crate::theorem_rig::*;
use crate::try_aply::{aply, both, listed};
use crate::try_pending::*;
use crate::try_screen::*;
use crate::try_use::{FRAME_GOAL, appvar, log_name, use_hyp};
use mcexport::tifile::write_appvar;
use mcpack::library;
use mcpack::mm::{self, Verifier};
use mcui::Key;
use mcui::canvas::{Canvas, ROW};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The library of these tests: `ax-mp`, `ax-1`, the rule `g1`, `ax-id2`, `a1i` and `tnv`.
fn statements() -> String {
    let mut src = String::new();
    src += "${ min $e |- ph $. maj $e |- ( ph -> ps ) $. ax-mp $a |- ps $. $}\n";
    src += "ax-1 $a |- ( ph -> ( ps -> ph ) ) $.\n";
    src += "${ g1.1 $e |- ( ph -> ps ) $. g1 $a |- ps $. $}\n";
    src += "ax-id2 $a |- ( ph -> ( ps -> ps ) ) $.\n";
    src += "${ a1i.1 $e |- ph $. a1i $p |- ( ps -> ph ) $= wph wps wph wi a1i.1 wph wps ax-1 ax-mp $. $}\n";
    src += "tnv $p |- ( ch -> ch ) $= wch wch wch wi wch wch ax-id2 g1 $.\n";
    src
}

fn built() -> &'static Built {
    static BUILT: OnceLock<&'static Built> = OnceLock::new();
    BUILT.get_or_init(|| around("try-export", &crate::fixture::custom(&statements())))
}

fn number(name: &str) -> usize {
    let lib = lib_of(built());
    (0..lib.len())
        .find(|&i| lib.label(i) == name)
        .unwrap_or_else(|| panic!("the library has no {name}"))
}

/// Try on `name` with its candidate list settled.
fn settled_try(real: bool, name: &str) -> (Walker, usize) {
    let n = number(name);
    let mut w = opened(built(), real, n);
    assert!(w.key(F4, Key::F4), "Try draws");
    follow_scan(&mut w.list, "the list fills");
    (w, n)
}

/// The text rows `rows` of the screen, as the model's canvas draws them centered, are on the frame the app shows.
#[track_caller]
fn says(w: &mut Walker, rows: &[(usize, &str)]) {
    assert!(!rows.is_empty());
    let mut canvas = Canvas::default();
    for &(row, text) in rows {
        canvas.text_centered(row, text);
    }
    let want = crate::ui_support::pack(&canvas.into_bitmap());
    let frame = w.list.run.frame();
    for &(row, text) in rows {
        let band = row * ROW * 12..(row + 1) * ROW * 12;
        assert!(want[band.clone()].iter().any(|&b| b != 0), "{text}");
        assert_eq!(frame[band.clone()], want[band], "the screen says {text}");
    }
}

/// CLEAR leaves Try, which cuts the AppVar to its steps: the name the machine gave the one AppVar of a proof and its bytes.
fn leave(w: &mut Walker, n: usize) -> (String, Vec<u8>) {
    assert!(w.key(CLEAR, Key::Clear), "CLEAR leaves");
    assert_eq!(w.list.run.top_kind(), KIND_THEOREM);
    assert!(appvar(w, "MCWORK").is_none(), "the workspace is gone");
    let mut proofs: Vec<String> = names(w)
        .into_iter()
        .map(|name| String::from_utf8(name).expect("a name is text"))
        .filter(|name| name.starts_with("MP"))
        .collect();
    assert_eq!(proofs.len(), 1, "one proof is kept: {proofs:?}");
    let name = proofs.remove(0);
    assert_eq!(name, log_name(n));
    let (_, bytes) = appvar(w, &name).expect("the AppVar is there");
    (name, bytes)
}

/// The steps the AppVar's header counts, with its length checked against them.
fn steps_of(bytes: &[u8]) -> usize {
    let steps = usize::from(u16::from_le_bytes([bytes[12], bytes[13]]));
    assert_eq!(
        bytes.len(),
        16 + 3 * steps,
        "the AppVar is cut to its steps"
    );
    steps
}

/// A directory of the test's files, removed when it goes.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("mcemu-export-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.display().to_string()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Ran {
    code: u8,
    out: String,
    err: String,
}

/// The AppVar `name` holding `bytes`, the library and its export written to a directory, and mcexport run on the paths.
fn export(tag: &str, name: &str, bytes: &[u8]) -> (Ran, String) {
    let dir = Dir::new(tag);
    let mclib = built().library.clone().expect("a library");
    let text = library::export(&mclib).expect("the library exports");
    let file = dir.write(
        "proof.8xv",
        &write_appvar(name, bytes).expect("the file is written"),
    );
    let library = dir.write("test.mclib", &mclib);
    let database = dir.write("test.mm", text.as_bytes());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = mcexport::run(
        [
            "mcexport",
            &file,
            "--library",
            &library,
            "--database",
            &database,
        ],
        &mut out,
        &mut err,
    );
    let ran = Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    };
    (ran, text)
}

/// The database with `statement` in the place of `label`'s proof, every theorem of it verified by mcpack.
#[track_caller]
fn verified(text: &str, label: &str, statement: &str) {
    let spliced = mcedit::oracle::splice(text, label, statement).expect("the theorem is there");
    let db = mm::parse(spliced.into_bytes()).expect("the spliced database parses");
    let theorems: Vec<_> = db.theorems().collect();
    assert_eq!(theorems.len(), 2, "a1i and tnv");
    for theorem in theorems {
        assert_eq!(
            Verifier::new(&db).verify(theorem),
            Ok(()),
            "{}",
            db.stmt(theorem).label
        );
    }
}

const A1I: &str = "  a1i $p |- ( ps -> ph ) $= f.0 f.1 f.0 wi a1i.e1 f.0 f.1 ax-1 ax-mp $.\n";

/// The walk of a1i: Aply ax-mp, Aply ax-1 (the model lists it first, a headed conclusion before the bare one), then Use
/// of the hypothesis in the Hyps view.
fn a1i_finished(real: bool) {
    let (mut w, n) = settled_try(real, "a1i");
    aply(&mut w, n, "ax-mp");
    assert_eq!(&listed(&w)[..2], ["ax-1", "ax-mp"], "ax-1 is listed first");
    aply(&mut w, n, "ax-1");
    assert_ne!(
        live_frame(&mut w)[FRAME_GOAL],
        0xFF,
        "the hypothesis is open"
    );
    use_hyp(&mut w, 0, ENTER, Key::Enter);
    assert_eq!(live_frame(&mut w)[FRAME_GOAL], 0xFF, "no goal is open");
    says(&mut w, &[(1, "Proof finished")]);
    let (name, bytes) = leave(&mut w, n);
    assert_eq!(steps_of(&bytes), 3);
    let (ran, text) = export("a1i", &name, &bytes);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, A1I, ""));
    verified(&text, "a1i", &ran.out);
}

/// Stopped after the first Aply, with the unknown and the other half of ax-mp open.
fn a1i_open(real: bool) {
    let (mut w, n) = settled_try(real, "a1i");
    aply(&mut w, n, "ax-mp");
    let (name, bytes) = leave(&mut w, n);
    assert_eq!(steps_of(&bytes), 1);
    let (ran, _) = export("open", &name, &bytes);
    assert_eq!(
        (ran.code, ran.out.as_str()),
        (mcexport::PROOF, ""),
        "{}",
        ran.err
    );
    assert_eq!(
        ran.err,
        "the proof is not finished: 2 goals are open\n|- ?0\n|- ( ?0 -> ( ps -> ph ) )\n"
    );
}

const TNV: &str = "  tnv $p |- ( ch -> ch ) $= f.2 f.2 f.2 wi f.2 f.2 ax-id2 g1 $.\n";

/// The walk that ends on "No open goals" and "Not valid yet": the calculator has no finish, the model's finish
/// gives the unknown left a variable.
fn tnv_not_valid_yet(real: bool) {
    let (mut w, n) = settled_try(real, "tnv");
    aply(&mut w, n, "g1");
    aply(&mut w, n, "ax-id2");
    assert_eq!(live_frame(&mut w)[FRAME_GOAL], 0xFF, "no goal is open");
    says(&mut w, &[(1, "No open goals"), (2, "Not valid yet")]);
    let (name, bytes) = leave(&mut w, n);
    assert_eq!(steps_of(&bytes), 2);
    let (ran, text) = export("tnv", &name, &bytes);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (0, TNV, ""));
    verified(&text, "tnv", &ran.out);
}

both! {
    export_stub, export_real, a1i_finished;
    open_stub, open_real, a1i_open;
    unbound_stub, unbound_real, tnv_not_valid_yet;
}
