use crate::mirror::Mirror;
use crate::rig::*;
use crate::support::*;
use mcedit::Catalog;
use mcpack::mm::Grammar;

pub const SRC: &str = "
$c ( ) -> -. wff |- A. setvar ~ Q R QQ $.
$v ph ps ch th x y z w q $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wth $f wff th $.
vx $f setvar x $.
vy $f setvar y $.
vz $f setvar z $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
wal $a wff A. x ph $.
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
${
  $d x ph $.
  ax-5 $a |- ( ph -> A. x ph ) $.
$}
${
  t1.1 $e |- ph $.
  t1.2 $e |- ( ph -> ps ) $.
  t1 $p |- ps $= wph wps t1.1 t1.2 ax-mp $.
$}
ax-k $a |- ( ph -> ( ps -> ps ) ) $.
${
  bk.1 $e |- ph $.
  bk $p |- ( ps -> ps ) $= wph wps wps wi bk.1 wph wps ax-k ax-mp $.
$}
";

#[test]
fn a_start_puts_the_hypotheses_then_the_conclusion_on_the_heap_and_opens_goal_zero() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog.clone(), &library);
    let mut seen = 0;
    for base in [WS_BELOW, WS_ACROSS, WS_ABOVE] {
        for label in ["a1i", "t1"] {
            let mut eg = Eg::new(&library, base);
            let junk = vec![0x5A; k("EG_SIZE")];
            eg.rig.poke(base, &junk);
            assert_eq!(eg.start(mirror.number(label)), OK, "{label} at {base:04X}");
            let parsed = catalog.parsed(db.find(label).unwrap()).unwrap();
            let mut expected = Vec::new();
            let mut offsets = Vec::new();
            let at = |expected: &Vec<u8>| k("EG_HEAP") + expected.len();
            for hyp in &parsed.hyps {
                offsets.push(at(&expected));
                mirror.encode(hyp, &mut expected);
            }
            let goal = at(&expected);
            mirror.encode(&parsed.conclusion, &mut expected);
            let top = eg.word(k("V_HEAP"));
            assert_eq!(usize::from(top), k("EG_HEAP") + expected.len());
            assert_eq!(eg.bytes(k("EG_HEAP"), expected.len()), expected);
            for (i, off) in offsets.iter().enumerate() {
                assert_eq!(usize::from(eg.word(k("EG_HYPS") + 2 * i)), *off);
            }
            assert_eq!(eg.var("V_NHYP") as usize, parsed.hyps.len());
            assert_eq!(usize::from(eg.word(k("EG_GOALS"))), goal);
            assert_eq!(eg.bytes(k("EG_GOALS") + 2, 5), [0, 0, 0, 0xFF, 0xFF]);
            assert_eq!(eg.var("V_NGOAL"), 1);
            assert_eq!(eg.var("V_NOPEN"), 1);
            assert_eq!(eg.var("V_STATE"), 0xA5);
            seen += expected.len();
        }
    }
    assert!(seen > 0);
}

/// eg_resolve of a goal's term with room for its length, one less and none, and of offsets that
/// are not terms of the heap.
#[test]
fn eg_resolve_writes_what_fits_and_refuses_an_offset_outside_the_heap() {
    let db = parse(SRC);
    let library = pack_all(&db);
    let grammar = Grammar::new(&db, &[("|-", "wff")]).unwrap();
    let catalog = Catalog::new(&db, &grammar, 0);
    let mirror = Mirror::new(&db, catalog, &library);
    let mut eg = Eg::new(&library, WS_BELOW);
    assert_eq!(eg.start(mirror.number("a1i")), OK);
    let goal = usize::from(eg.word(k("EG_GOALS")));
    let top = usize::from(eg.word(k("V_HEAP")));
    let (status, term) = eg.resolve(goal, TERM_MAX);
    assert_eq!(status, OK);
    let len = term.len();
    assert_eq!(len, 3, "( ps -> ph )");
    for room in [len as u16, len as u16 + 1] {
        eg.rig.poke(TERM_AT, &[0x77; 16]);
        assert_eq!(eg.resolve(goal, room), (OK, term.clone()), "room {room}");
        assert_eq!(
            eg.rig.peek(TERM_AT + len as u16, 4),
            [0x77; 4],
            "past the term"
        );
    }
    for room in [len as u16 - 1, 1, 0] {
        eg.rig.poke(TERM_AT, &[0x77; 16]);
        assert_eq!(eg.resolve(goal, room).0, TOO_LARGE, "room {room}");
        let written = usize::from(room).min(len);
        assert_eq!(
            eg.rig.peek(TERM_AT + written as u16, 4),
            [0x77; 4],
            "room {room}"
        );
    }
    for (offset, what) in [
        (0, "offset 0"),
        (top, "the heap top"),
        (top + 40, "past the heap"),
    ] {
        assert_eq!(eg.resolve(offset, TERM_MAX).0, NO_TERM, "{what}");
    }
}
