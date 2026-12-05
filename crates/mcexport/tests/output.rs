mod rig;

use mcexport::FILE;
use rig::{Rig, SRC, refused, run, text};

const A1I_STEPS: [(u32, &str); 3] = [(0, "ax-mp"), (2, "ax-1"), (1, "a1i.e1")];

fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn an_output_that_cannot_be_replaced_leaves_nothing_beside_it() {
    let rig = Rig::new(SRC);
    let file = rig.write(
        "proof.8xv",
        &rig.appvar("a1i", &rig.saved("a1i", &A1I_STEPS)),
    );
    let beside = rig.dir.join("beside");
    let target = beside.join("out.mm");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("inner"), "kept\n").unwrap();
    let to = text(&target);
    let ran = run(&[
        &text(&file),
        "--library",
        &text(&rig.library),
        "--database",
        &text(&rig.database),
        "-o",
        &to,
    ]);
    assert_eq!((ran.code, ran.out.as_str()), (FILE, ""));
    let message = ran
        .err
        .strip_prefix(&format!("{to}: "))
        .expect("names the output");
    assert!(message.ends_with('\n') && message.len() > 1, "{message:?}");
    assert_eq!(names(&beside), ["out.mm"]);
    assert_eq!(names(&target), ["inner"]);
    assert_eq!(
        std::fs::read_to_string(target.join("inner")).unwrap(),
        "kept\n"
    );
}

#[test]
fn a_library_the_kernel_takes_but_the_editor_has_no_grammar_for_is_refused() {
    let head = "$c ( ) -> wff |- $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\nwi $a wff ( ph -> ps ) $.\n";
    let tail = "ax-1 $a |- ( ph -> ( ps -> ph ) ) $.\n";
    let rule = |label: &str| {
        format!(
            "the syntax axiom {label} cannot be a grammar rule: its body is empty or repeats a variable, or it has a hypothesis that is not a variable of the body"
        )
    };
    let left = |label: &str| {
        format!(
            "the syntax axiom {label} is left-recursive: it can begin with its own typecode before any constant"
        )
    };
    let cases = [
        (format!("{head}wc $a wff ph $.\n{tail}"), left("wc")),
        (format!("{head}wc $a wff ph ph $.\n{tail}"), rule("wc")),
        (
            format!("{head}${{ e $e |- ph $. wc $a wff ( ph ) $. $}}\n{tail}"),
            rule("wc"),
        ),
        (
            format!("{head}wc $a wff ph ps $.\nwd $a wff ph $.\n{tail}"),
            left("wd"),
        ),
        (
            "$c |- A $.\n$v x $.\nvx $f A x $.\nax $a |- x $.\n".to_string(),
            "the constant wff is not in the database".to_string(),
        ),
    ];
    for (src, reason) in cases {
        let rig = Rig::without_grammar(&src);
        let proof = rig.write("proof.8xv", b"");
        let message = format!(
            "{}: it has no grammar the editor can use ({reason})",
            rig.library.display()
        );
        refused(&rig, &proof, FILE, &message);
    }
}
