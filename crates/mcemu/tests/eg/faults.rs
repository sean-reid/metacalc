//! A library damaged after it was packed: each read site of the engine refuses the fault with the
//! status its header names, writes nothing outside the workspace, and leaves a live session as it
//! was (an apply) or gone (a start).

use crate::mirror::Mirror;
use crate::rig::*;
use crate::state::State;
use crate::support::*;
use mcedit::Catalog;
use mcpack::library::crc32;
use mcpack::mm::{Database, Grammar};

const SRC: &str = "
$c ( ) -> -. wff |- $.
$v ph ps ch $.
wph $f wff ph $.
wps $f wff ps $.
wch $f wff ch $.
wi $a wff ( ph -> ps ) $.
wn $a wff -. ph $.
a1 $a |- -. ( ph -> ps ) $.
${ $d ph ps $. d1.1 $e |- ( ph -> ps ) $. d1 $a |- ( ph -> ps ) $. $}
${ $d ph ps $. d2 $a |- ( ph -> ps ) $. $}
n1 $a |- -. ph $.
t $p |- -. ( ph -> ps ) $= wph wps a1 $.
tn $p |- -. ph $= wph n1 $.
${ $d ph ps $. tp $p |- ( ph -> ps ) $= wph wps d2 $. $}
az $a |- ph $.
tz $p |- ph $= wph az $.
";

fn le16(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn le32(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) as usize
}

/// Where the trees section starts, from the section table before the trailer.
fn trees(b: &[u8]) -> usize {
    let n = usize::from(b[b.len() - 6]);
    let table = b.len() - 6 - 9 * n;
    let row = (0..n)
        .map(|i| table + 9 * i)
        .find(|&r| b[r] == 3)
        .expect("a trees section");
    le32(b, row + 1)
}

/// The row of assertion `n` in the trees section: the file offset of its first tree.
fn row(b: &[u8], n: usize) -> usize {
    trees(b) + 2 + 3 * le16(b, trees(b)) + 4 * n
}

/// Where the first tree of assertion `n` begins (its length byte).
fn tree(b: &[u8], n: usize) -> usize {
    le32(b, row(b, n))
}

/// The arity byte of syntax axiom `i` in the trees section.
fn arity_at(b: &[u8], i: usize) -> usize {
    trees(b) + 2 + 3 * i + 2
}

/// The disjoint pairs of assertion `n`: where the count is, and the pairs after it.
fn pairs(b: &[u8], n: usize) -> usize {
    let mut at = le32(b, le32(b, 16) + 4 * n);
    at += 2 + usize::from(b[at + 1]);
    let floats = b[at];
    at += 1;
    for _ in 0..floats {
        at += if b[at] == 0 {
            2
        } else {
            2 + usize::from(b[at + 1])
        };
    }
    at
}

fn reseal(b: &mut [u8]) {
    let len = b.len() as u32;
    b[8..12].copy_from_slice(&len.to_le_bytes());
    let crc = crc32(&b[8..]);
    b[4..8].copy_from_slice(&crc.to_le_bytes());
}

fn edited(good: &[u8], change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut b = good.to_vec();
    change(&mut b);
    reseal(&mut b);
    assert_ne!(b, good, "the library is damaged");
    b
}

struct Fx {
    db: Database,
    good: Vec<u8>,
}

impl Fx {
    fn new(extra: &str) -> Fx {
        let db = parse(&format!("{SRC}{extra}"));
        let good = pack_all(&db);
        Fx { db, good }
    }

    fn number(&self, label: &str) -> usize {
        let grammar = Grammar::new(&self.db, &[("|-", "wff")]).unwrap();
        let catalog = Catalog::new(&self.db, &grammar, crc(&self.good));
        Mirror::new(&self.db, catalog.clone(), &self.good).number(label)
    }

    /// A live session on `theorem` over the good library, then the damaged one loaded.
    fn live(&self, theorem: &str, bad: &[u8], base: u16, ei: bool) -> Eg {
        let mut eg = Eg::new(&self.good, base);
        eg.rig.ei = ei;
        assert_eq!(eg.start(self.number(theorem)), OK);
        eg.rig.load(bad);
        eg
    }

    /// An apply of `assertion` on goal `goal` over `bad` after a session on `theorem`: the status,
    /// with the session and every byte outside the workspace as they were.
    fn apply_refused(
        &self,
        theorem: &str,
        goal: u8,
        assertion: &str,
        bad: &[u8],
        what: &str,
    ) -> u8 {
        let mut eg = self.live(theorem, bad, WS_BELOW, false);
        let before = State::read(&mut eg).session();
        let number = self.number(assertion);
        let mut status = 0;
        let stray = eg.strays(|eg| status = eg.apply(goal, number).status());
        assert_eq!(
            stray,
            Vec::<u16>::new(),
            "{what}: writes outside the workspace"
        );
        assert_eq!(
            State::read(&mut eg).session(),
            before,
            "{what}: the session changed"
        );
        assert_eq!(eg.var("V_STATE"), 0xA5, "{what}: the session is gone");
        status
    }

    /// A start of `theorem` over `bad` after a live session on the good one: the status, with no
    /// session left and nothing written outside the workspace.
    fn start_refused(&self, theorem: &str, bad: &[u8], what: &str) -> u8 {
        let mut eg = self.live("t", bad, WS_ABOVE, false);
        assert_eq!(eg.var("V_STATE"), 0xA5, "{what}: a session to lose");
        let number = self.number(theorem);
        let mut status = 0;
        let stray = eg.strays(|eg| status = eg.start(number));
        assert_eq!(
            stray,
            Vec::<u16>::new(),
            "{what}: writes outside the workspace"
        );
        assert_ne!(status, OK, "{what}: the start was taken");
        assert_eq!(eg.var("V_STATE"), 0, "{what}: a session is left");
        let out = eg.apply(0, self.number("a1"));
        assert_eq!(
            out.status(),
            NO_SESSION,
            "{what}: the entries answer no session"
        );
        status
    }
}

type Edit = fn(&mut Vec<u8>, usize, usize);

/// Faults in a tree (`p` is its length byte) or its row (`r`), and the status of each.
const TREE_FAULTS: [(&str, Edit, u8); 9] = [
    ("the row's fourth byte", |b, _, r| b[r + 3] = 1, LIBRARY),
    (
        "a header FFh with a length under FEh",
        |b, p, _| b[p] = 0xFF,
        LIBRARY,
    ),
    ("a length of 0", |b, p, _| b[p] = 0, LIBRARY),
    ("a length of 193", |b, p, _| b[p] = 193, LIBRARY),
    ("the node 7Fh", |b, p, _| b[p + 1] = 0x7F, LIBRARY),
    ("the node FFh", |b, p, _| b[p + 3] = 0xFF, LIBRARY),
    (
        "a syntax index at the count",
        |b, p, _| b[p + 1] = 2,
        LIBRARY,
    ),
    ("a tree that is not whole", |b, p, _| b[p] = 3, LIBRARY),
    ("a tree with a byte too many", |b, p, _| b[p] = 5, LIBRARY),
];

#[test]
fn a_damaged_tree_or_row_is_refused_as_a_library_fault_at_start_and_at_apply() {
    let fx = Fx::new("");
    let (t, a1) = (fx.number("t"), fx.number("a1"));
    let none: Edit = |b, p, _| b[p] = 0xFE;
    let faults = TREE_FAULTS
        .iter()
        .map(|&(name, edit, status)| (name, edit, status, status))
        .chain([("no tree", none, THEOREM, NOT_ASSERTION)]);
    let mut seen = 0;
    for (name, edit, at_start, at_apply) in faults {
        let bad = edited(&fx.good, |b| edit(b, tree(b, t), row(b, t)));
        assert_eq!(fx.start_refused("t", &bad, name), at_start, "start: {name}");
        let bad = edited(&fx.good, |b| edit(b, tree(b, a1), row(b, a1)));
        assert_eq!(
            fx.apply_refused("t", 0, "a1", &bad, name),
            at_apply,
            "apply: {name}"
        );
        seen += 1;
    }
    assert_eq!(seen, 10);
}

/// The four nodes of `-. ( ph -> ps )` become `[wi, ph, ps, wn]` with wi taking 4 children and wn
/// 255: the count of subtrees still owed is 2 before the last node and 256 after it.
fn wrap_arities(b: &mut [u8], number: usize) {
    let p = tree(b, number);
    assert_eq!(
        b[p..p + 5],
        [4, 1, 0, 0x80, 0x81],
        "the tree of -. ( ph -> ps )"
    );
    b[p + 1..p + 5].copy_from_slice(&[0, 0x80, 0x81, 1]);
    let (wi, wn) = (arity_at(b, 0), arity_at(b, 1));
    assert_eq!((b[wi], b[wn]), (2, 1));
    (b[wi], b[wn]) = (4, 255);
}

#[test]
fn a_tree_whose_arities_pass_255_is_not_whole_at_start() {
    let fx = Fx::new("");
    let t = fx.number("t");
    let bad = edited(&fx.good, |b| wrap_arities(b, t));
    assert_eq!(fx.start_refused("t", &bad, "start"), LIBRARY);
}

#[test]
fn a_tree_whose_arities_pass_255_is_not_whole_at_apply() {
    let fx = Fx::new("");
    let a1 = fx.number("a1");
    let bad = edited(&fx.good, |b| wrap_arities(b, a1));
    let mut eg = Eg::new(&bad, WS_BELOW);
    assert_eq!(eg.start(fx.number("tz")), OK);
    let before = State::read(&mut eg).session();
    let mut status = 0;
    let stray = eg.strays(|eg| status = eg.apply(0, a1).status());
    assert_eq!(stray, Vec::<u16>::new(), "writes outside the workspace");
    assert_eq!(status, LIBRARY);
    assert_eq!(State::read(&mut eg).session(), before);
}

#[test]
fn a_pair_symbol_that_is_not_a_variable_is_refused_at_start() {
    let fx = Fx::new("");
    let tp = fx.number("tp");
    let constants = usize::from(fx.good[12]);
    for (name, symbol) in [
        ("below the constants", 0u8),
        ("the last constant", constants as u8 - 1),
        ("127 variables up", (constants + 127) as u8),
    ] {
        let bad = edited(&fx.good, |b| {
            let at = pairs(b, tp);
            assert_eq!(le16(b, at), 1, "one pair");
            b[at + 2] = symbol;
        });
        assert_eq!(fx.start_refused("tp", &bad, name), LIBRARY, "{name}");
    }
}

#[test]
fn a_pair_symbol_that_is_not_a_variable_of_the_statement_is_refused_at_apply() {
    let fx = Fx::new("");
    let d1 = fx.number("d1");
    let constants = usize::from(fx.good[12]);
    for (name, symbol) in [
        ("below the constants", 0u8),
        ("the last constant", constants as u8 - 1),
        ("127 variables up", (constants + 127) as u8),
        ("a variable the statement lacks", (constants + 2) as u8),
    ] {
        let bad = edited(&fx.good, |b| {
            let at = pairs(b, d1);
            assert_eq!(le16(b, at), 1, "one pair");
            b[at + 3] = symbol;
        });
        let status = fx.apply_refused("tp", 0, "d1", &bad, name);
        assert_eq!(status, LIBRARY, "{name}");
    }
}

/// A library of thousands of axioms behind the ones above, so that a pair count of 65,535 has
/// that many bytes of file to read.
fn padded() -> Fx {
    let mut extra = String::new();
    for i in 0..6000 {
        extra += &format!("f{i:05} $a |- ( ph -> ( ps -> ( ph -> ps ) ) ) $.\n");
    }
    Fx::new(&extra)
}

#[test]
fn a_pair_count_that_wraps_the_conditions_cap_is_refused_and_writes_nothing_outside() {
    let fx = padded();
    let (tp, d1, d2) = (fx.number("tp"), fx.number("d1"), fx.number("d2"));
    let bad = edited(&fx.good, |b| {
        let at = pairs(b, d2);
        assert_eq!(le16(b, at), 1);
        b[at..at + 2].copy_from_slice(&0xFFFFu16.to_le_bytes());
        assert!(b.len() - at > 2 * 0xFFFF, "the pairs lie in the file");
    });
    let mut eg = fx.live("tp", &bad, WS_BELOW, false);
    assert_eq!(eg.apply(0, d1).status(), OK);
    assert_eq!(eg.var("V_NCOND"), 1);
    assert_eq!(eg.var("V_NOPEN"), 1);
    let before = State::read(&mut eg).session();
    let mut status = 0;
    let stray = eg.strays(|eg| status = eg.apply(1, d2).status());
    assert_eq!(stray, Vec::<u16>::new(), "writes outside the workspace");
    assert_eq!(status, LIBRARY);
    assert_eq!(State::read(&mut eg).session(), before);
    assert_eq!(tp, fx.number("tp"));
}

#[test]
fn a_forward_assertion_with_no_tree_is_forward() {
    let fx = Fx::new("");
    let (tz, tn) = (fx.number("tz"), fx.number("tn"));
    let bad = edited(&fx.good, |b| {
        for n in [tz, tn] {
            let p = tree(b, n);
            b[p] = 0xFE;
        }
    });
    let mut eg = Eg::new(&bad, WS_BELOW);
    assert_eq!(eg.start(fx.number("t")), OK);
    let before = State::read(&mut eg).session();
    for label in ["tz", "tn", "t"] {
        let out = eg.apply(0, fx.number(label));
        assert_eq!(out.status(), FORWARD, "{label}");
        assert_eq!(State::read(&mut eg).session(), before, "{label}");
    }
}

fn hyps_src(n: usize) -> String {
    let mut s = String::from("tax $a |- ph $.\n${\n");
    (0..n).for_each(|i| s += &format!("th.{i} $e |- ph $.\n"));
    s + "th $p |- ph $= wph tax $.\n$}\n"
}

#[test]
fn a_theorem_of_32_essential_hypotheses_starts_and_one_of_33_is_a_library_fault() {
    for (n, status) in [(32, OK), (33, LIBRARY)] {
        let fx = Fx::new(&hyps_src(n));
        let mut eg = Eg::new(&fx.good, WS_ABOVE);
        eg.rig.poke(WS_ABOVE, &vec![0x5A; k("EG_SIZE")]);
        let mut got = 0;
        let stray = eg.strays(|eg| got = eg.start(fx.number("th")));
        assert_eq!(stray, Vec::<u16>::new());
        assert_eq!(got, status, "{n} hypotheses");
        assert_eq!(eg.var("V_STATE") == 0xA5, status == OK, "{n} hypotheses");
        assert_eq!(
            usize::from(eg.var("V_NHYP")) * usize::from(status == OK),
            n * usize::from(status == OK)
        );
    }
}

#[test]
fn a_try_does_not_look_at_the_pairs_so_a_symbol_that_is_not_a_variable_answers_0() {
    let fx = Fx::new("");
    let d1 = fx.number("d1");
    let constants = usize::from(fx.good[12]);
    for (name, symbol) in [
        ("below the constants", 0u8),
        ("a variable the statement lacks", (constants + 2) as u8),
    ] {
        let bad = edited(&fx.good, |b| {
            let at = pairs(b, d1);
            assert_eq!(le16(b, at), 1, "one pair");
            b[at + 3] = symbol;
        });
        let mut eg = fx.live("tp", &bad, WS_BELOW, false);
        let before = State::read(&mut eg).session();
        let status = eg.try_apply(0, d1).status();
        assert_eq!(status, OK, "{name}");
        assert_eq!(
            State::read(&mut eg).session(),
            before,
            "{name}: the session changed"
        );
    }
}
