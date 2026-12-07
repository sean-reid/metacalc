mod rig;

use mcexport::{OK, USAGE};
use rig::{A1I, A1I_STEPS, Rig, SRC, go, text};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
enum Input {
    Proof,
    Library,
    Database,
}

impl Input {
    fn role(self) -> &'static str {
        match self {
            Input::Proof => "the .8xv file",
            Input::Library => "the library",
            Input::Database => "the database",
        }
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn refuse_as_output(how: &str, alias: impl Fn(&Rig, &Path) -> PathBuf) {
    for input in [Input::Proof, Input::Library, Input::Database] {
        let rig = Rig::new(SRC);
        let proof = rig.write(
            "proof.8xv",
            &rig.appvar("a1i", &rig.saved("a1i", &A1I_STEPS)),
        );
        let real = match input {
            Input::Proof => proof.clone(),
            Input::Library => rig.library.clone(),
            Input::Database => rig.database.clone(),
        };
        let before = std::fs::read(&real).unwrap();
        let listed = names(&rig.dir);
        let output = alias(&rig, &real);
        let to = text(&output);
        let ran = go(&rig, &proof, &["-o", &to]);
        let message = format!(
            "{to}: -o is {} the command reads ({}); give -o another file\n",
            input.role(),
            text(&real)
        );
        assert_eq!(ran.code, USAGE, "{how}, {}", input.role());
        assert_eq!(ran.out, "", "{how}, {}", input.role());
        assert_eq!(ran.err, message, "{how}, {}", input.role());
        assert_eq!(std::fs::read(&real).unwrap(), before, "{how}");
        let mut now = names(&rig.dir);
        now.retain(|n| !n.starts_with("alias"));
        assert_eq!(now, listed, "{how}");
    }
}

#[test]
fn an_output_with_the_name_of_an_input_is_refused() {
    refuse_as_output("same name", |_, real| real.to_path_buf());
}

#[test]
fn an_output_reached_by_a_relative_path_is_refused() {
    refuse_as_output("relative", |rig, real| {
        let name = real.file_name().unwrap();
        std::fs::create_dir_all(rig.dir.join("alias-sub")).unwrap();
        rig.dir.join("alias-sub").join("..").join(".").join(name)
    });
}

#[cfg(unix)]
#[test]
fn an_output_that_links_to_an_input_is_refused() {
    refuse_as_output("symbolic link", |rig, real| {
        let link = rig.dir.join("alias-link");
        std::os::unix::fs::symlink(real, &link).unwrap();
        link
    });
}

#[test]
fn an_output_hard_linked_to_an_input_is_refused() {
    refuse_as_output("hard link", |rig, real| {
        let link = rig.dir.join("alias-hard");
        std::fs::hard_link(real, &link).unwrap();
        link
    });
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn an_output_that_differs_in_case_is_refused() {
    refuse_as_output("case", |rig, real| {
        let name = real.file_name().unwrap().to_string_lossy().to_uppercase();
        let upper = rig.dir.join(name);
        if !upper.exists() {
            return real.to_path_buf();
        }
        upper
    });
}

#[test]
fn an_output_that_is_no_input_is_written_or_replaced() {
    let rig = Rig::new(SRC);
    let proof = rig.write(
        "proof.8xv",
        &rig.appvar("a1i", &rig.saved("a1i", &A1I_STEPS)),
    );
    let out = rig.dir.join("out.mm");
    let to = text(&out);
    let ran = go(&rig, &proof, &["-o", &to]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (OK, "", ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), A1I);
    std::fs::write(&out, "old\n").unwrap();
    let ran = go(&rig, &proof, &["-o", &to]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (OK, "", ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), A1I);
}
