//! A statement put from RAM that holds unknowns, drawn and read as the host model does: the token
//! "?N" in the model's Expr, FFh in FM_SCRATCH and N in the bytes after the tree for fm.

use crate::fixture;
use crate::nodes::Table;
use crate::put::*;
use crate::rig::*;
use crate::support::*;
use crate::ui_support::{pack, same_frame};
use mcglyph::{Font, Pad};
use mcpack::library::Library;
use mcui::canvas::{Canvas, GUTTER, STATEMENT_WIDTH, TEXT_WIDTH, text_width};
use mcui::expr::{Expr, Shape};
use mcui::fold::{Folds, layout};
use std::sync::OnceLock;

pub const BAD: u8 = 6;
pub const TREE: u8 = 9;
pub const LIMIT: u8 = 10;
pub const UNKNOWN_FLAGS: u8 = 0x94;
pub const FIRST_WIDE: &str = "v117";
pub const SECOND_WIDE: &str = "v118";

/// The fixture's syntax axioms with 120 more variables, so that two of them have an index of 127
/// and over, and one assertion over those two.
pub struct Lab {
    pub bytes: Vec<u8>,
    pub library: Library,
    pub consts: usize,
}

pub fn lab() -> &'static Lab {
    static LAB: OnceLock<Lab> = OnceLock::new();
    LAB.get_or_init(|| {
        let mut extra = String::from("$v");
        for i in 0..120 {
            extra += &format!(" v{i}");
        }
        extra += " $.\n";
        for i in 0..120 {
            extra += &format!("fv{i} $f wff v{i} $.\n");
        }
        extra += &format!("wide127 $a |- ( {FIRST_WIDE} -> {SECOND_WIDE} ) $.\n");
        extra += "plain $a |- ( ph -> ps ) $.\n";
        let bytes = fixture::custom(&extra);
        let library = decoded(&bytes);
        let consts = library.constants.len();
        let lab = Lab {
            bytes,
            library,
            consts,
        };
        assert_eq!(lab.variable(FIRST_WIDE), 127, "the first wide variable");
        assert_eq!(lab.variable(SECOND_WIDE), 128, "the second");
        lab
    })
}

impl Lab {
    pub fn variable(&self, name: &str) -> usize {
        self.library
            .variables
            .iter()
            .position(|v| v.name == name)
            .unwrap_or_else(|| panic!("no variable {name}"))
    }

    pub fn id(&self, name: &str) -> u8 {
        let at = match self.library.constants.iter().position(|c| c == name) {
            Some(i) => i,
            None => self.consts + self.variable(name),
        };
        at as u8
    }

    fn syntax(&self, label: &str) -> usize {
        let number = number_of(&self.bytes, label);
        let trees = self
            .library
            .sections
            .as_ref()
            .unwrap()
            .trees
            .as_ref()
            .unwrap();
        trees
            .syntax
            .iter()
            .position(|s| s.assertion == usize::from(number))
            .unwrap_or_else(|| panic!("{label} is not a syntax axiom"))
    }

    /// The byte or bytes of a syntax axiom in a tree.
    pub fn index_bytes(&self, label: &str) -> Vec<u8> {
        match self.syntax(label) {
            i if i < 127 => vec![i as u8],
            i => vec![0x7F, (i - 127) as u8],
        }
    }

    /// The bytes of the variable `name` as a library tree stores it.
    fn variable_bytes(&self, name: &str) -> Vec<u8> {
        match self.variable(name) {
            i if i < 127 => vec![0x80 + i as u8],
            i => vec![0xFF, (i - 127) as u8],
        }
    }
}

/// A statement as a tree: a variable, an unknown, or a syntax axiom with its children in the order
/// of the tree, which is the order of the axiom's floating hypotheses.
#[derive(Clone, Debug)]
pub enum T {
    V(&'static str),
    U(u8),
    N(&'static str, Vec<T>),
}

enum P {
    C(&'static str),
    S(usize),
}

fn pattern(label: &str) -> Vec<P> {
    use P::*;
    match label {
        "wi" => vec![C("("), S(0), C("->"), S(1), C(")")],
        "wa" => vec![C("("), S(0), C("/\\"), S(1), C(")")],
        "wo" => vec![C("("), S(0), C("\\/"), S(1), C(")")],
        "wn" => vec![C("-."), S(0)],
        "wal" => vec![C("A."), S(1), S(0)],
        "wceq" => vec![S(0), C("="), S(1)],
        "cv" => vec![S(0)],
        _ => panic!("no pattern for {label}"),
    }
}

fn shape(t: &T) -> Shape {
    match t {
        T::V(name) => Shape::leaf(name),
        T::U(n) => Shape::leaf(&format!("?{n}")),
        T::N(label, kids) => Shape::node(
            pattern(label)
                .into_iter()
                .map(|p| match p {
                    P::C(token) => Shape::tok(token),
                    P::S(k) => shape(&kids[k]),
                })
                .collect(),
        ),
    }
}

/// A statement as the host model has it and as the builder hands it to fm_put.
#[derive(Clone)]
pub struct Built {
    pub expr: Expr,
    pub tokens: Vec<u8>,
    pub tree: Vec<u8>,
    pub trailer: Vec<u8>,
}

impl Lab {
    fn tree_of(&self, t: &T, out: &mut Vec<u8>) {
        match t {
            T::V(name) => out.extend(self.variable_bytes(name)),
            T::U(n) => out.extend([0xFF, *n]),
            T::N(label, kids) => {
                out.extend(self.index_bytes(label));
                kids.iter().for_each(|k| self.tree_of(k, out));
            }
        }
    }

    pub fn build(&self, t: &T) -> Built {
        let expr = Expr::build(vec!["|-".into()], &shape(t));
        let (mut tokens, mut trailer) = (Vec::new(), Vec::new());
        for token in expr.tokens() {
            match token.strip_prefix('?') {
                Some(n) => {
                    tokens.push(0xFF);
                    trailer.push(n.parse().unwrap());
                }
                None => tokens.push(self.id(token)),
            }
        }
        let mut tree = Vec::new();
        self.tree_of(t, &mut tree);
        Built {
            expr,
            tokens,
            tree,
            trailer,
        }
    }
}

/// The tokens' names in reading order.
pub fn token_names(b: &Built) -> Vec<String> {
    b.expr.tokens().iter().map(|t| t.to_string()).collect()
}

pub fn is_unknown(token: &str) -> bool {
    token.starts_with('?')
}

pub fn expr_rows(expr: &Expr, width: usize) -> usize {
    layout(expr, &Folds::none(expr), width).rows()
}

pub fn frame_of(
    expr: &Expr,
    width: usize,
    x: usize,
    row: i16,
    window: (u8, u8),
    node: Option<usize>,
) -> Vec<u8> {
    let laid = layout(expr, &Folds::none(expr), width);
    let window = isize::from(window.0)..isize::from(window.1);
    let mut canvas = Canvas::default();
    canvas.layout(&laid, x, isize::from(row), window.clone());
    if let Some(node) = node {
        let rects = laid.cursor(expr, node);
        canvas.cursor(&rects, x, isize::from(row), window);
    }
    pack(&canvas.into_bitmap())
}

/// Each node's first token, last token and depth as the model's layout gives them.
pub fn spans(expr: &Expr) -> Table {
    let laid = layout(expr, &Folds::none(expr), 94);
    let mut spans = vec![(usize::MAX, 0); expr.len()];
    for piece in 0..laid.pieces.len() {
        let span = &mut spans[laid.owner(piece)];
        *span = (span.0.min(piece), span.1.max(piece));
    }
    for node in (0..expr.len()).rev() {
        for &child in expr.children(node) {
            let inner = spans[child];
            spans[node] = (spans[node].0.min(inner.0), spans[node].1.max(inner.1));
        }
    }
    (0..expr.len())
        .map(|n| (spans[n].0, spans[n].1, expr.depth(n)))
        .collect()
}

/// The pad the model gives a token: the font's, or var for an unknown, as fold.rs's item does.
pub fn pad_of(token: &str) -> Pad {
    let font = Font::builtin();
    match (font.token_width(token), font.token_pad(token)) {
        (Some(_), Some(pad)) => pad,
        _ => Pad {
            var: is_unknown(token),
            ..Pad::default()
        },
    }
}

impl Fm {
    /// What `put` does, with `trailer` after the tree: the tokens in FM_SCRATCH, the length word
    /// holding a marker with bit 15 set, the tree and the trailer at fv_tre as far as the page goes.
    pub fn stage_unknowns(&mut self, tokens: &[u8], tree: &[u8], trailer: &[u8]) -> Regs {
        let scratch = self.rig.label("FM_SCRATCH");
        self.rig.poke(scratch, &[0xE7; 256]);
        self.rig.poke(scratch, tokens);
        let at = usize::from(self.word("FV_TRE") - SPARE_BASE);
        let mut bytes = 0xBEEFu16.to_le_bytes().to_vec();
        bytes.extend(tree);
        bytes.extend(trailer);
        let page = self.rig.m.ram_page(SPARE_PAGE);
        bytes.truncate(page.len() - at);
        page[at..at + bytes.len()].copy_from_slice(&bytes);
        Regs {
            a: 0x55,
            bc: ((tokens.len() as u16) << 8) | 0x77,
            de: 0x5555,
            hl: tree.len() as u16,
            ..Regs::default()
        }
    }

    pub fn put_built(&mut self, b: &Built) -> Out {
        let regs = self.stage_unknowns(&b.tokens, &b.tree, &b.trailer);
        self.rig.call("FM_PUT", regs)
    }

    fn first_records(&mut self, tokens: usize) -> Vec<[u8; 4]> {
        self.memory("FM_TOKENS", 4 * tokens)
            .chunks(4)
            .map(|r| r.try_into().unwrap())
            .collect()
    }

    /// The length word of the tree that starts at `at` in the tree store.
    pub fn length_word(&mut self, at: u16) -> u16 {
        let offset = usize::from(at - self.rig.label("FM_TREES"));
        let bytes = self.memory("FM_TREES", offset + 2);
        u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
    }
}

/// The records of the statement put first, against the tokens and the model's pads and widths.
fn assert_records(fm: &mut Fm, b: &Built, what: &str) {
    let names = token_names(b);
    let got = fm.first_records(names.len());
    let mut unknowns = 0;
    for (i, token) in names.iter().enumerate() {
        let r = got[i];
        if is_unknown(token) {
            unknowns += 1;
            let n: u8 = token[1..].parse().unwrap();
            assert_eq!(r[0], n, "{what}: token {i} {token}: the id byte");
            assert_eq!(
                usize::from(r[1]),
                text_width(token),
                "{what}: {token}: width"
            );
            assert_eq!(r[3], UNKNOWN_FLAGS, "{what}: {token}: flags");
        } else {
            assert_eq!(r[0], b.tokens[i], "{what}: token {i} {token}");
            assert_eq!(r[3] & 0xF0, 0, "{what}: {token}: flags {:02X}", r[3]);
        }
        if i > 0 {
            let spaced = pad_of(&names[i - 1]).gap_before(pad_of(token));
            assert_eq!(
                r[2],
                1 + 2 * u8::from(spaced),
                "{what}: gap before token {i} {token}"
            );
        }
    }
    assert_eq!(unknowns, b.trailer.len(), "{what}: the unknowns");
}

/// Puts the one statement into an emptied store, selects it, builds its nodes, and checks what fm
/// holds of it against the model: the token count, the records, the nodes and the line counts.
pub fn load_one(fm: &mut Fm, b: &Built, what: &str) {
    assert_eq!(fm.drop_all().status(), 0);
    seed_unknown_state(fm);
    let out = fm.put_built(b);
    assert_eq!(out.status(), 0, "{what}: put");
    assert_eq!(count(out), 1, "{what}: B");
    assert_eq!(
        fm.memory("FV_UNK", 1)[0] != 0,
        !b.trailer.is_empty(),
        "{what}: fv_unk"
    );
    assert_eq!(fm.select(0xFF).status(), 0, "{what}: select");
    check_loaded(fm, b, what);
}

/// The variables an unknown's load and read set, holding other values than they will.
fn seed_unknown_state(fm: &mut Fm) {
    crate::putwatch::seed(fm, "FV_UM", &[1]);
    crate::putwatch::seed(fm, "FV_UB", &[0x5A; 5]);
    crate::putwatch::seed(fm, "FV_UNK", &[0]);
}

pub fn check_loaded(fm: &mut Fm, b: &Built, what: &str) {
    let tokens = b.expr.tokens().len();
    assert_eq!(usize::from(fm.word("FV_NTOK")), tokens, "{what}: FV_NTOK");
    assert_eq!(
        usize::from(fm.memory("FV_COUNT", 1)[0]),
        tokens,
        "{what}: FV_COUNT"
    );
    assert_eq!(
        fm.memory("FV_UNK", 1)[0] != 0,
        !b.trailer.is_empty(),
        "{what}: fv_unk"
    );
    assert_records(fm, b, what);
    let out = fm.nodes();
    assert_eq!(out.status(), 0, "{what}: nodes");
    assert_eq!(count(out), b.expr.len(), "{what}: the node count");
    assert_eq!(
        fm.table(count(out)),
        spans(&b.expr),
        "{what}: the node table"
    );
    for width in [TEXT_WIDTH, STATEMENT_WIDTH, 30, 20] {
        let rows = fm.rows(width);
        assert_eq!(rows.status(), 0, "{what}: rows");
        assert_eq!(
            count(rows),
            expr_rows(&b.expr, width),
            "{what}: rows at {width}"
        );
    }
}

pub const PLACES: [(usize, usize); 5] = [
    (TEXT_WIDTH, 1),
    (STATEMENT_WIDTH, GUTTER),
    (40, 1),
    (30, 1),
    (20, 1),
];

pub fn windows(rows: usize) -> Vec<(i16, (u8, u8))> {
    let rows = rows as i16;
    vec![
        (0, (0, 8)),
        (1, (1, 7)),
        (-1, (0, 8)),
        (-(rows / 2), (0, 8)),
        (2, (3, 5)),
    ]
}

/// Draws the selected statement at each place and window and compares each frame with the model's.
pub fn assert_frames(fm: &mut Fm, b: &Built, what: &str) -> usize {
    let mut frames = 0;
    for (width, x) in PLACES {
        for (row, window) in windows(expr_rows(&b.expr, width)) {
            fm.clear();
            assert_eq!(fm.draw(x, row, width, window).status(), 0, "{what}: draw");
            let want = frame_of(&b.expr, width, x, row, window, None);
            let at = format!("{what}: width {width}, x {x}, row {row}, window {window:?}");
            same_frame(&at, &fm.frame(), &want);
            frames += 1;
        }
    }
    frames
}

pub fn v(name: &'static str) -> T {
    T::V(name)
}

pub fn n(label: &'static str, kids: Vec<T>) -> T {
    T::N(label, kids)
}

/// The statements the frames are compared on, with how many unknowns each holds.
pub fn cases() -> Vec<(&'static str, T, usize)> {
    vec![
        ("one", n("wi", vec![v("ph"), T::U(7)]), 1),
        (
            "several",
            n(
                "wa",
                vec![
                    n("wi", vec![T::U(0), T::U(10)]),
                    n("wo", vec![T::U(254), v("ps")]),
                ],
            ),
            3,
        ),
        (
            "only unknowns",
            n("wi", vec![T::U(1), n("wn", vec![T::U(22)])]),
            2,
        ),
        ("a bare unknown", T::U(5), 1),
        ("beside a variable", n("wal", vec![v("ph"), T::U(3)]), 1),
        ("beside an unknown", n("wal", vec![T::U(4), T::U(5)]), 2),
        ("after a constant", n("wn", vec![T::U(9)]), 1),
        ("beside both", n("wceq", vec![T::U(2), T::U(3)]), 2),
        (
            "a chain",
            n(
                "wi",
                vec![
                    n("wa", vec![T::U(100), v("ch")]),
                    n(
                        "wo",
                        vec![n("wn", vec![T::U(111)]), n("wi", vec![T::U(12), T::U(130)])],
                    ),
                ],
            ),
            4,
        ),
    ]
}
