mod rig;

use mcexport::{OK, PROOF};
use mcpack::mm::Kind;
use rig::{A1I, A1I_STEPS, Rig, SRC, file_of, go, refused};

/// One unknown, `ps` of axk, that no variable can take under the `$d` the theorem lacks.
const LEFT: &str = "
$c ( ) -> wff |- $.
$v ph ps $.
wph $f wff ph $.
wps $f wff ps $.
wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${
  $d ph ps $.
  axk.1 $e |- ( ps -> ps ) $.
  axk $a |- ( ph -> ph ) $.
$}
tk $p |- ( ph -> ph ) $= wph wph axv $.
";

/// Twenty variables of `wff`, each in an axiom so the library keeps it, and a theorem whose last
/// step leaves two unknowns that no variable pair fits: the finish tries 20 for the first and 20
/// under each of those.
fn many() -> String {
    let more: String = (0..17).map(|i| format!(" v{i}")).collect();
    let floats: String = (0..17)
        .map(|i| format!("wv{i} $f wff v{i} $.\nax{i} $a |- ( v{i} -> v{i} ) $.\n"))
        .collect();
    format!(
        "
$c ( ) -> wff |- $.
$v ph ps ch{more} $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
{floats}wi $a wff ( ph -> ps ) $.
axv $a |- ( ph -> ps ) $.
${{
  $d ps ch $.
  ax.1 $e |- ( ps -> ch ) $.
  ax $a |- ( ph -> ph ) $.
$}}
tn $p |- ( ph -> ph ) $= wph wph axv $.
"
    )
}

fn resum(bytes: &mut [u8]) {
    let sum = bytes[..14]
        .iter()
        .chain(&bytes[16..])
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
}

fn with_mark(bytes: &[u8], mark: u8) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[11] = mark;
    resum(&mut bytes);
    bytes
}

#[test]
fn a_finished_proof_exports_whether_the_mark_is_fe_or_ff() {
    let rig = Rig::new(SRC);
    let saved = rig.saved("a1i", &A1I_STEPS);
    assert_eq!(saved[11], 0xfe);
    for mark in [0xfe, 0xff] {
        let bytes = with_mark(&saved, mark);
        assert_eq!(bytes[11], mark);
        let ran = go(&rig, &file_of(&rig, "a1i", &bytes), &[]);
        assert_eq!(
            (ran.code, ran.out.as_str(), ran.err.as_str()),
            (OK, A1I, ""),
            "mark {mark:#x}"
        );
    }
}

#[test]
fn fe_on_a_proof_with_a_goal_open_is_refused_as_unfinished_like_ff() {
    let rig = Rig::new(SRC);
    let saved = rig.saved("a1i", &A1I_STEPS[..2]);
    assert_eq!(saved[11], 0xff);
    for mark in [0xfe, 0xff] {
        let bytes = with_mark(&saved, mark);
        let file = file_of(&rig, "a1i", &bytes);
        refused(
            &rig,
            &file,
            PROOF,
            "the proof is not finished: 1 goal is open\n|- ph",
        );
    }
}

#[test]
fn fe_on_a_proof_with_an_unknown_left_is_refused_as_unfinished_like_ff() {
    let rig = Rig::new(LEFT);
    let saved = rig.saved("tk", &[(0, "axk"), (1, "axv")]);
    assert_eq!(saved[11], 0xff);
    for mark in [0xfe, 0xff] {
        let file = file_of(&rig, "tk", &with_mark(&saved, mark));
        refused(
            &rig,
            &file,
            PROOF,
            "the proof has no goal open but is not finished\n1 unknown has no value: the finish found no variable for it that breaks no distinct variable rule",
        );
    }
}

#[test]
fn a_last_step_whose_finish_passes_the_cap_is_refused_with_the_tries_it_needed() {
    let rig = Rig::new(&many());
    let saved = rig.with(|db, catalog| {
        let mut trial = mcedit::Trial::start(catalog.clone(), db.find("tn").unwrap()).unwrap();
        trial.set_finish(false);
        for (goal, label) in [(0, "ax"), (1, "axv")] {
            let id = db.find(label).unwrap();
            assert_ne!(db.stmt(id).kind, Kind::Essential);
            trial.apply(goal, id).unwrap();
        }
        trial.save(None)
    });
    assert_eq!((saved[11], saved[12]), (0xff, 2));
    let file = file_of(&rig, "tn", &saved);
    refused(
        &rig,
        &file,
        PROOF,
        "step 2 does not replay: the finish needed more than 400 tries to give the unknowns variables",
    );
}
