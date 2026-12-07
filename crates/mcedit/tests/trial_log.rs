mod support;

use mcedit::{Act, Clash, Counts, Error, GoalId, GoalState, Saved, Step, Trial};
use support::{LIBRARY, catalog, id, snapshot, start};

const SRC: &str = "
$c ( ) -> wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
ax-1 $a |- ( ph -> ( ps -> ph ) ) $.
${
  min $e |- ph $.
  maj $e |- ( ph -> ps ) $.
  ax-mp $a |- ps $.
$}
${
  a1i.1 $e |- ph $.
  a1i $p |- ( ps -> ph ) $= wph wps wph wi a1i.1 wph wps ax-1 ax-mp $.
$}
";

/// The proof of a1i as three groups of one step: ax-mp on goal 0, ax-1 on goal 2, a1i.1 on goal 1,
/// with FFh for the goal on screen, as a proof saved before the finished mark was.
const BYTES: [u8; 25] = [
    0x4d, 0x43, 0x54, 0x50, 0x01, 0x0d, 0x0c, 0x0b, 0x0a, 0x03, 0x00, 0xff, 0x03, 0x00, 0x2e, 0x04,
    0x80, 0x02, 0x00, 0x82, 0x01, 0x00, 0x81, 0x00, 0x40,
];

fn proved<'a>(cat: &std::rc::Rc<mcedit::Catalog<'a>>) -> Trial<'a> {
    let mut t = start(cat, "a1i");
    t.apply(0, id(cat, "ax-mp")).unwrap();
    t.apply(2, id(cat, "ax-1")).unwrap();
    t.close(1, id(cat, "a1i.1")).unwrap();
    t
}

fn counts(goals: usize, unknowns: usize, heap: usize) -> Counts {
    Counts {
        goals,
        unknowns,
        heap,
        conditions: 0,
    }
}

#[test]
fn the_log_is_written_byte_for_byte() {
    let cat = catalog(SRC);
    let t = proved(&cat);
    let mut finished = BYTES;
    finished[11] = 0xfe;
    finished[14..16].copy_from_slice(&0x042du16.to_le_bytes());
    assert_eq!(t.save(None), finished);
    assert_eq!(LIBRARY.to_le_bytes(), [0x0d, 0x0c, 0x0b, 0x0a]);
    let mut on_screen = BYTES;
    on_screen[11] = 1;
    on_screen[14..16].copy_from_slice(&(0x042e - 0xff + 1u16).to_le_bytes());
    assert_eq!(t.save(Some(1)), on_screen);
}

#[test]
fn only_a_finished_proof_saves_the_finished_mark() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "a1i");
    assert_eq!(t.save(None)[11], 0xff);
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    t.apply(2, id(&cat, "ax-1")).unwrap();
    assert!(!t.finished());
    assert_eq!(t.save(None)[11], 0xff);
    assert_eq!(t.save(Some(1))[11], 1);
    t.close(1, id(&cat, "a1i.1")).unwrap();
    assert!(t.finished());
    assert_eq!(t.save(None)[11], 0xfe);
    assert_eq!(Trial::saved_finished(&t.save(None)), Some(true));
    assert_eq!(t.undo(), Ok(1));
    assert_eq!(t.save(None)[11], 0xff);
}

#[test]
fn bytes_saved_with_ff_from_a_finished_proof_save_back_as_fe() {
    assert_eq!(BYTES[11], 0xff);
    let (opened, screen) = open(&BYTES).unwrap();
    assert!(opened.finished());
    assert_eq!(screen, None);
    let back = opened.save(screen);
    assert_eq!(back[11], 0xfe);
    assert_eq!(back[..11], BYTES[..11]);
    assert_eq!(back[12..14], BYTES[12..14]);
    assert_eq!(back[16..], BYTES[16..]);
    let (again, screen) = open(&back).unwrap();
    assert_eq!(screen, None);
    assert_eq!(snapshot(&again), snapshot(&opened));
}

#[test]
fn fe_on_a_log_with_goals_open_opens_as_that_log_with_no_goal_on_screen() {
    let cat = catalog(SRC);
    let mut part = BYTES[..22].to_vec();
    part[12] = 2;
    part[11] = 0xfe;
    resum(&mut part);
    let (opened, screen) = open(&part).unwrap();
    assert_eq!(screen, None);
    assert!(!opened.finished());
    let mut direct = start(&cat, "a1i");
    direct.apply(0, id(&cat, "ax-mp")).unwrap();
    direct.apply(2, id(&cat, "ax-1")).unwrap();
    assert_eq!(snapshot(&opened), snapshot(&direct));
    assert_eq!(opened.save(None)[11], 0xff);
}

#[test]
fn the_finished_mark_is_read_from_the_header_alone() {
    let mark = |byte: u8, len: usize| {
        let mut bytes = BYTES.to_vec();
        bytes[11] = byte;
        bytes.truncate(len);
        Trial::saved_finished(&bytes)
    };
    assert_eq!(mark(0xfe, 25), Some(true));
    assert_eq!(mark(0xfe, 16), Some(true));
    assert_eq!(mark(0xfe, 15), None);
    assert_eq!(mark(0xfe, 0), None);
    for byte in [0xff, 0x00, 0x5f, 0x60, 0xfd] {
        assert_eq!(mark(byte, 25), Some(false), "{byte:#x}");
    }
}

#[test]
fn the_heap_count_matches_the_values_worked_by_hand() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "a1i");
    // goal ( ps -> ph ) 3 nodes, hypothesis ph 1 node
    assert_eq!(t.counts(), counts(1, 0, 4));
    // ax-mp: conclusion ps 2, hypotheses ph 2 and ( ph -> ps ) 1 + 2 + 2; two goals, two unknowns
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    assert_eq!(t.counts(), counts(3, 2, 13));
    // ax-1: ( ph -> ( ps -> ph ) ) is 1 + 2 + (1 + 2 + 2); no goals, two unknowns
    t.apply(2, id(&cat, "ax-1")).unwrap();
    assert_eq!(t.counts(), counts(3, 4, 21));
    t.close(1, id(&cat, "a1i.1")).unwrap();
    assert_eq!(t.counts(), counts(3, 4, 21));
    assert_eq!(t.session().goal_count(), 3);
    assert_eq!(t.session().store().meta_count(), 4);
    assert!(t.finished());
}

fn open(bytes: &[u8]) -> Result<(Trial<'static>, Option<GoalId>), Error> {
    Trial::open(catalog(SRC), bytes)
}

fn refused(bytes: &[u8]) -> Saved {
    match open(bytes) {
        Err(Error::Saved(why)) => why,
        Err(other) => panic!("another error: {other:?}"),
        Ok(_) => panic!("the bytes opened"),
    }
}

fn resum(bytes: &mut [u8]) {
    let sum: u32 = bytes[..14]
        .iter()
        .chain(&bytes[16..])
        .map(|&b| u32::from(b))
        .sum();
    bytes[14..16].copy_from_slice(&(sum as u16).to_le_bytes());
}

#[test]
fn saved_bytes_open_to_the_session_the_direct_path_gave() {
    let cat = catalog(SRC);
    let direct = proved(&cat);
    let (opened, screen) = open(&BYTES).unwrap();
    assert_eq!(screen, None);
    assert_eq!(snapshot(&opened), snapshot(&direct));
    assert_eq!(opened.log(), direct.log());
    assert_eq!(opened.counts(), counts(3, 4, 21));
    let goals = ["|- ( ps -> ph )", "|- ph", "|- ( ph -> ( ps -> ph ) )"];
    for (g, text) in goals.iter().enumerate() {
        assert_eq!(
            opened.session().show_goal(g as GoalId).as_deref(),
            Some(*text)
        );
    }
    assert!(matches!(
        opened.session().goal(1).unwrap().state,
        GoalState::Closed { .. }
    ));
    assert!(opened.finished());
}

#[test]
fn the_long_form_is_cut_by_saved_steps_and_refused_by_open() {
    let mut long = BYTES.to_vec();
    long.resize(304, 0xa5);
    assert_eq!(long.len(), 304);
    assert_eq!(Trial::saved_steps(&long), &BYTES[..]);
    assert_eq!(refused(&long), Saved::Length);
    assert!(Trial::open(catalog(SRC), Trial::saved_steps(&long)).is_ok());
}

#[test]
fn every_truncation_is_refused() {
    for len in 0..BYTES.len() {
        assert_eq!(refused(&BYTES[..len]), Saved::Length, "{len}");
    }
    let mut longer = BYTES.to_vec();
    longer.push(0);
    assert_eq!(refused(&longer), Saved::Length);
}

#[test]
fn every_changed_byte_is_refused_and_the_sum_catches_a_valid_other_log() {
    let mut valid_other = Vec::new();
    for at in 0..BYTES.len() {
        for flip in [0x01u8, 0x02, 0x10, 0x80, 0xff] {
            let mut bytes = BYTES;
            bytes[at] ^= flip;
            assert!(open(&bytes).is_err(), "byte {at} ^ {flip:#x}");
            if at == 14 || at == 15 {
                continue;
            }
            resum(&mut bytes);
            if open(&bytes).is_ok() {
                valid_other.push((at, flip));
                let mut unsummed = BYTES;
                unsummed[at] ^= flip;
                assert_eq!(refused(&unsummed), Saved::Sum, "byte {at} ^ {flip:#x}");
            }
        }
    }
    // the screen's goal byte takes any value, and the group mark of a later step is not
    // checked, so those two are valid other logs
    let screen = [0x01u8, 0x02, 0x10, 0x80, 0xff].map(|flip| (11, flip));
    assert_eq!(valid_other[..5], screen);
    assert_eq!(valid_other[5..], [(19, 0x80), (22, 0x80)]);
}

#[test]
fn each_refusal_has_its_own_case() {
    let mut bytes = BYTES;
    bytes[0] = b'X';
    assert_eq!(refused(&bytes), Saved::Magic);
    let mut bytes = BYTES;
    bytes[4] = 2;
    assert_eq!(refused(&bytes), Saved::Version);
    let mut bytes = BYTES;
    bytes[5] ^= 1;
    assert_eq!(refused(&bytes), Saved::Library);
    let mut bytes = BYTES;
    bytes[12] = 2;
    resum(&mut bytes);
    assert_eq!(refused(&bytes), Saved::Length);
    let mut bytes = BYTES;
    bytes[16] ^= 0x01;
    assert_eq!(refused(&bytes), Saved::Sum);
    let mut bytes = BYTES;
    bytes[9] = 1;
    resum(&mut bytes);
    assert_eq!(refused(&bytes), Saved::Theorem);
    bytes[9] = 200;
    resum(&mut bytes);
    assert_eq!(refused(&bytes), Saved::Theorem);
    for tag in [0x80, 0xc0] {
        let mut bytes = BYTES;
        bytes[24] = tag;
        resum(&mut bytes);
        assert_eq!(refused(&bytes), Saved::Tag(2), "tag byte {tag:#x}");
    }
    let mut bytes = BYTES;
    bytes[16] &= 0x7f;
    resum(&mut bytes);
    assert_eq!(refused(&bytes), Saved::GroupMark);
    // ax-1 on the theorem's own goal does not unify
    let mut bytes = BYTES;
    bytes[17] = 1;
    resum(&mut bytes);
    assert_eq!(
        refused(&bytes),
        Saved::Replay(0, Box::new(Error::Unify(Clash::Constructor)))
    );
    // a hypothesis index the theorem does not have
    let mut bytes = BYTES;
    bytes[23] = 1;
    resum(&mut bytes);
    assert_eq!(
        refused(&bytes),
        Saved::Replay(2, Box::new(Error::NotAHypothesis))
    );
}

#[test]
fn a_goal_on_screen_that_is_not_open_is_not_an_error() {
    for (screen, shown) in [
        (0u8, Some(0)),
        (1, Some(1)),
        (0x7f, Some(0x7f)),
        (0xff, None),
    ] {
        let mut bytes = BYTES;
        bytes[11] = screen;
        resum(&mut bytes);
        let (trial, on_screen) = open(&bytes).unwrap();
        assert_eq!(on_screen, shown);
        assert!(trial.finished());
    }
}

#[test]
fn undo_after_n_groups_equals_a_fresh_session_with_the_first_groups_replayed() {
    let cat = catalog(SRC);
    let groups: [&[Step]; 2] = [
        &[
            Step {
                goal: 0,
                act: Act::Apply(id(&cat, "ax-mp")),
            },
            Step {
                goal: 2,
                act: Act::Apply(id(&cat, "ax-1")),
            },
        ],
        &[Step {
            goal: 1,
            act: Act::Close(id(&cat, "a1i.1")),
        }],
    ];
    let mut t = start(&cat, "a1i");
    for g in groups {
        t.group(g).unwrap();
    }
    assert_eq!(t.log().iter().filter(|l| l.first).count(), 2);
    assert_eq!(t.log().len(), 3);
    let mut starts = Vec::new();
    for n in (0..2).rev() {
        starts.push(t.undo().unwrap());
        let mut fresh = start(&cat, "a1i");
        for g in &groups[..n] {
            fresh.group(g).unwrap();
        }
        assert_eq!(
            snapshot(&t),
            snapshot(&fresh),
            "after undoing to {n} groups"
        );
    }
    assert_eq!(starts, [1, 0]);
    assert_eq!(t.log().len(), 0);
    assert_eq!(t.undo(), Err(Error::NothingToUndo));
    assert_eq!(snapshot(&t), snapshot(&start(&cat, "a1i")));
}

#[test]
fn a_refused_group_leaves_the_log_as_it_was() {
    let cat = catalog(SRC);
    let mut t = start(&cat, "a1i");
    t.apply(0, id(&cat, "ax-mp")).unwrap();
    let before = snapshot(&t);
    let group = [
        Step {
            goal: 2,
            act: Act::Apply(id(&cat, "ax-1")),
        },
        Step {
            goal: 2,
            act: Act::Apply(id(&cat, "ax-1")),
        },
    ];
    assert_eq!(t.group(&group), Err(Error::GoalNotOpen));
    assert_eq!(snapshot(&t), before);
    assert_eq!(t.log().len(), 1);
}

#[test]
fn export_from_opened_bytes_writes_what_the_direct_session_writes() {
    let cat = catalog(SRC);
    let (opened, _) = open(&BYTES).unwrap();
    let from_bytes = opened.export().unwrap();
    let mut direct = mcedit::Session::start_in(cat.clone(), id(&cat, "a1i")).unwrap();
    direct.apply(0, id(&cat, "ax-mp")).unwrap();
    direct.apply(2, id(&cat, "ax-1")).unwrap();
    direct.close(1, id(&cat, "a1i.1")).unwrap();
    let written = direct.export().unwrap();
    assert_eq!(from_bytes.text(cat.db), written.text(cat.db));
    assert!(
        from_bytes
            .text(cat.db)
            .contains("a1i $p |- ( ps -> ph ) $=")
    );
    assert_eq!(
        mcedit::oracle::verify_spliced(SRC, cat.db, &from_bytes),
        Ok(())
    );
}

/// The proof of a1i as two groups: ax-mp on goal 0, then ax-1 on goal 2 and a1i.1 on goal 1
/// together. The second step of the group has no 80h mark; the goal on screen is FEh, as a
/// finished proof saves it, and the sum is 03ADh.
const GROUPED: [u8; 25] = [
    0x4d, 0x43, 0x54, 0x50, 0x01, 0x0d, 0x0c, 0x0b, 0x0a, 0x03, 0x00, 0xfe, 0x03, 0x00, 0xad, 0x03,
    0x80, 0x02, 0x00, 0x82, 0x01, 0x00, 0x01, 0x00, 0x40,
];

#[test]
fn a_group_of_two_steps_opens_to_the_state_the_direct_path_gave_and_one_undo_takes_it_back() {
    let cat = catalog(SRC);
    let sum: u16 = GROUPED[..14]
        .iter()
        .chain(&GROUPED[16..])
        .map(|&b| u16::from(b))
        .sum();
    assert_eq!(sum, 0x03ad);
    let mut direct = start(&cat, "a1i");
    direct.apply(0, id(&cat, "ax-mp")).unwrap();
    let after_first = snapshot(&direct);
    direct
        .group(&[
            Step {
                goal: 2,
                act: Act::Apply(id(&cat, "ax-1")),
            },
            Step {
                goal: 1,
                act: Act::Close(id(&cat, "a1i.1")),
            },
        ])
        .unwrap();
    assert_eq!(direct.save(None), GROUPED);

    let (mut opened, _) = open(&GROUPED).unwrap();
    assert_eq!(snapshot(&opened), snapshot(&direct));
    assert_eq!(
        opened.log().iter().map(|l| l.first).collect::<Vec<_>>(),
        [true, true, false]
    );
    assert!(opened.finished());
    assert_eq!(opened.undo(), Ok(2));
    assert_eq!(opened.log().len(), 1);
    assert_eq!(snapshot(&opened), after_first);
    assert!(!opened.finished());
    assert_eq!(opened.undo(), Ok(0));
    assert_eq!(snapshot(&opened), snapshot(&start(&cat, "a1i")));
}

#[test]
fn the_saved_library_is_read_from_the_header_alone() {
    assert_eq!(Trial::saved_library(&BYTES), Some(LIBRARY));
    assert_eq!(Trial::saved_library(&BYTES[..16]), Some(LIBRARY));
    assert_eq!(Trial::saved_library(&BYTES[..15]), None);
    assert_eq!(Trial::saved_library(&[]), None);
    let mut other = BYTES;
    other[5..9].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    assert_eq!(Trial::saved_library(&other), Some(0x1234_5678));
    assert_eq!(
        refused(&other),
        Saved::Library,
        "the reader refuses what the accessor reports"
    );
}

#[test]
fn every_refusal_a_replay_can_give_reads_as_a_sentence() {
    let all = [
        Error::NotATheorem,
        Error::Syntax(mcpack::mm::SyntaxError::NoParse),
        Error::NoSuchGoal,
        Error::GoalNotOpen,
        Error::NotAnAssertion,
        Error::Forward,
        Error::NotAHypothesis,
        Error::Unify(Clash::Constructor),
        Error::Unify(Clash::Occurs),
        Error::Unify(Clash::Typecode),
        Error::Unify(Clash::Unknown),
        Error::Unify(Clash::Limit),
        Error::NoSuchMeta,
        Error::AlreadyBound,
        Error::NotAVariable,
        Error::NotSyntax,
        Error::NothingToUndo,
        Error::TooLarge,
        Error::Cap(mcedit::Cap::Goals),
        Error::Cap(mcedit::Cap::Unknowns),
        Error::Cap(mcedit::Cap::Heap),
        Error::Cap(mcedit::Cap::Conditions),
        Error::Search,
        Error::Distinct(Vec::new()),
        Error::BareUnknown,
        Error::Barred,
        Error::Saved(Saved::Length),
        Error::Corrupt,
    ];
    let mut seen = std::collections::BTreeSet::new();
    for e in &all {
        let text = e.to_string();
        assert!(text.contains(' '), "{e:?}: {text}");
        assert_ne!(text, format!("{e:?}"));
        seen.insert(text);
    }
    assert_eq!(seen.len(), all.len(), "each has its own sentence");
    assert_eq!(
        Error::Unify(Clash::Occurs).to_string(),
        "it does not fit the goal: an unknown would have to contain itself"
    );
    assert_eq!(
        Error::Cap(mcedit::Cap::Heap).to_string(),
        "the proof is too large for the calculator: more than 1400 bytes of terms"
    );
}

#[test]
fn a_cut_drops_the_whole_last_group_and_says_where_it_began() {
    let cut = Trial::saved_cut(&GROUPED).unwrap();
    assert_eq!((cut.goal, cut.close), (2, true));
    assert_eq!(cut.bytes.len(), 19);
    assert_eq!(cut.bytes[11], 0xff);
    assert_eq!(cut.bytes[12..14], [1, 0]);
    assert_eq!(cut.bytes[16..], GROUPED[16..19]);
    let (opened, _) = open(&cut.bytes).unwrap();
    let mut direct = start(&catalog(SRC), "a1i");
    direct.apply(0, id(&catalog(SRC), "ax-mp")).unwrap();
    assert_eq!(opened.log(), direct.log());
    let one = Trial::saved_cut(&cut.bytes).unwrap();
    assert_eq!((one.bytes.len(), one.goal, one.close), (16, 0, false));
}
