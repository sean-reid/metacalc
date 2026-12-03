//! Put statements with and without unknowns in one store: each is read and drawn right whatever
//! came before it, and the mark of an unknown follows the store's life.

use crate::nodes::Model;
use crate::put::*;
use crate::rig::*;
use crate::ui_support::same_frame;
use crate::unknown::*;
use mcui::canvas::{STATEMENT_WIDTH, TEXT_WIDTH, text_width};

#[test]
fn a_library_escape_an_unknown_and_a_variable_of_the_unknowns_number_share_a_store() {
    let lab = lab();
    let wide = number_of(&lab.bytes, "wide127");
    let (ids, tree) = Fm::new(&lab.bytes)
        .parts(wide, 0xFF)
        .expect("the library has a tree for it");
    let mut fm = open(&lab.bytes);
    let escape = lab.build(&n("wi", vec![v(FIRST_WIDE), v(SECOND_WIDE)]));
    assert_eq!(escape.tokens, ids, "the builder's tokens are the library's");
    assert_eq!(escape.tree, tree, "the builder's tree is the library's");
    assert!(tree.windows(2).any(|w| w == [0xFF, 0]) && tree.windows(2).any(|w| w == [0xFF, 1]));
    let same = lab.id("ph");
    let statements = [
        ("library escape", escape),
        ("an unknown", lab.build(&n("wi", vec![T::U(0), v("ph")]))),
        (
            "an unknown and a variable of its number",
            lab.build(&n("wi", vec![T::U(same), v("ph")])),
        ),
        (
            "an unknown after them",
            lab.build(&n("wa", vec![v("ps"), T::U(77)])),
        ),
        (
            "a library escape after an unknown",
            lab.build(&n("wo", vec![v(SECOND_WIDE), v(FIRST_WIDE)])),
        ),
    ];
    let mut at = Vec::new();
    for (i, (what, b)) in statements.iter().enumerate() {
        at.push(fm.word("FV_TRE"));
        crate::putwatch::seed(&mut fm, "FV_UM", &[1]);
        let out = fm.put_built(b);
        assert_eq!(out.status(), 0, "{what}: put");
        assert_eq!(count(out), i + 1, "{what}: B");
    }
    for (i, (what, b)) in statements.iter().enumerate() {
        let want = b.tree.len() as u16 | if b.trailer.is_empty() { 0 } else { 0x8000 };
        assert_eq!(
            fm.length_word(at[i]),
            want,
            "{what}: the stored length word"
        );
    }
    assert_ne!(fm.memory("FV_UNK", 1)[0], 0, "an unknown was loaded");
    for (i, (what, b)) in statements.iter().enumerate() {
        let select = if i == 0 { 0xFF } else { (i - 1) as u8 };
        assert_eq!(fm.select(select).status(), 0, "{what}: select");
        crate::putwatch::seed(&mut fm, "FV_UM", &[u8::from(b.trailer.is_empty())]);
        check_loaded_in_store(&mut fm, b, i, what);
        assert_frames(&mut fm, b, what);
    }
    let same_at = 2;
    let (_, b) = &statements[same_at];
    let records = fm.records_at(same_at, b.tokens.len());
    let unknown = records[b
        .expr
        .tokens()
        .iter()
        .position(|t| t.starts_with('?'))
        .unwrap()];
    let variable = records[b.expr.tokens().iter().position(|t| *t == "ph").unwrap()];
    assert_eq!(
        unknown[0], variable[0],
        "one id byte for both kinds of token"
    );
    assert_ne!(unknown[3], variable[3], "the flags tell them apart");
}

impl Fm {
    /// The records of statement `index` of the store, `tokens` of them.
    fn records_at(&mut self, index: usize, tokens: usize) -> Vec<[u8; 4]> {
        let header = self.memory("FM_HDR", 8 * (index + 1));
        let first = u16::from_le_bytes([header[8 * index], header[8 * index + 1]]);
        let from = usize::from(first - self.rig.label("FM_TOKENS"));
        self.memory("FM_TOKENS", from + 4 * tokens)[from..]
            .chunks(4)
            .map(|r| r.try_into().unwrap())
            .collect()
    }
}

fn check_loaded_in_store(fm: &mut Fm, b: &Built, index: usize, what: &str) {
    let records = fm.records_at(index, b.tokens.len());
    let names = token_names(b);
    for (i, token) in names.iter().enumerate() {
        let is = is_unknown(token);
        assert_eq!(
            records[i][3] & 0x10 != 0,
            is,
            "{what}: token {i} {token}: the mark"
        );
        assert_eq!(
            records[i][3] & 0x80 != 0,
            is,
            "{what}: token {i} {token}: bit 7"
        );
        if is {
            assert_eq!(
                records[i][0],
                token[1..].parse::<u8>().unwrap(),
                "{what}: {token}"
            );
            assert_eq!(
                usize::from(records[i][1]),
                text_width(token),
                "{what}: {token}"
            );
        } else {
            assert_eq!(records[i][0], b.tokens[i], "{what}: token {i} {token}");
        }
    }
    let out = fm.nodes();
    assert_eq!(out.status(), 0, "{what}: nodes");
    assert_eq!(count(out), b.expr.len(), "{what}: the node count");
    assert_eq!(
        fm.table(count(out)),
        spans(&b.expr),
        "{what}: the node table"
    );
    let rows = fm.rows(STATEMENT_WIDTH);
    assert_eq!(
        count(rows),
        expr_rows(&b.expr, STATEMENT_WIDTH),
        "{what}: rows"
    );
}

#[test]
fn ordinary_statements_after_an_unknown_one_and_after_a_trim_are_as_the_model_has_them() {
    let lab = lab();
    let model = Model::new(&lab.bytes);
    let mut library = Fm::new(&lab.bytes);
    let mut fm = open(&lab.bytes);
    let plain = number_of(&lab.bytes, "plain");
    let wide = number_of(&lab.bytes, "wide127");
    let unknown = lab.build(&n("wi", vec![T::U(3), T::U(4)]));
    assert_eq!(fm.put_built(&unknown).status(), 0);
    assert_ne!(fm.memory("FV_UNK", 1)[0], 0);
    let after = fm.word("FV_TRE");
    for (n, label) in [(plain, "plain"), (wide, "wide127")] {
        let (ids, tree) = library.parts(n, 0xFF).unwrap();
        crate::putwatch::seed(&mut fm, "FV_UM", &[1]);
        assert_eq!(fm.put(&ids, &tree).status(), 0, "{label}");
        let at = fm.word("FV_TRE") - 2 - tree.len() as u16;
        assert_eq!(fm.length_word(at), tree.len() as u16, "{label}: no mark");
    }
    for (i, (n, label)) in [(plain, "plain"), (wide, "wide127")]
        .into_iter()
        .enumerate()
    {
        assert_eq!(fm.select(i as u8).status(), 0);
        let out = fm.nodes();
        assert_eq!(out.status(), 0, "{label}");
        let expr = model.expr(n, 0xFF);
        assert_eq!(fm.table(count(out)), spans(&expr), "{label}: the table");
        fm.clear();
        assert_eq!(fm.draw(1, 0, TEXT_WIDTH, (0, 8)).status(), 0);
        let want = frame_of(&expr, TEXT_WIDTH, 1, 0, (0, 8), None);
        same_frame(label, &fm.frame(), &want);
    }
    assert_eq!(fm.trim(1).status(), 0);
    assert_eq!(fm.word("FV_TRE"), after);
    assert_eq!(fm.select(0xFF).status(), 0);
    check_loaded(&mut fm, &unknown, "the unknown statement after a trim");
    assert_eq!(fm.trim(0).status(), 0);
    assert_eq!(
        fm.memory("FV_UNK", 1),
        [0],
        "an emptied store holds no unknown"
    );
    assert_eq!(fm.put_built(&unknown).status(), 0);
    assert_eq!(fm.select(0xFF).status(), 0);
    assert_eq!(fm.nodes().status(), 0);
    assert_eq!(
        fm.memory("FV_UM", 1),
        [1],
        "the last build was of an unknown"
    );
    assert_eq!(fm.statement(wide, 0xFF).status(), 0);
    let out = fm.nodes();
    assert_eq!(
        out.status(),
        0,
        "a library statement with the escape of 127 and up"
    );
    assert_eq!(fm.table(count(out)), model.table(wide, 0xFF));
}

#[test]
fn fm_drop_and_fm_trim_to_nothing_clear_the_mark_of_an_unknown_and_a_put_without_one_leaves_it() {
    let lab = lab();
    let plain = number_of(&lab.bytes, "plain");
    let (ids, tree) = Fm::new(&lab.bytes).parts(plain, 0xFF).unwrap();
    let mut fm = open(&lab.bytes);
    crate::putwatch::seed(&mut fm, "FV_UNK", &[0x99]);
    assert_eq!(fm.put(&ids, &tree).status(), 0);
    assert_eq!(
        fm.memory("FV_UNK", 1),
        [0x99],
        "a put of no unknown writes nothing there"
    );
    assert_eq!(fm.drop_all().status(), 0);
    assert_eq!(fm.memory("FV_UNK", 1), [0], "fm_drop");
    let b = lab.build(&n("wi", vec![v("ph"), T::U(9)]));
    assert_eq!(fm.put_built(&b).status(), 0);
    assert_ne!(fm.memory("FV_UNK", 1)[0], 0, "an unknown was put");
    crate::putwatch::seed(&mut fm, "FV_UNK", &[0x41]);
    assert_eq!(fm.trim(0).status(), 0);
    assert_eq!(fm.memory("FV_UNK", 1), [0], "fm_trim 0");
    assert_eq!(fm.put_built(&b).status(), 0);
    assert_eq!(fm.open().status(), 0);
    assert_eq!(fm.memory("FV_UNK", 1), [0], "fm_open");
}

#[test]
fn fv_unk_is_byte_4_of_the_header_of_zeros_and_the_other_seven_bytes_stay_zero() {
    let lab = lab();
    let mut fm = open(&lab.bytes);
    assert_eq!(fm.memory("FV_NOHDR", 8), [0; 8]);
    let b = lab.build(&n("wi", vec![v("ph"), T::U(7)]));
    assert_eq!(fm.put_built(&b).status(), 0);
    assert_eq!(
        fm.rig.label("FV_UNK"),
        fm.rig.label("FV_NOHDR") + 4,
        "the address"
    );
    let nohdr = fm.memory("FV_NOHDR", 8);
    assert_ne!(nohdr[4], 0, "fv_unk is set");
    let mut rest = nohdr.clone();
    rest[4] = 0;
    assert_eq!(rest, [0; 8], "the rest of the header of zeros");
}
