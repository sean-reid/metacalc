use super::*;
use mcpack::library::{
    CANDIDATE_ORDER, CHILD_NONE, CHILD_VARIABLE, CandidateEntry, ENTRY_WIDTH, Library, ReadError,
    TREES, verify_sections,
};

/// Syntax axioms wn (0), wo (1, never the top of a conclusion), wi (2) and wtru (3), then the
/// assertions of the runs below. ax-mp and ax-bare conclude a bare variable.
const SOURCE: &str = "
$c ( ) -> \\/ -. T. wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wn $a wff -. ph $.
wo $a wff ( ph \\/ ps ) $.
wi $a wff ( ph -> ps ) $.
wtru $a wff T. $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${
  min $e |- ph $.
  maj $e |- ( ph -> ps ) $.
  ax-mp $a |- ps $.
$}
ax-2 $a |- ( ( ph -> ( ps -> ch ) ) -> ( ( ph -> ps ) -> ( ph -> ch ) ) ) $.
ax-3 $a |- ( ( -. ph -> -. ps ) -> ( ps -> ph ) ) $.
ax-5 $a |- ( -. ph -> ps ) $.
ax-or $a |- ( ( ph \\/ ps ) -> ( ps \\/ ph ) ) $.
ax-n1 $a |- -. ph $.
ax-n2 $a |- -. -. ph $.
ax-tru $a |- T. $.
ax-bare $a |- ph $.
th1 $p |- ( ph -> ( ps -> ph ) ) $= wph wps ax-1 $.
";

const LABELS: [&str; 15] = [
    "wn", "wo", "wi", "wtru", "ax-1", "ax-mp", "ax-2", "ax-3", "ax-5", "ax-or", "ax-n1", "ax-n2",
    "ax-tru", "ax-bare", "th1",
];
const WN: u8 = 0;
const WO: u8 = 1;
const WI: u8 = 2;
const V: u8 = CHILD_VARIABLE;
const N: u8 = CHILD_NONE;

/// The run of wn: the larger conclusion first. Then wi: sizes 6, 5, 3, then the tie of size 2 in
/// number order. Then wtru, then the bare conclusions in number order.
const ENTRIES: [(&str, u8, u8); 11] = [
    ("ax-n2", WN, N),
    ("ax-n1", V, N),
    ("ax-2", WI, WI),
    ("ax-3", WI, WI),
    ("ax-or", WO, WO),
    ("ax-1", V, WI),
    ("ax-5", WN, V),
    ("th1", V, WI),
    ("ax-tru", N, N),
    ("ax-mp", N, N),
    ("ax-bare", N, N),
];
const STARTS: [u16; 5] = [0, 2, 2, 8, 9];

fn candidates(bytes: &[u8]) -> library::CandidateOrder {
    decode(bytes)
        .unwrap()
        .sections
        .unwrap()
        .candidate_order
        .expect("a candidate order section")
}

fn packed(src: &str) -> Vec<u8> {
    let db = parse(src);
    pack(&db, &closure(&db)).unwrap()
}

fn numbers_of(labels: &[&str]) -> Vec<u16> {
    labels
        .iter()
        .map(|l| LABELS.iter().position(|x| x == l).unwrap() as u16)
        .collect()
}

fn section_bytes(bytes: &[u8]) -> Vec<u8> {
    let at = section(bytes, CANDIDATE_ORDER);
    bytes[at.offset..at.offset + at.length].to_vec()
}

/// The section as its fields, which a test edits and writes back whatever they say.
#[derive(Clone)]
struct Raw {
    count: u16,
    tops: u16,
    starts: Vec<u16>,
    entries: Vec<[u8; ENTRY_WIDTH]>,
    tail: usize,
}

fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn raw(bytes: &[u8]) -> Raw {
    let s = section_bytes(bytes);
    let (count, tops) = (word(&s, 0), word(&s, 2));
    let starts_end = 4 + 2 * (tops as usize + 1);
    Raw {
        count,
        tops,
        starts: (4..starts_end).step_by(2).map(|at| word(&s, at)).collect(),
        entries: s[starts_end..]
            .chunks(ENTRY_WIDTH)
            .map(|e| e.try_into().unwrap())
            .collect(),
        tail: 0,
    }
}

impl Raw {
    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(self.count.to_le_bytes());
        out.extend(self.tops.to_le_bytes());
        for s in &self.starts {
            out.extend(s.to_le_bytes());
        }
        for e in &self.entries {
            out.extend(e);
        }
        out.resize(out.len() + self.tail, 0);
        out
    }

    fn set_number(&mut self, at: usize, number: u16) {
        self.entries[at][..2].copy_from_slice(&number.to_le_bytes());
    }
}

/// `bytes` with the candidate order section replaced by `new` and the table's length for it by
/// `length`, everything after it moved to keep the file whole.
fn spliced(bytes: &[u8], new: &[u8], length: usize) -> Vec<u8> {
    let at = section(bytes, CANDIDATE_ORDER);
    let old_end = (at.offset + at.length).next_multiple_of(4);
    let mut out = bytes[..at.offset].to_vec();
    out.extend_from_slice(new);
    out.resize(out.len().next_multiple_of(4), 0);
    let shifted = out.len() as isize - old_end as isize;
    out.extend_from_slice(&bytes[old_end..]);
    let rows = out[out.len() - TRAILER_LEN] as usize;
    let first = out.len() - TRAILER_LEN - rows * ENTRY_LEN;
    for row in (first..out.len() - TRAILER_LEN).step_by(ENTRY_LEN) {
        let offset = u32::from_le_bytes(out[row + 1..row + 5].try_into().unwrap()) as usize;
        if out[row] == CANDIDATE_ORDER {
            out[row + 5..row + 9].copy_from_slice(&(length as u32).to_le_bytes());
        } else if offset > at.offset {
            let moved = (offset as isize + shifted) as u32;
            out[row + 1..row + 5].copy_from_slice(&moved.to_le_bytes());
        }
    }
    let total = out.len() as u32;
    out[8..12].copy_from_slice(&total.to_le_bytes());
    reseal(&mut out);
    out
}

fn edited(bytes: &[u8], change: impl FnOnce(&mut Raw)) -> Vec<u8> {
    let mut fields = raw(bytes);
    change(&mut fields);
    let new = fields.bytes();
    spliced(bytes, &new, new.len())
}

fn with_id(bytes: &[u8], from: u8, to: u8) -> Vec<u8> {
    let rows = bytes[bytes.len() - TRAILER_LEN] as usize;
    let first = bytes.len() - TRAILER_LEN - rows * ENTRY_LEN;
    let mut out = bytes.to_vec();
    let row = (first..bytes.len() - TRAILER_LEN)
        .step_by(ENTRY_LEN)
        .find(|&row| out[row] == from)
        .expect("the table has the row");
    out[row] = to;
    reseal(&mut out);
    out
}

/// The decoder refuses `bad`, and only because of the candidate order section: the same bytes
/// with the section's id changed to one no reader knows decode.
fn refused(what: &str, bytes: &[u8], bad: &[u8]) {
    assert_eq!(decode(bad).map(|_| ()), Err(ReadError), "{what}");
    assert!(
        decode(&with_id(bad, CANDIDATE_ORDER, 99)).is_ok(),
        "{what}: the damage is elsewhere"
    );
    assert!(decode(bytes).is_ok());
}

fn library_of(bytes: &[u8]) -> Library {
    decode(bytes).unwrap()
}

fn check_error(bytes: &[u8], change: impl FnOnce(&mut library::CandidateOrder)) -> String {
    let mut lib = library_of(bytes);
    change(
        lib.sections
            .as_mut()
            .unwrap()
            .candidate_order
            .as_mut()
            .unwrap(),
    );
    verify_sections(&lib).expect_err("the check refuses").0
}

fn fixture() -> Vec<u8> {
    packed(SOURCE)
}

#[test]
fn the_section_holds_the_runs_by_the_rule_with_the_child_roots() {
    let bytes = fixture();
    assert_eq!(
        library_of(&bytes)
            .assertions
            .iter()
            .map(|a| a.label.as_str())
            .collect::<Vec<_>>(),
        LABELS
    );
    assert_eq!(CANDIDATE_ORDER, 7);
    let want: Vec<CandidateEntry> = ENTRIES
        .iter()
        .map(|&(label, c1, c2)| CandidateEntry {
            number: numbers_of(&[label])[0],
            c1,
            c2,
        })
        .collect();
    let got = candidates(&bytes);
    assert_eq!(got.starts, STARTS);
    assert_eq!(got.entries, want);
    let mut written = vec![11, 0, 4, 0];
    for s in STARTS {
        written.extend(s.to_le_bytes());
    }
    for (label, c1, c2) in ENTRIES {
        written.extend(numbers_of(&[label])[0].to_le_bytes());
        written.extend([c1, c2]);
    }
    assert_eq!(written.len(), 6 + 2 * 4 + 4 * 11);
    assert_eq!(section_bytes(&bytes), written);
    assert_eq!(section(&bytes, CANDIDATE_ORDER).offset % 4, 0);
    library::check(&bytes).unwrap();
    assert_eq!(spliced(&bytes, &raw(&bytes).bytes(), written.len()), bytes);
}

#[test]
fn the_section_follows_the_label_order_and_a_library_without_trees_has_none() {
    let ids: Vec<u8> = decode(&fixture())
        .unwrap()
        .sections
        .unwrap()
        .table
        .iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(ids, [1, 2, 3, 4, 6, 7, 5]);
    let db =
        parse("$c |- hom $.\n$v ph $.\nwph $f hom ph $.\nax-1 $a |- ph $.\nax-2 $a |- ph $.\n");
    let everything: Vec<StmtId> = (0..db.stmts.len() as StmtId).collect();
    let sections = decode(&pack(&db, &everything).unwrap())
        .unwrap()
        .sections
        .unwrap();
    assert!(sections.trees.is_none(), "a database with no grammar");
    assert!(sections.candidate_order.is_none());
    assert!(sections.table.iter().all(|e| e.id != CANDIDATE_ORDER));
    let db = super::db();
    let kernel = pack_kernel(&db, &closure(&db)).unwrap();
    assert_eq!(decode(&kernel).unwrap().sections, None);
}

#[test]
fn a_child_index_from_127_up_is_7f_and_126_is_7e() {
    let mut src =
        String::from("$c wff |- <. , >. $.\n$v ph ps $.\nwph $f wff ph $.\nwps $f wff ps $.\n");
    for n in 0..130 {
        src += &format!("$c c{n} $.\nw{n} $a wff c{n} ph $.\n");
    }
    src += "wpair $a wff <. ph , ps >. $.\n";
    for n in 0..130 {
        src += &format!("ax-{n} $a |- c{n} ph $.\n");
    }
    src += "e126 $a |- c0 c126 ph $.\ne127 $a |- c0 c127 ph $.\ne128 $a |- c0 c128 ph $.\n";
    src += "p1 $a |- <. c127 ph , c5 ps >. $.\np2 $a |- <. ph , c128 ps >. $.\np3 $a |- <. c126 ph , ps >. $.\n";
    let bytes = packed(&src);
    let lib = library_of(&bytes);
    let at = |label: &str| {
        lib.assertions
            .iter()
            .position(|a| a.label == label)
            .unwrap() as u16
    };
    let trees = lib.sections.as_ref().unwrap().trees.as_ref().unwrap();
    assert_eq!(trees.syntax.len(), 131);
    assert_eq!(trees.syntax[127].assertion, 127);
    let got = candidates(&bytes);
    assert_eq!(got.starts.len(), 132);
    let entry = |label: &str, c1: u8, c2: u8| CandidateEntry {
        number: at(label),
        c1,
        c2,
    };
    let mut want = vec![
        entry("e126", 0x7E, N),
        entry("e127", 0x7F, N),
        entry("e128", 0x7F, N),
        entry("ax-0", V, N),
    ];
    for n in 1..130 {
        want.push(entry(&format!("ax-{n}"), V, N));
    }
    want.extend([
        entry("p1", 0x7F, 5),
        entry("p2", V, 0x7F),
        entry("p3", 0x7E, V),
    ]);
    assert_eq!(got.entries, want);
    let mut starts: Vec<u16> = vec![0, 4];
    starts.extend((0..128).map(|n| 5 + n as u16));
    starts.push(133);
    starts.push(136);
    assert_eq!(got.starts, starts);
    assert_eq!(section_bytes(&bytes).len(), 6 + 2 * 131 + 4 * 136);
    library::check(&bytes).unwrap();
}

fn bare_axioms(count: usize) -> Database {
    let mut src = String::from("$c |- wff $.\n$v ph $.\nwph $f wff ph $.\n");
    for n in 0..count {
        src += &format!("ax-{n} $a |- ph $.\n");
    }
    parse(&src)
}

#[test]
fn a_section_that_outgrows_the_tables_u16_length_does_not_pack() {
    let fits = bare_axioms(16_382);
    let bytes = pack(&fits, &closure(&fits)).unwrap();
    assert_eq!(section_bytes(&bytes).len(), 65_534);
    let over = bare_axioms(16_383);
    assert_eq!(
        pack(&over, &closure(&over)),
        Err(library::PackError::SectionTooLarge)
    );
}

#[test]
fn the_undamaged_section_decodes_and_each_damage_is_refused() {
    let bytes = fixture();
    let length = section_bytes(&bytes).len();
    assert_eq!(length, 58);
    assert!(decode(&edited(&bytes, |_| {})).is_ok());
    assert_eq!(edited(&bytes, |_| {}), bytes);
    library::check(&edited(&bytes, |_| {})).unwrap();
    let whole = raw(&bytes).bytes();
    for wrong in [0, 1, 2, 3, 4, 5, 6, 57, 59, 60] {
        refused("length", &bytes, &spliced(&bytes, &whole, wrong));
    }
}

#[test]
fn a_length_that_is_not_what_the_counts_say_is_refused() {
    let bytes = fixture();
    refused("four bytes more", &bytes, &edited(&bytes, |r| r.tail = 4));
    refused(
        "an entry fewer",
        &bytes,
        &edited(&bytes, |r| {
            r.entries.pop();
        }),
    );
}

#[test]
fn a_count_above_the_assertions_is_refused() {
    let bytes = fixture();
    assert_eq!(raw(&bytes).count, 11);
    assert_eq!(library_of(&bytes).assertions.len(), 15);
    assert!(
        decode(&edited(&bytes, |r| {
            r.entries.extend([[0; 4]; 4]);
            r.count = 15;
        }))
        .is_ok()
    );
    for extra in [5usize, 6] {
        let bad = edited(&bytes, |r| {
            r.entries.extend(vec![[0; 4]; extra]);
            r.count += extra as u16;
        });
        refused("count", &bytes, &bad);
    }
    let bad = edited(&bytes, |r| {
        r.entries.truncate(0);
        r.count = 0xFFFF;
    });
    refused("a count of 65535", &bytes, &bad);
}

#[test]
fn a_syntax_count_that_is_not_the_trees_is_refused() {
    let bytes = fixture();
    for tops in [3u16, 5] {
        let bad = edited(&bytes, |r| {
            r.tops = tops;
            r.starts = (0..=tops).map(|s| STARTS[(s as usize).min(4)]).collect();
        });
        refused("tops", &bytes, &bad);
    }
}

#[test]
fn a_start_that_falls_or_passes_the_count_is_refused() {
    let bytes = fixture();
    let cases: [(&str, usize, u16); 6] = [
        ("falls in the middle", 2, 1),
        ("falls to zero", 3, 0),
        ("the bare start falls", 4, 7),
        ("passes the count", 4, 12),
        ("the first passes the count", 0, 12),
        ("is 65535", 3, 0xFFFF),
    ];
    for (what, at, start) in cases {
        let bad = edited(&bytes, |r| r.starts[at] = start);
        refused(what, &bytes, &bad);
    }
    assert!(decode(&edited(&bytes, |r| r.starts[4] = 11)).is_ok());
    assert!(decode(&edited(&bytes, |r| r.starts[1] = 1)).is_ok());
}

#[test]
fn a_number_at_or_above_the_assertion_count_is_refused() {
    let bytes = fixture();
    for number in [15u16, 16, 255, 256, 0x8000, 0xFFFF] {
        let bad = edited(&bytes, |r| r.set_number(5, number));
        refused("number", &bytes, &bad);
    }
    assert!(decode(&edited(&bytes, |r| r.set_number(5, 14))).is_ok());
}

#[test]
fn the_section_without_a_trees_section_is_refused() {
    let bytes = fixture();
    let no_trees = with_id(&with_id(&bytes, TREES, 98), library::SHAPES, 97);
    assert!(decode(&no_trees).is_err());
    refused("no trees", &bytes, &no_trees);
    let none = decode(&with_id(&no_trees, CANDIDATE_ORDER, 99)).unwrap();
    assert!(none.sections.unwrap().trees.is_none());
}

#[test]
fn a_hostile_byte_anywhere_in_the_section_decodes_or_errors() {
    let bytes = fixture();
    let at = section(&bytes, CANDIDATE_ORDER);
    for byte in at.offset..at.offset + at.length {
        for flip in [0x01u8, 0x10, 0x80, 0xFF] {
            let mut hostile = bytes.clone();
            hostile[byte] ^= flip;
            reseal(&mut hostile);
            let _ = decode(&hostile);
            let _ = library::check(&hostile);
        }
    }
}

fn message(change: impl FnOnce(&mut library::CandidateOrder)) -> String {
    check_error(&fixture(), change)
}

fn entry_at(label: &str) -> usize {
    ENTRIES.iter().position(|e| e.0 == label).unwrap()
}

#[test]
fn the_check_accepts_what_the_packer_wrote() {
    let bytes = fixture();
    verify_sections(&library_of(&bytes)).unwrap();
    library::check(&bytes).unwrap();
}

#[test]
fn the_check_refuses_an_assertion_that_is_missing() {
    assert_eq!(
        message(|o| {
            o.entries.remove(entry_at("ax-bare"));
        }),
        "ax-bare is missing from the candidate order"
    );
}

#[test]
fn the_check_refuses_an_assertion_listed_twice() {
    assert_eq!(
        message(|o| {
            let again = o.entries[entry_at("ax-5")];
            o.entries.insert(entry_at("ax-5") + 1, again);
            for s in &mut o.starts[3..] {
                *s += 1;
            }
        }),
        "ax-5 is listed twice in the candidate order"
    );
}

#[test]
fn the_check_refuses_an_entry_that_is_not_provable_or_has_no_conclusion_tree() {
    for (at, label) in [(0usize, "wn"), (3, "wtru")] {
        assert_eq!(
            message(|o| o.entries[entry_at("ax-or")].number = at as u16),
            format!(
                "{label} is listed in the candidate order but is not provable or has no conclusion tree"
            )
        );
    }
}

#[test]
fn the_check_refuses_an_entry_in_a_run_that_is_not_its_roots() {
    assert_eq!(
        message(|o| o.entries.swap(entry_at("ax-n1"), entry_at("ax-tru"))),
        "ax-tru is in a run that is not its conclusion's root"
    );
    assert_eq!(
        message(|o| o.entries.swap(entry_at("ax-or"), entry_at("ax-n2"))),
        "ax-or is in a run that is not its conclusion's root"
    );
}

#[test]
fn the_check_refuses_sizes_that_rise_inside_a_run() {
    assert_eq!(
        message(|o| o.entries.swap(entry_at("ax-2"), entry_at("ax-3"))),
        "ax-2 comes after ax-3 in the candidate order but has a larger conclusion"
    );
    assert_eq!(
        message(|o| o.entries.swap(entry_at("ax-n2"), entry_at("ax-n1"))),
        "ax-n2 comes after ax-n1 in the candidate order but has a larger conclusion"
    );
}

#[test]
fn the_check_refuses_a_tie_whose_numbers_fall() {
    assert_eq!(
        message(|o| o.entries.swap(entry_at("ax-1"), entry_at("ax-5"))),
        "ax-5 and ax-1 have conclusions of one size but their numbers fall"
    );
    assert_eq!(
        message(|o| o.entries.swap(entry_at("ax-mp"), entry_at("ax-bare"))),
        "ax-bare and ax-mp have conclusions of one size but their numbers fall"
    );
}

#[test]
fn the_check_refuses_a_bare_conclusion_inside_a_run() {
    assert_eq!(
        message(|o| o.starts[4] = 10),
        "ax-mp, whose conclusion is a bare variable, is inside the run of a syntax axiom"
    );
}

#[test]
fn the_check_refuses_a_headed_conclusion_in_the_bare_run() {
    assert_eq!(
        message(|o| o.starts[4] = 8),
        "ax-tru, whose conclusion has a syntax axiom at its root, is in the bare run"
    );
}

#[test]
fn the_check_refuses_a_wrong_c1_and_a_wrong_c2() {
    assert_eq!(
        message(|o| o.entries[entry_at("ax-3")].c1 = V),
        "ax-3: the child roots 80 02 are not the 02 02 its tree has"
    );
    assert_eq!(
        message(|o| o.entries[entry_at("ax-3")].c2 = WN),
        "ax-3: the child roots 02 00 are not the 02 02 its tree has"
    );
    assert_eq!(
        message(|o| o.entries[entry_at("ax-1")].c2 = o.entries[entry_at("ax-1")].c1),
        "ax-1: the child roots 80 80 are not the 80 02 its tree has"
    );
    assert_eq!(
        message(|o| o.entries[entry_at("ax-tru")].c1 = 0),
        "ax-tru: the child roots 00 FF are not the FF FF its tree has"
    );
}

#[test]
fn the_check_refuses_a_run_table_that_does_not_fit() {
    assert_eq!(
        message(|o| {
            o.starts.pop();
        }),
        "the run table does not fit the syntax table and the entries"
    );
    assert_eq!(
        message(|o| o.starts[4] = 12),
        "the run table does not fit the syntax table and the entries"
    );
    assert_eq!(message(|o| o.starts[1] = 3), "the run table falls");
    assert_eq!(
        message(|o| o.starts[0] = 1),
        "the first run does not start at the first entry"
    );
}
