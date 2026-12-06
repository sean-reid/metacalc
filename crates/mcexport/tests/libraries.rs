use mcedit::oracle::{End, Failure, Unfinished, drive, splice};
use mcedit::{Cap, Catalog, Trial};
use mcexport::tifile::write_appvar;
use mcexport::{FILE, OK, PROOF, REJECTED, USAGE};
use mcpack::library;
use mcpack::mm::{self, Grammar, Verifier};
use std::collections::BTreeMap;
use std::time::Instant;

/// Every this many exported statements go to the sample, and every one the finish completed.
const SAMPLE_EVERY: usize = 50;

/// Every this many exported statements, counting from the first, are given again padded to 304 bytes.
const PAD_EVERY: usize = 50;

/// What the command did with each theorem of a library whose own proof the model replayed.
#[derive(Default)]
struct Tally {
    theorems: usize,
    /// The reference check does not accept the library's own proof, so `drive` has nothing to replay.
    original: Vec<String>,
    /// `drive` failed in another way.
    failed: Vec<String>,
    /// Steps refused by a cap, with the label and the cap.
    caps: Vec<(String, Cap)>,
    stuck: Vec<String>,
    search: Vec<String>,
    unfinished: Vec<String>,
    /// Statements written, each spliced into the database and verified.
    exported: Vec<String>,
    /// Exported proofs whose last step ran a finish that assigned.
    completed: Vec<String>,
    /// The theorems the command refused, by exit code.
    refused: BTreeMap<u8, Vec<String>>,
    /// Statements in the sample for metamath-exe, written when `MC_EXPORT_SAMPLE` names a directory.
    sampled: usize,
    /// Statements of the sample's database that are not the library's own.
    differing: usize,
    /// Every this many exported proofs, saved again as the calculator holds it while Try is open.
    padded: usize,
    /// Proofs of the sample that already have 96 steps, so there is nothing to pad.
    full: usize,
    /// The seconds the command spent, in total.
    command: f64,
}

fn dir() -> String {
    std::env::var("MC_LIBRARIES").expect("MC_LIBRARIES names the built libraries")
}

fn sweep(name: &str) -> Tally {
    let temp = std::env::temp_dir().join(format!("mcexport-sweep-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).unwrap();
    let mclib = std::fs::read(format!("{}/{name}.mclib", dir())).unwrap();
    let text = std::fs::read_to_string(format!("{}/{name}.mm", dir())).unwrap();
    assert_eq!(library::export(&mclib).unwrap(), text, "{name}: the export");
    let db = mm::parse(text.clone().into_bytes()).unwrap();
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, library::crc32(&mclib[8..]));
    let paths: Vec<String> = ["proof.8xv", "lib.mclib", "lib.mm"]
        .iter()
        .map(|file| temp.join(file).display().to_string())
        .collect();
    std::fs::write(&paths[1], &mclib).unwrap();
    std::fs::write(&paths[2], &text).unwrap();
    let mut tally = Tally::default();
    let mut statements = Vec::new();
    for theorem in db.theorems() {
        tally.theorems += 1;
        let label = db.stmt(theorem).label.clone();
        let driven = match drive(&catalog, theorem) {
            Ok(driven) => driven,
            Err(Failure::Original(_)) => {
                tally.original.push(label);
                continue;
            }
            Err(_) => {
                tally.failed.push(label);
                continue;
            }
        };
        match driven.end {
            End::Finished => {}
            End::Refused { cap, .. } => tally.caps.push((label.clone(), cap)),
            End::Stuck { .. } => tally.stuck.push(label.clone()),
            End::Search { .. } => tally.search.push(label.clone()),
            End::Unfinished(Unfinished::Unknowns(_) | Unfinished::Rule) => {
                tally.unfinished.push(label.clone())
            }
        }
        let bytes = driven.trial.save(None);
        let number = catalog.number(theorem).unwrap();
        std::fs::write(
            &paths[0],
            write_appvar(&format!("MP{number:04X}"), &bytes).unwrap(),
        )
        .unwrap();
        let args = [
            "mcexport",
            &paths[0],
            "--library",
            &paths[1],
            "--database",
            &paths[2],
        ];
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let started = Instant::now();
        let code = mcexport::run(args, &mut out, &mut err);
        tally.command += started.elapsed().as_secs_f64();
        if code != OK {
            assert!(out.is_empty(), "{name} {label}: output on a refusal");
            assert!(!err.is_empty(), "{name} {label}: a refusal says why");
            tally.refused.entry(code).or_default().push(label);
            continue;
        }
        assert!(
            err.is_empty(),
            "{name} {label}: {}",
            String::from_utf8_lossy(&err)
        );
        let (opened, _) = Trial::open(catalog.clone(), &bytes).unwrap();
        if opened.finish().assigns > 0 {
            tally.completed.push(label.clone());
        }
        let statement = String::from_utf8(out).unwrap();
        if tally.exported.len() % PAD_EVERY == 0 {
            if bytes.len() == 304 {
                tally.full += 1;
            } else {
                let mut open = bytes.clone();
                open.extend((0..304 - bytes.len()).map(|i| if i % 2 == 0 { 0xa5 } else { 0x5a }));
                assert_eq!(open.len(), 304);
                assert!(open[bytes.len()..].iter().all(|&b| b != 0));
                std::fs::write(
                    &paths[0],
                    write_appvar(&format!("MP{number:04X}"), &open).unwrap(),
                )
                .unwrap();
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let code = mcexport::run(args, &mut out, &mut err);
                let err = String::from_utf8_lossy(&err);
                assert_eq!(code, OK, "{name} {label}: padded to 304 bytes: {err}");
                assert_eq!(err, "", "{name} {label}: padded");
                assert_eq!(
                    String::from_utf8(out).unwrap(),
                    statement,
                    "{name} {label}: padded"
                );
                tally.padded += 1;
            }
        }
        statements.push((label.clone(), statement));
        tally.exported.push(label);
    }
    let spliced = splice_all(&text, &statements.iter().collect::<Vec<_>>());
    let checked = mm::parse(spliced.into_bytes()).unwrap();
    for (label, _) in &statements {
        let id = checked.find(label).unwrap();
        assert_eq!(Verifier::new(&checked).verify(id), Ok(()), "{name} {label}");
    }
    let _ = std::fs::remove_dir_all(&temp);
    let sample: Vec<&(String, String)> = statements
        .iter()
        .enumerate()
        .filter(|(i, (label, _))| i % SAMPLE_EVERY == 0 || tally.completed.contains(label))
        .map(|(_, statement)| statement)
        .collect();
    let sampled = splice_all(&text, &sample);
    tally.sampled = sample.len();
    tally.differing = differing(&text, &sampled);
    if let Some(out) = std::env::var_os("MC_EXPORT_SAMPLE") {
        let out = std::path::Path::new(&out);
        std::fs::create_dir_all(out).unwrap();
        std::fs::write(out.join(format!("{name}.mm")), sampled).unwrap();
        std::fs::write(
            out.join(format!("{name}.proofs")),
            format!("{}\n", tally.theorems),
        )
        .unwrap();
    }
    tally
}

/// The `$p` statements of a database as the library exports it, by label, with their whitespace
/// folded.
fn provables(text: &str) -> BTreeMap<&str, String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut found = BTreeMap::new();
    for (at, token) in tokens.iter().enumerate() {
        if *token == "$p" {
            let end = at + tokens[at..].iter().position(|t| *t == "$.").unwrap();
            found.insert(tokens[at - 1], tokens[at..=end].join(" "));
        }
    }
    found
}

/// How many `$p` statements of `written` are not the statements of `original`, with the same
/// labels in both.
fn differing(original: &str, written: &str) -> usize {
    let (before, after) = (provables(original), provables(written));
    assert!(before.keys().eq(after.keys()));
    before
        .iter()
        .filter(|(label, text)| after[*label] != **text)
        .count()
}

/// `text` with each statement written in the place of its theorem's proof.
fn splice_all(text: &str, statements: &[&(String, String)]) -> String {
    let mut spliced = text.to_string();
    for (label, statement) in statements {
        assert!(statement.starts_with(&format!("  {label} $p ")), "{label}");
        spliced = splice(&spliced, label, statement).unwrap();
    }
    spliced
}

fn labels(refused: &BTreeMap<u8, Vec<String>>, code: u8) -> Vec<&str> {
    refused
        .get(&code)
        .map(|all| all.iter().map(String::as_str).collect())
        .unwrap_or_default()
}

#[test]
#[ignore = "needs the built libraries; run through scripts/require-tests.sh"]
fn every_theorem_the_model_replays_is_exported_and_verified_or_refused_as_drive_predicts() {
    let started = Instant::now();
    let mut seen = [0usize; 6];
    for (name, theorems, exported, completed, caps, stuck, sampled, padded, full) in [
        ("prop", 756, 756, 2, 0, 0, 18, 16, 0),
        ("pred", 1127, 1127, 42, 0, 0, 62, 23, 0),
        ("ring", 3051, 3037, 477, 12, 2, 524, 61, 0),
    ] {
        let begun = Instant::now();
        let t = sweep(name);
        println!(
            "{name}: {} theorems, {} exported and verified ({} completed by the finish), {} caps, {} stuck, refused {:?}, {} sampled, {} padded, {} already full, command {:.1}s, sweep {:.1}s",
            t.theorems,
            t.exported.len(),
            t.completed.len(),
            t.caps.len(),
            t.stuck.len(),
            t.refused
                .iter()
                .map(|(c, l)| (*c, l.len()))
                .collect::<Vec<_>>(),
            t.sampled,
            t.padded,
            t.full,
            t.command,
            begun.elapsed().as_secs_f64()
        );
        assert_eq!(t.theorems, theorems, "{name}: theorems");
        assert_eq!(t.original, Vec::<String>::new(), "{name}: not accepted");
        assert_eq!(t.failed, Vec::<String>::new(), "{name}: drive failed");
        assert_eq!(t.search, Vec::<String>::new(), "{name}: finish cap");
        assert_eq!(t.unfinished, Vec::<String>::new(), "{name}: unfinished");
        assert_eq!(t.exported.len(), exported, "{name}: exported");
        assert_eq!(
            t.completed.len(),
            completed,
            "{name}: completed by the finish"
        );
        assert_eq!(t.caps.len(), caps, "{name}: caps");
        assert_eq!(t.stuck.len(), stuck, "{name}: stuck");
        assert_eq!(t.sampled, sampled, "{name}: sampled");
        assert_eq!(t.padded, padded, "{name}: padded to 304 bytes");
        assert_eq!(t.full, full, "{name}: already 96 steps");
        assert_eq!(
            t.padded + t.full,
            t.exported.len().div_ceil(PAD_EVERY),
            "{name}: every {PAD_EVERY}th"
        );
        assert_eq!(
            t.differing, sampled,
            "{name}: statements the sample changes"
        );
        for code in [FILE, USAGE, REJECTED] {
            assert_eq!(
                labels(&t.refused, code),
                Vec::<&str>::new(),
                "{name}: {code}"
            );
        }
        let predicted: Vec<&str> = t
            .caps
            .iter()
            .map(|(label, _)| label.as_str())
            .chain(t.stuck.iter().map(String::as_str))
            .collect();
        let mut refused = labels(&t.refused, PROOF);
        let mut predicted = predicted;
        refused.sort_unstable();
        predicted.sort_unstable();
        assert_eq!(refused, predicted, "{name}: refused as drive predicts");
        assert_eq!(
            t.exported.len() + refused.len(),
            theorems,
            "{name}: every theorem is exported or refused"
        );
        seen[0] += t.exported.len();
        seen[1] += t.completed.len();
        seen[2] += t.caps.len();
        seen[3] += t.stuck.len();
        seen[4] += labels(&t.refused, PROOF).len();
        seen[5] += t.sampled;
    }
    assert!(
        seen.iter().all(|&n| n > 0),
        "every category is present: {seen:?}"
    );
    if let Some(out) = std::env::var_os("MC_EXPORT_SAMPLE") {
        std::fs::write(
            std::path::Path::new(&out).join("libraries.list"),
            "prop\npred\nring\n",
        )
        .unwrap();
    }
    println!("sweep: {:.1}s", started.elapsed().as_secs_f64());
}
