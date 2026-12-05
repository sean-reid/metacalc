mod rig;

use mcexport::{FILE, OK, PROOF, USAGE};
use mcpack::mm::{self, Verifier};
use rig::{Ran, Rig, SRC, run, text};
use std::path::Path;

const A1I: &str = "  a1i $p |- ( ps -> ph ) $= f.0 f.1 f.0 wi a1i.e1 f.0 f.1 ax-1 ax-mp $.\n";
const ID: &str =
    "  id $p |- ( ph -> ph ) $= f.0 f.0 f.0 wi f.0 f.0 f.0 f.0 wi ax-1 f.0 f.0 ax-1\n    mpd $.\n";
const T: &str = "  t $p |- ( ph -> ph ) $= f.0 f.1 f.2 f.1 f.2 axv ax $.\n";

const A1I_STEPS: [(u32, &str); 3] = [(0, "ax-mp"), (2, "ax-1"), (1, "a1i.e1")];
const ID_STEPS: [(u32, &str); 3] = [(0, "mpd"), (2, "ax-1"), (1, "ax-1")];
const T_STEPS: [(u32, &str); 2] = [(0, "ax"), (1, "axv")];

fn go(rig: &Rig, file: &Path, extra: &[&str]) -> Ran {
    let mut args = vec![
        text(file),
        "--library".into(),
        text(&rig.library),
        "--database".into(),
        text(&rig.database),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run(&args)
}

/// The exit code and message of a refusal, with nothing on standard output and the `-o` path
/// absent, or as it was when it existed.
fn refused(rig: &Rig, file: &Path, code: u8, message: &str) {
    refused_with(rig, &rig.library, &rig.database, file, code, message);
}

fn refused_with(rig: &Rig, library: &Path, database: &Path, file: &Path, code: u8, message: &str) {
    let out = rig.dir.join("out.mm");
    let _ = std::fs::remove_file(&out);
    let args = |extra: &[&str]| {
        let mut args = vec![
            text(file),
            "--library".into(),
            text(library),
            "--database".into(),
            text(database),
        ];
        args.extend(extra.iter().map(|s| s.to_string()));
        args
    };
    let call = |args: &[String]| run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    let ran = call(&args(&[]));
    assert_eq!(ran.err, format!("{message}\n"));
    assert_eq!((ran.code, ran.out.as_str()), (code, ""));
    let to = text(&out);
    let ran = call(&args(&["-o", &to]));
    assert_eq!(ran.err, format!("{message}\n"));
    assert_eq!((ran.code, ran.out.as_str()), (code, ""));
    assert!(!out.exists(), "-o was created");
    std::fs::write(&out, "kept\n").unwrap();
    let ran = call(&args(&["--output", &to]));
    assert_eq!(ran.err, format!("{message}\n"));
    assert_eq!((ran.code, ran.out.as_str()), (code, ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "kept\n");
}

/// `proof` is the AppVar's bytes saved for `theorem`, written to a file named for it.
fn file_of(rig: &Rig, theorem: &str, proof: &[u8]) -> std::path::PathBuf {
    rig.write("proof.8xv", &rig.appvar(theorem, proof))
}

fn resum(bytes: &mut [u8]) {
    let sum = bytes[..14]
        .iter()
        .chain(&bytes[16..])
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)));
    bytes[14..16].copy_from_slice(&sum.to_le_bytes());
}

/// The database with `statement` in the place of the theorem, every theorem verified.
fn verified_everywhere(rig: &Rig, label: &str, statement: &str) {
    let spliced = mcedit::oracle::splice(&rig.text, label, statement).unwrap();
    let db = mm::parse(spliced.into_bytes()).unwrap();
    let mut checked = 0;
    for theorem in db.theorems() {
        assert_eq!(
            Verifier::new(&db).verify(theorem),
            Ok(()),
            "{}",
            db.stmt(theorem).label
        );
        checked += 1;
    }
    assert_eq!(checked, 6);
}

#[test]
fn a_proof_closed_by_a_hypothesis_is_written_as_the_database_wrote_its_own() {
    let rig = Rig::new(SRC);
    let file = file_of(&rig, "a1i", &rig.saved("a1i", &A1I_STEPS));
    let ran = go(&rig, &file, &[]);
    assert_eq!(
        (ran.code, ran.out.as_str(), ran.err.as_str()),
        (OK, A1I, "")
    );
    verified_everywhere(&rig, "a1i", &ran.out);
}

#[test]
fn an_unknown_the_finish_binds_is_written_as_the_variable_it_took() {
    let rig = Rig::new(SRC);
    let bytes = rig.saved("id", &ID_STEPS);
    let ran = go(&rig, &file_of(&rig, "id", &bytes), &[]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (OK, ID, ""));
    verified_everywhere(&rig, "id", &ran.out);
}

#[test]
fn a_proof_whose_finish_must_keep_two_variables_apart_is_written_with_both() {
    let rig = Rig::new(SRC);
    let bytes = rig.saved("t", &T_STEPS);
    let ran = go(&rig, &file_of(&rig, "t", &bytes), &[]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (OK, T, ""));
    verified_everywhere(&rig, "t", &ran.out);
}

#[test]
fn the_statement_goes_to_the_output_file_and_replaces_one_that_was_there() {
    let rig = Rig::new(SRC);
    let file = file_of(&rig, "a1i", &rig.saved("a1i", &A1I_STEPS));
    let out = rig.dir.join("a1i.mm");
    let ran = go(&rig, &file, &["-o", &text(&out)]);
    assert_eq!((ran.code, ran.out.as_str(), ran.err.as_str()), (OK, "", ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), A1I);
    std::fs::write(&out, "older and longer than the statement ".repeat(8)).unwrap();
    let ran = go(&rig, &file, &["--output", &text(&out)]);
    assert_eq!((ran.code, ran.out.as_str()), (OK, ""));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), A1I);
}

#[test]
fn the_archived_flag_and_the_short_header_open_the_same_proof() {
    let rig = Rig::new(SRC);
    let bytes = rig.saved("a1i", &A1I_STEPS);
    let mut wrapped = rig.appvar("a1i", &bytes);
    wrapped[55 + 14] = 0x80;
    let at = wrapped.len() - 2;
    let sum = wrapped[55..at].iter().map(|&b| u32::from(b)).sum::<u32>() as u16;
    wrapped[at..].copy_from_slice(&sum.to_le_bytes());
    let ran = go(&rig, &rig.write("archived.8xv", &wrapped), &[]);
    assert_eq!((ran.code, ran.out.as_str()), (OK, A1I));
}

#[test]
fn every_usage_error_exits_2_and_writes_nothing() {
    let out = std::env::temp_dir().join(format!("mcexport-usage-{}", std::process::id()));
    let to = text(&out);
    let cases: [&[&str]; 5] = [
        &[],
        &["a.8xv"],
        &["a.8xv", "--library", "a.mclib"],
        &["--library", "a.mclib", "--database", "a.mm"],
        &[
            "a.8xv",
            "--library",
            "a.mclib",
            "--database",
            "a.mm",
            "--nope",
            "-o",
            &to,
        ],
    ];
    for args in cases {
        let ran = run(args);
        assert_eq!(ran.code, USAGE, "{args:?}");
        assert_eq!(ran.out, "", "{args:?}");
        assert!(ran.err.starts_with("error: "), "{args:?}: {}", ran.err);
    }
    assert!(run(&["a.8xv"]).err.contains("--library <FILE>"));
    assert!(!out.exists());
}

#[test]
fn help_lists_every_exit_code_and_is_not_an_error() {
    for flag in ["--help", "-h"] {
        let ran = run(&[flag]);
        assert_eq!((ran.code, ran.err.as_str()), (OK, ""));
        for line in [
            "  0  the statement was written",
            "  2  the arguments are wrong",
            "  3  a file cannot be read or is refused (the .8xv, the library, the database), or the output",
            "  4  the proof is refused:",
            "  5  the reference verifier rejects the statement in the database",
            "--library <FILE>",
            "--database <FILE>",
            "-o, --output <FILE>",
        ] {
            assert!(ran.out.contains(line), "{flag}: {line}");
        }
    }
    assert_eq!(mcexport::USAGE, 2);
    assert_eq!(mcexport::FILE, 3);
    assert_eq!(mcexport::PROOF, 4);
    assert_eq!(mcexport::REJECTED, 5);
}

const MISSING: &str = "No such file or directory (os error 2)";

#[test]
fn a_file_that_cannot_be_read_is_refused_by_name() {
    let rig = Rig::new(SRC);
    let file = file_of(&rig, "a1i", &rig.saved("a1i", &A1I_STEPS));
    let gone = rig.dir.join("gone");
    let gone_text = text(&gone);
    refused(&rig, &gone, FILE, &format!("{gone_text}: {MISSING}"));
    refused_with(
        &rig,
        &gone,
        &rig.database,
        &file,
        FILE,
        &format!("{gone_text}: {MISSING}"),
    );
    refused_with(
        &rig,
        &rig.library,
        &gone,
        &file,
        FILE,
        &format!("{gone_text}: {MISSING}"),
    );
}

#[test]
fn a_variable_file_that_is_damaged_is_refused_with_the_parser_s_message() {
    let rig = Rig::new(SRC);
    let mut wrapped = rig.appvar("a1i", &rig.saved("a1i", &A1I_STEPS));
    let at = wrapped.len() - 1;
    let stored = u16::from_le_bytes([wrapped[at - 1], wrapped[at]]);
    wrapped[at] ^= 0x01;
    let bad = u16::from_le_bytes([wrapped[at - 1], wrapped[at]]);
    let file = rig.write("damaged.8xv", &wrapped);
    refused(
        &rig,
        &file,
        FILE,
        &format!(
            "{}: the checksum is wrong: the file stores {bad:#06x} and its entries sum to {stored:#06x}",
            text(&file)
        ),
    );
}

#[test]
fn a_library_the_kernel_does_not_accept_is_refused() {
    let rig = Rig::new(SRC);
    let file = file_of(&rig, "a1i", &rig.saved("a1i", &A1I_STEPS));
    let junk = rig.write("junk.mclib", b"not a library at all, not even close");
    let mut flipped = rig.mclib.clone();
    flipped[40] ^= 0x01;
    let damaged = rig.write("damaged.mclib", &flipped);
    for library in [junk, damaged] {
        let message = format!(
            "{}: it is not a library the kernel accepts, build it again with mcpack (the packed library does not load: Malformed)",
            text(&library)
        );
        refused_with(&rig, &library, &rig.database, &file, FILE, &message);
    }
}

#[test]
fn a_database_that_is_not_the_librarys_export_is_refused() {
    let rig = Rig::new(SRC);
    let file = file_of(&rig, "a1i", &rig.saved("a1i", &A1I_STEPS));
    let other = Rig::new(&SRC.replace("last $p |- ( ph -> ( ph -> ph ) ) $= wph wph ax-1 $.", ""));
    let wrong = [
        other.database.clone(),
        rig.write("noted.mm", format!("$( noted $)\n{}", rig.text).as_bytes()),
        rig.write(
            "edited.mm",
            rig.text.replace("( axv ) AAB", "( axv ) BAB").as_bytes(),
        ),
    ];
    for database in wrong {
        refused_with(
            &rig,
            &rig.library,
            &database,
            &file,
            FILE,
            &format!(
                "{0}: it is not the export of {1}; write it with `mcpack export {1} -o {0}`",
                text(&database),
                text(&rig.library)
            ),
        );
    }
}

#[test]
fn an_output_that_cannot_be_written_is_refused_after_everything_else_passed() {
    let rig = Rig::new(SRC);
    let file = file_of(&rig, "a1i", &rig.saved("a1i", &A1I_STEPS));
    let out = rig.dir.join("nowhere").join("out.mm");
    let ran = go(&rig, &file, &["-o", &text(&out)]);
    assert_eq!(ran.code, FILE);
    assert_eq!(ran.out, "");
    assert_eq!(ran.err, format!("{}: {MISSING}\n", text(&out)));
}

fn saved_a1i(rig: &Rig) -> Vec<u8> {
    let bytes = rig.saved("a1i", &A1I_STEPS);
    assert_eq!(bytes.len(), 25);
    bytes
}

#[test]
fn an_appvar_that_does_not_open_is_refused_with_the_reason_the_model_gives() {
    let rig = Rig::new(SRC);
    let good = saved_a1i(&rig);
    let mut longer = good.clone();
    longer.push(0);
    let mut magic = good.clone();
    magic[0] = b'X';
    let mut version = good.clone();
    version[4] = 2;
    let mut sum = good.clone();
    sum[16] ^= 1;
    let mut theorem = good.clone();
    theorem[9..11].copy_from_slice(&rig.number("ax-1").to_le_bytes());
    resum(&mut theorem);
    let mut tag = good.clone();
    tag[24] = 0x80;
    resum(&mut tag);
    let mut mark = good.clone();
    mark[16] &= 0x7f;
    resum(&mut mark);
    let cases: [(&str, Vec<u8>, String); 8] = [
        (
            "length",
            longer,
            "the AppVar's 26 bytes do not match the steps its header counts. The calculator cuts the AppVar to its steps when Try is left, so a file saved before leaving does not open: leave Try, then save the AppVar again".into(),
        ),
        ("magic", magic, "the AppVar is not a saved proof: it does not start with MCTP".into()),
        (
            "version",
            version,
            "the AppVar was saved by another version of the app than this tool reads".into(),
        ),
        (
            "sum",
            sum,
            "the AppVar's own checksum is wrong, so it is damaged; save it from the calculator again".into(),
        ),
        (
            "theorem",
            theorem,
            "the AppVar names a theorem that is not a theorem of this library".into(),
        ),
        (
            "tag",
            tag,
            "step 3 has a type the saved form does not define, so the AppVar is damaged".into(),
        ),
        (
            "mark",
            mark,
            "the first step does not start a group, so the AppVar is damaged".into(),
        ),
        (
            "library",
            {
                let mut other = good.clone();
                other[5..9].copy_from_slice(&(rig.crc ^ 0x0001_0000).to_le_bytes());
                other
            },
            format!(
                "the proof was made with another library: it was saved against checksum {:08x} and the library given has {:08x}; give the library the calculator holds",
                rig.crc ^ 0x0001_0000,
                rig.crc
            ),
        ),
    ];
    for (name, bytes, message) in cases {
        let file = file_of(&rig, "a1i", &bytes);
        eprintln!("{name}");
        refused(&rig, &file, PROOF, &message);
    }
}

#[test]
fn a_step_that_does_not_replay_is_named_by_position_with_the_models_reason() {
    let rig = Rig::new(SRC);
    let good = saved_a1i(&rig);
    let patched = |patch: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = good.clone();
        patch(&mut bytes);
        resum(&mut bytes);
        file_of(&rig, "a1i", &bytes)
    };
    // ax-1 on the theorem's own goal
    let file = patched(&|b| b[17] = 1);
    refused(
        &rig,
        &file,
        PROOF,
        "step 1 does not replay: it does not fit the goal: the two sides do not have the same shape",
    );
    // a hypothesis the theorem does not have
    let file = patched(&|b| b[23] = 1);
    refused(
        &rig,
        &file,
        PROOF,
        "step 3 does not replay: the step closes with a hypothesis the theorem does not have",
    );
    // an assertion number the library does not have
    let file = patched(&|b| b[20..22].copy_from_slice(&0x3fffu16.to_le_bytes()));
    refused(
        &rig,
        &file,
        PROOF,
        "step 2 does not replay: the step names something that is not an axiom or theorem of the library",
    );
    // a goal the proof does not have
    let file = patched(&|b| b[19] = 0x80 | 9);
    refused(
        &rig,
        &file,
        PROOF,
        "step 2 does not replay: the step names a goal the proof does not have",
    );
}

#[test]
fn a_step_that_breaks_a_distinct_variable_rule_names_the_rule() {
    let rig = Rig::new(SRC);
    let mut bytes = rig.saved("w", &[(0, "axv")]);
    let axd = rig.number("axd");
    bytes[17..19].copy_from_slice(&axd.to_le_bytes());
    resum(&mut bytes);
    let file = file_of(&rig, "w", &bytes);
    refused(
        &rig,
        &file,
        PROOF,
        "step 1 does not replay: it breaks a distinct variable rule: axd needs two terms with no variable in common, but both hold ph",
    );
}

#[test]
fn an_appvar_named_for_another_theorem_is_refused() {
    let rig = Rig::new(SRC);
    let bytes = saved_a1i(&rig);
    let other = rig.number("a1i") + 1;
    let file = rig.write("other.8xv", &rig.appvar_named(other, &bytes));
    refused(
        &rig,
        &file,
        PROOF,
        &format!(
            "the AppVar is named MP{other:04X} but the proof in it is for a1i, theorem {:04X}",
            rig.number("a1i")
        ),
    );
}

#[test]
fn a_proof_with_goals_open_lists_them_one_a_line() {
    let rig = Rig::new(SRC);
    let bytes = rig.saved("a1i", &[(0, "ax-mp")]);
    let file = file_of(&rig, "a1i", &bytes);
    refused(
        &rig,
        &file,
        PROOF,
        "the proof is not finished: 2 goals are open\n|- ?0\n|- ( ?0 -> ( ps -> ph ) )",
    );
    let bytes = rig.saved("a1i", &[]);
    let file = file_of(&rig, "a1i", &bytes);
    refused(
        &rig,
        &file,
        PROOF,
        "the proof is not finished: 1 goal is open\n|- ( ps -> ph )",
    );
}

#[test]
fn a_proof_with_no_goal_open_that_the_finish_could_not_finish_gives_the_reason() {
    let rig = Rig::new(SRC);
    let bytes = rig.saved("tn", &T_STEPS);
    let file = file_of(&rig, "tn", &bytes);
    refused(
        &rig,
        &file,
        PROOF,
        "the proof has no goal open but is not finished\n2 unknowns have no value: the finish found no variable for them that breaks no distinct variable rule",
    );
}
