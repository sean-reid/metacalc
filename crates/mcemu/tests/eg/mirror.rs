use mcedit::{Catalog, Head, Store, TermId};
use mcpack::library::{Library, decode};
use mcpack::mm::{Database, Kind, StmtId, Sym, Tree};
use std::rc::Rc;

/// What the engine's encoding of a term is, written from the format rules and the library's
/// own tables: a syntax node is its index in the library's syntax table, a variable of the
/// theorem is 80h plus its index among the library's variables.
pub struct Mirror<'a> {
    pub db: &'a Database,
    pub syntax: Vec<StmtId>,
    pub variables: Vec<String>,
    pub catalog: Rc<Catalog<'a>>,
}

impl<'a> Mirror<'a> {
    pub fn new(db: &'a Database, catalog: Rc<Catalog<'a>>, library: &[u8]) -> Mirror<'a> {
        let lib: Library = decode(library).expect("the library decodes");
        let provable = "|-";
        let syntax = (0..db.stmts.len() as StmtId)
            .filter(|&s| {
                let st = db.stmt(s);
                st.kind == Kind::Axiom && db.syms[st.expr[0] as usize].name != provable
            })
            .collect();
        Mirror {
            db,
            syntax,
            variables: lib.variables.iter().map(|v| v.name.clone()).collect(),
            catalog,
        }
    }

    /// The tree as the heap holds it, every variable kept as a variable.
    pub fn encode(&self, tree: &Tree, out: &mut Vec<u8>) {
        let stmt = self.db.stmt(tree.stmt);
        if stmt.kind == Kind::Float {
            let name = &self.db.syms[stmt.expr[1] as usize].name;
            let at = self.variables.iter().position(|v| v == name).unwrap();
            out.push(0x80 + at as u8);
            return;
        }
        let at = self.syntax.iter().position(|&s| s == tree.stmt).unwrap();
        out.push(at as u8);
        for child in &tree.children {
            self.encode(child, out);
        }
    }

    /// The number the library gives an assertion.
    pub fn number(&self, label: &str) -> usize {
        self.catalog.number(self.db.find(label).unwrap()).unwrap()
    }
}

impl Mirror<'_> {
    /// The index among the library's variables of a variable symbol.
    pub fn variable(&self, sym: Sym) -> u8 {
        let name = &self.db.syms[sym as usize].name;
        self.variables.iter().position(|v| v == name).unwrap() as u8
    }

    /// The typecode symbol of the library variable `index`.
    pub fn typecode(&self, index: u8) -> Sym {
        let name = &self.variables[usize::from(index)];
        let sym = self.db.syms.iter().position(|s| &s.name == name).unwrap() as Sym;
        self.db
            .stmts
            .iter()
            .find(|s| s.kind == Kind::Float && s.expr[1] == sym)
            .map(|s| s.expr[0])
            .unwrap()
    }

    /// The arity of syntax index `index`: its floating hypotheses.
    pub fn arity(&self, index: usize) -> u8 {
        let stmt = self.db.stmt(self.syntax[index]);
        stmt.frame
            .hyps
            .iter()
            .filter(|&&h| self.db.stmt(h).kind == Kind::Float)
            .count() as u8
    }

    /// The model's term with every bound unknown followed, in the engine's encoding: an unbound
    /// unknown is FFh and its id.
    pub fn resolved(&self, store: &Store, term: TermId, out: &mut Vec<u8>) {
        match store.head(term).expect("a term of the store") {
            Head::Var(sym) => out.push(0x80 + self.variable(sym)),
            Head::Meta(m) => out.extend([0xFF, m as u8]),
            Head::App(stmt) => {
                out.push(self.syntax.iter().position(|&s| s == stmt).unwrap() as u8);
                for &kid in store.children(term) {
                    self.resolved(store, kid, out);
                }
            }
        }
    }
}
