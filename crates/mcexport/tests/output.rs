mod rig;

use mcexport::FILE;
use mcpack::{library, mm};
use rig::{Rig, SRC, run, text};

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
fn a_library_whose_syntax_axioms_are_no_grammar_is_refused_by_the_kernel() {
    let head = "$c ( ) -> wff |- $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\nwi $a wff ( ph -> ps ) $.\n";
    let tail = "ax-1 $a |- ( ph -> ( ps -> ph ) ) $.\n";
    let bad = [
        "wc $a wff ph $.\n",
        "wc $a wff ph ph $.\n",
        "${ e $e |- ph $. wc $a wff ( ph ) $. $}\n",
        "wc $a wff ph ps $.\nwd $a wff ph $.\n",
    ];
    let good = Rig::new(&format!("{head}{tail}"));
    assert!(good.text.contains("wi $a"));
    for rule in bad {
        let src = format!("{head}{rule}{tail}");
        let db = mm::parse(src.clone().into_bytes()).unwrap();
        assert!(mm::Grammar::new(&db, &[("|-", "wff")]).is_err(), "{src}");
        let roots: Vec<_> = (0..db.stmts.len() as u32)
            .filter(|&id| db.stmt(id).kind.is_assertion())
            .collect();
        let packed = library::pack(&db, &roots).expect("the library packs");
        let path = good.write("bad.mclib", &packed);
        let ran = run(&[
            &text(&good.write("proof.8xv", b"")),
            "--library",
            &text(&path),
            "--database",
            &text(&good.database),
        ]);
        assert_eq!((ran.code, ran.out.as_str()), (FILE, ""), "{src}");
        let prefix = format!(
            "{}: it is not a library the kernel accepts, build it again with mcpack (",
            path.display()
        );
        assert!(ran.err.starts_with(&prefix), "{src}: {}", ran.err);
    }
}
