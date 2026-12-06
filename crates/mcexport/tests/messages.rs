mod rig;

use mcexport::PROOF;
use rig::{Rig, file_of, refused};

/// One unknown, `ps` of axk, that no variable can take under the `$d` the theorem lacks.
const SRC: &str = "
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

#[test]
fn one_unknown_with_no_value_is_named_in_the_singular() {
    let rig = Rig::new(SRC);
    let bytes = rig.saved("tk", &[(0, "axk"), (1, "axv")]);
    let file = file_of(&rig, "tk", &bytes);
    refused(
        &rig,
        &file,
        PROOF,
        "the proof has no goal open but is not finished\n1 unknown has no value: the finish found no variable for it that breaks no distinct variable rule",
    );
}
